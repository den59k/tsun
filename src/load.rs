//! The program's modules, read from disk as chisel asks for them. chisel bundles from the entry and
//! asks tsun, through its hooks, for each import's module (`resolve`, once for each specifier a
//! module writes) and for each module's text (`load`). The rules of resolution are tsun's:
//!
//! - `./x`, `../x`, `/x`: the file, else `x.ts`, `x.mts`, `x.js`, `x.mjs`, else `x/index.*` with
//!   the same extensions; `./x.js` names `x.ts` when only that exists (TypeScript's ES style).
//!   `.json` is imported by its full name, as its default export (chisel reads it as JSON).
//! - `"tsun"`, `node:fs` (`fs`), `node:fs/promises` (`fs/promises`), `node:path` (`path`): the
//!   built-in modules ([`BUILTINS`], `src/js/`), before any package of that name.
//! - a package's name: `packages.rs`; `#name`: the package's own `imports`.
//!
//! A module's key in chisel's map is its file's path from the entry's directory, under `/`
//! (`/main.ts`, `/lib/x.ts`, `/../shared/y.ts`); chisel's messages and the bytecode file's positions
//! name these, and `diag::Paths` turns them back into the files. tsun's own modules are under
//! `/__tsun__/`.
//!
//! What chisel takes but tsun does not run is found here, as a module is read: CommonJS (an import
//! of such a module is refused at the import), and a dynamic `import()`, `import.meta`,
//! `import x = require`, `export =` (an import of the module is refused, and the errors are shown
//! at their places in it). A refused import fails the bundle only when it imports values: a module
//! only types are imported from is never bundled, and nothing in it is an error.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use chisel_core::Resolved;
use swc_core::common::sync::Lrc;
use swc_core::common::{FileName, SourceMap, Span};
use swc_core::ecma::ast::*;
use swc_core::ecma::parser::{Parser, StringInput, Syntax, TsSyntax, lexer::Lexer};
use swc_core::ecma::visit::{Visit, VisitWith};

use crate::diag::{At, Diag, OWN_DIR, Paths, show_file};

/// The inject entry chisel gets: the names of typed code (`src/js/prelude.ts`).
pub const PRELUDE: &str = "/__tsun__/prelude.ts";
const PRELUDE_SRC: &str = include_str!("js/prelude.ts");

/// A module built into tsun: the specifiers a program imports it by, its key, its source. Its
/// own imports are the host's bridges (`host:fs`) and the other built-in modules, by a relative
/// path (one with no specifier is shared by the others only).
pub struct Builtin {
    pub specifiers: &'static [&'static str],
    pub key: &'static str,
    source: &'static str,
}

pub const BUILTINS: &[Builtin] = &[
    Builtin { specifiers: &["tsun"], key: "/__tsun__/tsun.ts", source: include_str!("js/tsun.ts") },
    Builtin { specifiers: &["node:fs", "fs"], key: "/__tsun__/node/fs.ts", source: include_str!("js/node/fs.ts") },
    Builtin { specifiers: &["node:fs/promises", "fs/promises"], key: "/__tsun__/node/fs/promises.ts", source: include_str!("js/node/fs/promises.ts") },
    Builtin { specifiers: &["node:path", "path"], key: "/__tsun__/node/path.ts", source: include_str!("js/node/path.ts") },
    Builtin { specifiers: &[], key: "/__tsun__/node/internal.ts", source: include_str!("js/node/internal.ts") },
    Builtin { specifiers: &[], key: "/__tsun__/node/fs-shared.ts", source: include_str!("js/node/fs-shared.ts") },
];

/// The built-in module a specifier names.
fn builtin(spec: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|b| b.specifiers.contains(&spec))
}

/// The built-in module whose key is `key`.
pub fn builtin_by_key(key: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|b| b.key == key)
}

/// The built-in module a relative specifier of a built-in module names (`./internal` in
/// `/__tsun__/node/fs.ts`).
fn builtin_relative(importer: &str, spec: &str) -> Option<&'static Builtin> {
    let mut parts: Vec<&str> = importer.split('/').collect();
    parts.pop();
    for part in spec.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    let key = parts.join("/");
    builtin_by_key(&key).or_else(|| builtin_by_key(&format!("{key}.ts")))
}

/// What a module is read as, by its file's name.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Code,
    Json,
}

fn kind(path: &Path) -> Result<Kind, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    if name.ends_with(".d.ts") || name.ends_with(".d.mts") {
        return Err("is a declaration file (types only, nothing to run)".into());
    }
    match ext {
        "ts" | "mts" | "js" | "mjs" => Ok(Kind::Code),
        "json" => Ok(Kind::Json),
        "cjs" | "cts" => Err("is a CommonJS module; tsun loads ES modules only".into()),
        "tsx" | "jsx" => Err("is JSX, which tsun does not compile".into()),
        _ => Err("is not a module tsun loads (.ts, .mts, .js, .mjs, .json)".into()),
    }
}

