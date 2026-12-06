//! The host's bridges: the native functions tsun's built-in modules import (`import { readText }
//! from "host:fs"`, `src/js/node/fs.ts`), which the engine links into the module's slots when the
//! program is loaded.
//!
//! Each function is declared once, as a typed closure in a bridge's `define` (`host/fs.rs`,
//! `host/process.rs`), given to a [`Sink`]. Two sinks take the same declarations:
//!
//! - [`table`] makes chisel's `host` table from them: each member's parameters and result are read
//!   from the closure's own signature (`TypedFn::SIGNATURE`), so the types chisel hands the engine
//!   are the host's by construction, which the link requires;
//! - [`install`] puts the functions into the context's bridges, and also on a global object per
//!   bridge (`__tsun_fs`), which a JavaScript bundle (`tsun build x.js`) reads them from: chisel
//!   lowers a bundle's host imports in its text to reads of that global.
//!
//! Every member is at level 1 and so is every bridge: a program built by this tsun runs on it,
//! and a bytecode file belongs to the engine that wrote it anyway.

use std::collections::BTreeMap;
use std::rc::Rc;

use chisel_core::host::{Bridge as TableBridge, Host, Kind, Member, Type};
use tsundere_vm::{Context, Exception, TypeDesc, TypeKind, TypedFn, Value};

use crate::event_loop::Loop;

pub mod fs;
pub mod process;

/// The bridges: the name a module imports (`host:<name>`) and the global a JavaScript bundle
/// reads it from.
pub const BRIDGES: [(&str, &str); 2] = [("fs", "__tsun_fs"), ("process", "__tsun_process")];

/// What the bridges' functions share: the loop (for work on the pool of threads), and the
/// program's command line.
pub struct Env {
    pub event_loop: Rc<Loop>,
    /// tsun's path, the program's file, its arguments.
    pub argv: Vec<String>,
}

/// Where a bridge's functions go.
pub trait Sink {
    fn function<M, F: TypedFn<M>>(&mut self, name: &str, f: F);
}

fn define<S: Sink>(bridge: &str, sink: &mut S, env: &Rc<Env>) {
    match bridge {
        "fs" => fs::define(sink, env),
        "process" => process::define(sink, env),
        _ => unreachable!("a bridge of BRIDGES"),
    }
}

/// The members of one bridge, for chisel.
#[derive(Default)]
struct Table(BTreeMap<String, Member>);

impl Sink for Table {
    fn function<M, F: TypedFn<M>>(&mut self, name: &str, _f: F) {
        let sig = &<F as TypedFn<M>>::SIGNATURE;
        let params = sig.params.iter().copied().filter(|t| t.kind != TypeKind::Context && t.flags & TypeDesc::THIS == 0).map(table_type).collect();
        self.0.insert(name.to_string(), Member { params: Some(params), result: Some(table_type(sig.result)), ..Member::default() });
    }
}

/// A parameter's or a result's type as chisel's table names it: the class the engine's link
/// compares (`imports::matches`), and whether it may be missing.
fn table_type(t: TypeDesc) -> Type {
    const VIEWS: [Kind; 11] = [
        Kind::Int8Array,
        Kind::Uint8Array,
        Kind::Uint8ClampedArray,
        Kind::Int16Array,
        Kind::Uint16Array,
        Kind::Int32Array,
        Kind::Uint32Array,
        Kind::Float32Array,
        Kind::Float64Array,
        Kind::BigInt64Array,
        Kind::BigUint64Array,
    ];
    let kind = match t.kind {
        TypeKind::F64 => Kind::F64,
        TypeKind::F32 => Kind::F32,
        TypeKind::I32 => Kind::I32,
        TypeKind::U32 => Kind::U32,
        TypeKind::I16 => Kind::I16,
        TypeKind::U16 => Kind::U16,
        TypeKind::I8 => Kind::I8,
        TypeKind::U8 => Kind::U8,
        TypeKind::I64 => Kind::I64,
        TypeKind::U64 => Kind::U64,
        TypeKind::Bool => Kind::Bool,
        TypeKind::Str | TypeKind::String => Kind::String,
        TypeKind::View => VIEWS[t.elem as usize],
        TypeKind::Callback => Kind::Function,
        TypeKind::Rest => Kind::Rest,
        TypeKind::Undefined => Kind::Void,
        TypeKind::Value | TypeKind::Persistent | TypeKind::Host | TypeKind::Struct | TypeKind::Made | TypeKind::Array | TypeKind::Context => Kind::Any,
    };
    // A rest or nothing cannot be missing (chisel's table drops the `?` on them as well).
    let optional = t.flags & TypeDesc::OPTIONAL != 0 && !matches!(kind, Kind::Rest | Kind::Void);
    Type { kind, optional }
}

