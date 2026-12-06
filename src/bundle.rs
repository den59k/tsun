//! The program bundled by chisel and compiled by the engine: chisel reads the modules through
//! tsun's hooks (`load.rs`), links them, tree-shakes them, inlines the struct classes' methods,
//! evaluates the `comptime` calls (with the engine) and checks the declared types by the engine's
//! rules; the engine compiles the tree chisel prints the bundle from, so the bytecode's positions
//! are those of the modules (file, line, column) and its functions keep their real names, with no
//! source map.

use std::collections::HashSet;

use chisel_core::{Hooks, Input, Tree};

use crate::diag::{Diag, Paths};
use crate::load::{BUILTINS, Loader, PRELUDE, builtin_by_key};

/// How a program is bundled.
#[derive(Clone, Copy)]
pub struct Options {
    /// The bundle minified (chisel's SWC minifier: compress and mangle).
    pub minify: bool,
    /// The bytecode file with its debug section (positions and real names).
    pub debug: bool,
    /// A source map of the bundle's text.
    pub sourcemap: bool,
    /// The bytecode file, compiled (else the bundle and the checks only).
    pub bytecode: bool,
}

/// What a bundle made.
pub struct Built {
    pub code: String,
    pub map: Option<String>,
    pub bytecode: Option<Vec<u8>>,
    /// chisel's diagnostics that are not errors.
    pub warnings: Vec<Diag>,
    /// The program's modules bundled (a module only types are imported from is not).
    pub modules: usize,
    /// The program's paths and the files they are.
    pub paths: Paths,
}

/// Bundles the program `loader` reads; with `options.bytecode`, compiles it. chisel's vocabulary is
/// its default, which keys on no SDK's name: only chisel's own names mean something (`f64`, `i32`,
/// `Struct`, `Shared`, `comptime`), and the prelude (`src/js/prelude.ts`) declares them.
pub fn bundle(loader: &Loader, options: Options) -> Result<Built, Vec<Diag>> {
    let input = Input {
        files: Loader::own_files(),
        entry: loader.entry.clone(),
        inject: vec![PRELUDE.to_string()],
        minify: options.minify,
        sourcemap: options.sourcemap,
        // The struct classes' methods inlined and their objects replaced by their fields: only code
        // that declares a struct class (`implements Struct`) is touched.
        fuse: true,
        // The host's functions the built-in modules import (`host:fs`), typed as the host has them.
        host: Some(crate::host::table()),
        ..Default::default()
    };
    let mut compiled = None;
    let mut tree = |tree: Tree| compiled = Some(chisel_tsundere::bytecode_with(tree, &chisel_tsundere::Options { debug: options.debug }));
    let resolve = |importer: &str, spec: &str| loader.resolve(importer, spec);
    let load = |key: &str| loader.load(key);
    let out = chisel_core::bundle(
        input,
        Hooks {
            check: Some(&chisel_tsundere::check),
            // The back end only when there is bytecode to compile.
            tree: if options.bytecode { Some(&mut tree) } else { None },
            comptime: Some(&chisel_tsundere::comptime::evaluate),
            resolve: Some(&resolve),
            load: Some(&load),
        },
    );
    let modules = out.modules.iter().filter(|m| loader.is_program(&m.path)).count();
    let paths = loader.paths();
    if out.error.is_some() {
        // A module refused at its import: the errors in it, at their places, once.
        let mut shown = HashSet::new();
        let mut diags = Vec::new();
        for p in &out.errors {
            match loader.refused(&p.message) {
                Some(found) => {
                    if shown.insert(p.message.clone()) {
                        diags.extend(found);
                    }
                }
                None => diags.push(builtin_export(paths.problem(p), &p.message)),
            }
        }
        return Err(diags);
    }
    let warnings = out.warnings.iter().map(|p| paths.problem(p)).collect();
    let bytecode = match compiled {
        Some(Ok(bytes)) => Some(tsundere_vm::file::with_preamble(&bytes, &format!("// tsun {}\n", env!("CARGO_PKG_VERSION"))).unwrap_or(bytes)),
        Some(Err(e)) => {
            let keys: Vec<&str> = paths.keys().chain([PRELUDE]).chain(BUILTINS.iter().map(|b| b.key)).collect();
            return Err(chisel_core::problems(&e, keys).iter().map(|p| paths.problem(p)).collect());
        }
        None if options.bytecode => return Err(vec![Diag::plain("the bundle gave the compiler no tree (an error of tsun)")]),
        None => None,
    };
    Ok(Built { code: out.code, map: out.map, bytecode, warnings, modules, paths })
}

/// The callback forms of node:fs that node:fs/promises has as promises, and their sync forms.
const CALLBACK_FORMS: &[(&str, &str)] = &[
    ("readFile", "readFileSync"),
    ("writeFile", "writeFileSync"),
    ("appendFile", "appendFileSync"),
    ("stat", "statSync"),
    ("readdir", "readdirSync"),
    ("mkdir", "mkdirSync"),
    ("rm", "rmSync"),
    ("unlink", "unlinkSync"),
    ("rename", "renameSync"),
    ("copyFile", "copyFileSync"),
];

/// chisel's `<key> has no export "x"` for a built-in module, said as what it is: `node:fs has no
/// "createReadStream" in tsun`, and for a callback form of node:fs, what to use instead.
fn builtin_export(diag: Diag, message: &str) -> Diag {
    let parsed = message.split_once(" has no export \"").and_then(|(key, rest)| Some((builtin_by_key(key)?, rest.strip_suffix('"')?)));
    let Some((builtin, name)) = parsed else { return diag };
    let Some(&module) = builtin.specifiers.first() else { return diag };
    if module == "tsun" {
        let text = format!("the \"tsun\" module has no \"{name}\": it has argv, env, cwd and exit; files are node:fs's");
        return Diag { message: text, ..diag };
    }
    let mut text = format!("{module} has no \"{name}\" in tsun");
    if module == "node:fs" {
        if let Some((_, sync)) = CALLBACK_FORMS.iter().find(|(f, _)| *f == name) {
            text += &format!(": its callback form is not supported; use {sync}, or {name} from \"node:fs/promises\"");
        } else if name == "exists" {
            text += ": its callback form is not supported; use existsSync";
        }
    }
    Diag { message: text, ..diag }
}