/// The file a relative import names, found as the module comment says.
pub fn probe(base: &Path) -> Option<PathBuf> {
    if base.is_file() {
        return Some(base.to_path_buf());
    }
    let s = base.as_os_str().to_string_lossy();
    for (js, ts) in [(".js", ".ts"), (".mjs", ".mts")] {
        if let Some(stem) = s.strip_suffix(js) {
            let c = PathBuf::from(format!("{stem}{ts}"));
            if c.is_file() {
                return Some(c);
            }
        }
    }
    for ext in [".ts", ".mts", ".js", ".mjs"] {
        let c = PathBuf::from(format!("{s}{ext}"));
        if c.is_file() {
            return Some(c);
        }
    }
    if base.is_dir() {
        for index in ["index.ts", "index.mts", "index.js", "index.mjs"] {
            let c = base.join(index);
            if c.is_file() {
                return Some(c);
            }
        }
    }
    None
}

/// The path with symbolic links resolved (one module however it is reached, pnpm's links
/// included), without Windows' `\\?\` prefix.
pub fn canonical(path: &Path) -> std::io::Result<PathBuf> {
    let p = std::fs::canonicalize(path)?;
    #[cfg(windows)]
    {
        let s = p.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return Ok(PathBuf::from(format!(r"\\{rest}")));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return Ok(PathBuf::from(rest));
        }
    }
    Ok(p)
}

/// The modules of one program, as chisel asks for them ([`Loader::resolve`], [`Loader::load`]).
pub struct Loader {
    cwd: PathBuf,
    /// The entry's directory: the keys are paths from it.
    base: PathBuf,
    /// The entry's key.
    pub entry: String,
    /// The file each key of the program's modules is.
    files: RefCell<HashMap<String, PathBuf>>,
    /// Each module read, by key: its text, or why an import of it is refused.
    modules: RefCell<HashMap<String, Result<String, String>>>,
    /// The errors in a refused module at their places, by the message its import is refused with.
    refused: RefCell<HashMap<String, Vec<Diag>>>,
}

/// What tsun does not run in a module's text.
enum Refusal {
    /// It is CommonJS: its importers are refused with this message.
    CommonJs(String),
    /// What it uses that tsun does not run, at its places.
    At(Vec<Diag>),
}

impl Loader {
    /// The loader of the program whose entry is `entry`, the entry read (its errors, if any).
    pub fn new(entry: &Path) -> Result<Loader, Vec<Diag>> {
        let cwd = std::env::current_dir().unwrap_or_default();
        let file = canonical(entry).map_err(|e| vec![Diag::plain(format!("cannot read {}: {e}", entry.display()))])?;
        let shown = show_file(&file, &cwd);
        if let Err(why) = kind(&file).and_then(|k| if k == Kind::Code { Ok(()) } else { Err("is not a program (.ts, .mts, .js, .mjs)".into()) }) {
            return Err(vec![Diag::plain(format!("{shown} {why}"))]);
        }
        let base = file.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut l = Loader { cwd, base, entry: String::new(), files: Default::default(), modules: Default::default(), refused: Default::default() };
        l.entry = l.key(&file);
        let text = read(&file, &shown).map_err(|e| vec![Diag::plain(e)])?;
        match l.inspect(&file, &text) {
            Some(Refusal::CommonJs(why)) => return Err(vec![Diag::plain(why)]),
            Some(Refusal::At(diags)) => return Err(diags),
            None => {}
        }
        l.files.get_mut().insert(l.entry.clone(), file);
        l.modules.get_mut().insert(l.entry.clone(), Ok(text));
        Ok(l)
    }

    /// The map chisel starts from: tsun's own modules (the program's it asks for).
    pub fn own_files() -> HashMap<String, String> {
        HashMap::from([(PRELUDE.to_string(), PRELUDE_SRC.to_string())])
    }