/// chisel's `host` table: every bridge with its members' signatures.
pub fn table() -> Host {
    let env = Rc::new(Env { event_loop: Rc::new(Loop::default()), argv: Vec::new() });
    let mut host = Host::default();
    for (name, global) in BRIDGES {
        let mut members = Table::default();
        define(name, &mut members, &env);
        host.bridges.insert(name.to_string(), TableBridge { global: global.to_string(), min: 1, members: members.0 });
    }
    host
}

/// One bridge of a context, and its global object.
struct Install<'c, 'e> {
    ctx: &'c Context<'e>,
    bridge: tsundere_vm::Bridge<'c, 'e>,
    global: Value<'e>,
    failed: Option<Exception<'e>>,
}

impl Sink for Install<'_, '_> {
    fn function<M, F: TypedFn<M>>(&mut self, name: &str, f: F) {
        let f = self.bridge.function(name, f);
        if let Err(e) = self.global.set(self.ctx, name, f) {
            self.failed.get_or_insert(e);
        }
    }
}

/// The bridges in `ctx`, and their global objects.
pub fn install<'e>(ctx: &Context<'e>, env: &Rc<Env>) -> Result<(), Exception<'e>> {
    for (name, global) in BRIDGES {
        let mut sink = Install { ctx, bridge: ctx.bridge(name).level(1), global: ctx.object(), failed: None };
        define(name, &mut sink, env);
        if let Some(e) = sink.failed {
            return Err(e);
        }
        ctx.global().set(ctx, global, sink.global)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// chisel's table and the functions a context's bridges hold cannot drift apart: a program
    /// that imports every member the table names, with the signature the table gives it, links to
    /// the installed functions.
    #[test]
    fn every_member_of_the_table_links_to_the_installed_function() {
        let host = table();
        let mut source = String::new();
        let mut uses = Vec::new();
        for (bridge, b) in &host.bridges {
            let names: Vec<String> = b.members.keys().map(|m| format!("{m} as {bridge}_{m}")).collect();
            source += &format!("import {{ {} }} from \"host:{bridge}\"\n", names.join(", "));
            uses.extend(b.members.keys().map(|m| format!("{bridge}_{m}")));
        }
        source += &format!("console.log(typeof [{}])\n", uses.join(", "));
        let dir = std::env::temp_dir().join(format!("tsun-host-table-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("all.ts");
        std::fs::write(&file, source).unwrap();
        let built = crate::load::Loader::new(&file)
            .and_then(|loader| crate::bundle::bundle(&loader, crate::bundle::Options { minify: false, debug: true, sourcemap: false, bytecode: true }))
            .map_err(|d| format!("{d:?}"));
        std::fs::remove_dir_all(&dir).unwrap();
        let program = tsundere_vm::Program::from_bytes(&built.unwrap().bytecode.unwrap()).unwrap();
        assert_eq!(program.imports().functions.len(), uses.len());
        assert!(program.imports().functions.iter().all(|f| f.sig.is_some()), "every import is declared with its signature");
        let engine = tsundere_vm::Engine::new().unwrap();
        let ctx = engine.context();
        let env = Rc::new(Env { event_loop: Rc::new(Loop::default()), argv: Vec::new() });
        install(&ctx, &env).unwrap();
        if let Err(e) = ctx.link(&program) {
            panic!("{e}");
        }
    }
}