    /// chisel's `Hooks::resolve`: the module `spec` names in the module `importer` (keys both), read
    /// here, so that what is wrong with it is an error at the import.
    pub fn resolve(&self, importer: &str, spec: &str) -> Resolved {
        if let Some(b) = builtin(spec) {
            return Resolved::File(b.key.to_string());
        }
        if importer.starts_with(OWN_DIR) {
            return match builtin_relative(importer, spec) {
                Some(b) => Resolved::File(b.key.to_string()),
                None => Resolved::Error(format!("tsun's module {importer} imports \"{spec}\", which it does not have (an error of tsun)")),
            };
        }
        let Some(from) = self.files.borrow().get(importer).cloned() else { return Resolved::Error(format!("cannot find module \"{spec}\"")) };
        let file = match self.find(&from, spec) {
            Ok(f) => f,
            Err(why) => return Resolved::Error(why),
        };
        let key = self.key(&file);
        if !self.modules.borrow().contains_key(&key) {
            let m = self.read_module(&file);
            self.files.borrow_mut().insert(key.clone(), file);
            self.modules.borrow_mut().insert(key.clone(), m);
        }
        match &self.modules.borrow()[&key] {
            Ok(_) => Resolved::File(key),
            Err(why) => Resolved::Error(why.clone()),
        }
    }

    /// chisel's `Hooks::load`: the text of a module `resolve` named (or the entry's).
    pub fn load(&self, key: &str) -> Option<String> {
        if let Some(b) = builtin_by_key(key) {
            return Some(b.source.to_string());
        }
        self.modules.borrow().get(key).and_then(|m| m.as_ref().ok().cloned())
    }

    /// Whether `key` is a module of the program (not one of tsun's own).
    pub fn is_program(&self, key: &str) -> bool {
        self.files.borrow().contains_key(key)
    }

    /// The errors in the module whose import is refused with `message`, at their places.
    pub fn refused(&self, message: &str) -> Option<Vec<Diag>> {
        self.refused.borrow().get(message).cloned()
    }

    /// The program's keys and the files they are.
    pub fn paths(&self) -> Paths {
        Paths::new(self.files.borrow().clone())
    }

    /// The key of a file: its path from the entry's directory, under `/` (`/lib/x.ts`,
    /// `/../shared/y.ts`); on another drive than the entry's, its whole path (`/D:/x.ts`).
    fn key(&self, file: &Path) -> String {
        let name = |c: &Component| c.as_os_str().to_string_lossy().into_owned();
        let (to, from): (Vec<Component>, Vec<Component>) = (file.components().collect(), self.base.components().collect());
        let common = to.iter().zip(&from).take_while(|(a, b)| a == b).count();
        let parts: Vec<String> = if common == 0 {
            to.iter().filter(|c| !matches!(c, Component::RootDir)).map(name).collect()
        } else {
            std::iter::repeat_n("..".to_string(), from.len() - common).chain(to[common..].iter().map(name)).collect()
        };
        format!("/{}", parts.join("/"))
    }

    /// The file `spec` names in `importer` (a file of the program), a module tsun loads.
    fn find(&self, importer: &Path, spec: &str) -> Result<PathBuf, String> {
        let dir = importer.parent().unwrap_or(Path::new("."));
        let file = if spec.starts_with("./") || spec.starts_with("../") || spec == "." || spec == ".." || spec.starts_with('/') {
            let base = if spec.starts_with('/') { PathBuf::from(spec) } else { dir.join(spec) };
            probe(&base).ok_or_else(|| format!("cannot find module \"{spec}\" (from {})", show_file(importer, &self.cwd)))?
        } else if spec.starts_with('#') {
            crate::packages::resolve_hash(importer, spec)?
        } else if spec.contains("://") || spec.starts_with("data:") {
            return Err(format!("\"{spec}\": tsun imports files, not URLs"));
        } else {
            crate::packages::resolve(importer, spec)?
        };
        kind(&file).map_err(|why| format!("\"{spec}\" ({}) {why}", show_file(&file, &self.cwd)))?;
        Ok(canonical(&file).unwrap_or(file))
    }

    /// A module's text, or why an import of it is refused.
    fn read_module(&self, file: &Path) -> Result<String, String> {
        let shown = show_file(file, &self.cwd);
        let text = read(file, &shown)?;
        match self.inspect(file, &text) {
            None => Ok(text),
            Some(Refusal::CommonJs(why)) => Err(why),
            Some(Refusal::At(diags)) => {
                let message = format!("{shown} uses what tsun does not run");
                self.refused.borrow_mut().insert(message.clone(), diags);
                Err(message)
            }
        }
    }

    /// What tsun does not run in the module `file` whose text is `text`. Only a text that may
    /// hold some of it ([`suspect`]) is parsed; a syntax error is chisel's to report.
    fn inspect(&self, file: &Path, text: &str) -> Option<Refusal> {
        if kind(file).ok()? != Kind::Code || !suspect(text) {
            return None;
        }
        let cm: Lrc<SourceMap> = Default::default();
        let fm = cm.new_source_file(Lrc::new(FileName::Custom(file.display().to_string())), text.to_string());
        let lexer = Lexer::new(Syntax::Typescript(TsSyntax { tsx: false, ..Default::default() }), EsVersion::Es2022, StringInput::from(&*fm), None);
        let module = Parser::new_from(lexer).parse_module().ok()?;
        let mut uses = Uses::default();
        module.visit_with(&mut uses);
        let has_esm = module.body.iter().any(|i| matches!(i, ModuleItem::ModuleDecl(_)));
        if !has_esm && (uses.require || uses.module_exports) {
            let shown = show_file(file, &self.cwd);
            return Some(Refusal::CommonJs(format!("{shown} is a CommonJS module (it uses require or module.exports); tsun loads ES modules only")));
        }
        let mut found: Vec<(Span, &str)> = Vec::new();
        for item in &module.body {
            match item {
                ModuleItem::ModuleDecl(ModuleDecl::TsImportEquals(i)) if !i.is_type_only && matches!(i.module_ref, TsModuleRef::TsExternalModuleRef(_)) => {
                    found.push((i.span, "`import x = require(...)` is CommonJS; tsun loads ES modules only: write `import x from \"...\"`"));
                }
                ModuleItem::ModuleDecl(ModuleDecl::TsExportAssignment(a)) => {
                    found.push((a.span, "`export = ...` is CommonJS; tsun loads ES modules only: write `export default ...`"));
                }
                _ => {}
            }
        }
        if let Some(span) = uses.dynamic_import {
            found.push((span, "dynamic `import()` is not supported: tsun bundles the program before it runs; use a static `import`"));
        }
        if let Some(span) = uses.import_meta {
            found.push((span, "`import.meta` is not supported: the program runs as one bundled script"));
        }
        if found.is_empty() {
            return None;
        }
        let at = |span: Span| {
            let loc = cm.lookup_char_pos(span.lo);
            At { shown: show_file(file, &self.cwd), real: Some(file.to_path_buf()), line: loc.line, col: loc.col.0 + 1 }
        };
        Some(Refusal::At(found.into_iter().map(|(span, message)| Diag { message: message.to_string(), at: Some(at(span)) }).collect()))
    }
}

/// A file's text: UTF-8, without a byte order mark.
fn read(file: &Path, shown: &str) -> Result<String, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("cannot read {shown}: {e}"))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{shown} is not UTF-8 text"))?;
    Ok(text.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(text))
}

/// Whether `text` may hold what [`Uses`] and the declarations `inspect` looks at find: `import`
/// before `(` or `.`, `export` before `=`, `require`, `exports` (or a comment where the parenthesis
/// would be, or an escape, which may spell a name). Most modules hold none, and are not parsed.
fn suspect(text: &str) -> bool {
    let before = |word: &str, next: &[char]| text.match_indices(word).any(|(i, _)| text[i + word.len()..].trim_start().starts_with(next));
    text.contains("require") || text.contains("exports") || text.contains("\\u") || before("import", &['(', '.', '/']) || before("export", &['=', '/'])
}

/// What a module uses that tsun refuses (`import()`, `import.meta`), and whether it reads as
/// CommonJS (`require(...)`, `module.exports`, `exports.x`).
#[derive(Default)]
struct Uses {
    dynamic_import: Option<Span>,
    import_meta: Option<Span>,
    require: bool,
    module_exports: bool,
}

impl Visit for Uses {
    fn visit_call_expr(&mut self, c: &CallExpr) {
        match &c.callee {
            Callee::Import(_) => {
                self.dynamic_import.get_or_insert(c.span);
            }
            Callee::Expr(e) => {
                if matches!(&**e, Expr::Ident(i) if &*i.sym == "require") {
                    self.require = true;
                }
            }
            _ => {}
        }
        c.visit_children_with(self);
    }

    fn visit_meta_prop_expr(&mut self, m: &MetaPropExpr) {
        if m.kind == MetaPropKind::ImportMeta {
            self.import_meta.get_or_insert(m.span);
        }
    }

    fn visit_member_expr(&mut self, m: &MemberExpr) {
        if let Expr::Ident(o) = &*m.obj {
            let exports = matches!(&m.prop, MemberProp::Ident(p) if &*p.sym == "exports");
            if (&*o.sym == "module" && exports) || &*o.sym == "exports" {
                self.module_exports = true;
            }
        }
        m.visit_children_with(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_text_that_may_hold_what_tsun_refuses_is_parsed() {
        for plain in ["import { a } from \"./a\"\nexport const b = a\n", "export default function f() {}\nexport { x as y }\n", "import type { T } from \"t\"\nexport type U = T\n"] {
            assert!(!suspect(plain), "{plain}");
        }
        for odd in ["const m = import(\"./m\")", "import /* c */ (\"./m\")", "console.log(import.meta.url)", "export = 1", "const x = require(\"x\")", "exports.a = 1", "const r = requ\\u0069re"] {
            assert!(suspect(odd), "{odd}");
        }
    }
}
