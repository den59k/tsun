//! Packages in `node_modules`: a bare specifier (`lodash-es`, `@scope/pkg/sub`) to the file it
//! names, the way Node finds an ES module, and a package's `#imports`.
//!
//! - The package is the first `node_modules/<name>` from the importer's directory up.
//! - With an `exports` field, only what it exports resolves: a subpath by its key, or by a pattern
//!   key with one `*`, the longest prefix first; a condition object is read in its own order and
//!   takes the first key tsun knows ([`CONDITIONS`]). Without it, `.` is the `module` field, then
//!   `main`, then `index`; a subpath is a file in the package, found as a relative import is.
//! - What a package exports for `require` only, and what Node has built in (but the modules tsun
//!   has, `load.rs`), does not resolve: tsun loads ES modules and is not Node.

use std::path::{Path, PathBuf};

use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

/// The conditions an `exports` or `imports` object is matched against, besides `default`: an ES
/// module (`import`, and the bundlers' `module`), and tsun by name. Not `node`, `require`, `browser`.
pub const CONDITIONS: &[&str] = &["tsun", "import", "module"];

/// JSON with the keys of an object in their order: an `exports` object's conditions are matched in
/// the order the package wrote them.
#[derive(Debug, Clone)]
pub enum Json {
    /// `null`.
    Null,
    /// A number or a boolean: no field tsun reads is one.
    Scalar,
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(o) => o.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Json, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Json;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("JSON")
            }
            fn visit_unit<E>(self) -> Result<Json, E> {
                Ok(Json::Null)
            }
            fn visit_bool<E>(self, _: bool) -> Result<Json, E> {
                Ok(Json::Scalar)
            }
            fn visit_i64<E>(self, _: i64) -> Result<Json, E> {
                Ok(Json::Scalar)
            }
            fn visit_u64<E>(self, _: u64) -> Result<Json, E> {
                Ok(Json::Scalar)
            }
            fn visit_f64<E>(self, _: f64) -> Result<Json, E> {
                Ok(Json::Scalar)
            }
            fn visit_str<E>(self, s: &str) -> Result<Json, E> {
                Ok(Json::Str(s.to_string()))
            }
            fn visit_string<E>(self, s: String) -> Result<Json, E> {
                Ok(Json::Str(s))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Json, A::Error> {
                let mut v = Vec::new();
                while let Some(x) = a.next_element()? {
                    v.push(x);
                }
                Ok(Json::Arr(v))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Json, A::Error> {
                let mut v = Vec::new();
                while let Some((k, x)) = a.next_entry()? {
                    v.push((k, x));
                }
                Ok(Json::Obj(v))
            }
        }
        d.deserialize_any(V)
    }
}

/// A package's `package.json`, read.
fn manifest(dir: &Path) -> Result<Option<Json>, String> {
    let path = dir.join("package.json");
    let Ok(text) = std::fs::read_to_string(&path) else { return Ok(None) };
    serde_json::from_str(&text).map(Some).map_err(|e| format!("{}: {e}", path.display()))
}

/// Node's built-in modules, which a bare specifier may name without `node:`.
const NODE_BUILTINS: &[&str] = &[
    "assert", "async_hooks", "buffer", "child_process", "cluster", "console", "constants", "crypto", "dgram", "diagnostics_channel", "dns", "domain",
    "events", "fs", "http", "http2", "https", "inspector", "module", "net", "os", "path", "perf_hooks", "process", "punycode", "querystring",
    "readline", "repl", "stream", "string_decoder", "sys", "timers", "tls", "trace_events", "tty", "url", "util", "v8", "vm", "wasi",
    "worker_threads", "zlib",
];

const NOT_NODE: &str = "tsun has only node:fs, node:fs/promises and node:path of Node's modules; the process's arguments and environment are in the \"tsun\" module";

/// The package's name and the subpath in it: `@s/p/x/y` is `@s/p` and `./x/y`, `p` is `p` and `.`.
fn split(spec: &str) -> Option<(&str, String)> {
    let mut slashes = spec.match_indices('/').map(|(i, _)| i);
    let end = if spec.starts_with('@') {
        slashes.next()?;
        slashes.next().unwrap_or(spec.len())
    } else {
        slashes.next().unwrap_or(spec.len())
    };
    let (name, rest) = spec.split_at(end);
    if name.is_empty() || name.ends_with('/') {
        return None;
    }
    Some((name, format!(".{rest}")))
}

/// The file a bare specifier names, from `importer`'s directory.
pub fn resolve(importer: &Path, spec: &str) -> Result<PathBuf, String> {
    if let Some(name) = spec.strip_prefix("node:") {
        return Err(format!("\"{spec}\" is Node's built-in module `{name}`: {NOT_NODE}"));
    }
    let Some((name, sub)) = split(spec) else { return Err(format!("\"{spec}\" is not a package name")) };
    let mut dir = importer.parent();
    while let Some(d) = dir {
        let pkg = d.join("node_modules").join(name);
        if pkg.is_dir() {
            return in_package(&pkg, name, &sub);
        }
        dir = d.parent();
    }
    if NODE_BUILTINS.contains(&name) {
        return Err(format!("\"{spec}\" is one of Node's built-in modules: {NOT_NODE}"));
    }
    Err(format!("cannot find package \"{name}\": no node_modules/{name} in {} or a directory above it", importer.parent().map(|p| p.display().to_string()).unwrap_or_default()))
}

/// The file `sub` (`.` or `./x`) names in the package at `pkg`.
fn in_package(pkg: &Path, name: &str, sub: &str) -> Result<PathBuf, String> {
    let json = manifest(pkg)?.unwrap_or(Json::Obj(Vec::new()));
    if let Some(exports) = json.get("exports").filter(|e| !matches!(e, Json::Null)) {
        let target = exports_target(exports, sub).ok_or_else(|| {
            format!(
                "package \"{name}\" does not export \"{sub}\" for an ES module (its package.json \"exports\"; tsun takes the conditions {} and \"default\")",
                CONDITIONS.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")
            )
        })?;
        let file = pkg.join(target.trim_start_matches("./"));
        return if file.is_file() { Ok(file) } else { Err(format!("package \"{name}\" exports \"{sub}\" as {target}, which does not exist")) };
    }
    if sub == "." {
        for field in ["module", "main"] {
            if let Some(entry) = json.get(field).and_then(Json::as_str)
                && let Some(file) = crate::load::probe(&pkg.join(entry))
            {
                return Ok(file);
            }
        }
        return crate::load::probe(&pkg.join("index")).ok_or_else(|| format!("package \"{name}\" has no entry: no \"exports\", \"module\" or \"main\" in its package.json, and no index file"));
    }
    crate::load::probe(&pkg.join(sub.trim_start_matches("./"))).ok_or_else(|| format!("package \"{name}\" has no file \"{sub}\""))
}

/// What an `exports` value maps `sub` to (a path starting `./`), or `None` when it does not export it.
fn exports_target(exports: &Json, sub: &str) -> Option<String> {
    let subpaths = matches!(exports, Json::Obj(o) if o.first().is_some_and(|(k, _)| k.starts_with('.')));
    if !subpaths {
        // A string, an array or a condition object: the package's `.` alone.
        return if sub == "." { target(exports, None) } else { None };
    }
    let Json::Obj(map) = exports else { return None };
    pattern_match(map, sub)
}

/// The target of `key` in a map of subpaths (`exports`) or of `#names` (`imports`): its exact key,
/// else the pattern key with one `*` whose prefix is the longest that matches.
fn pattern_match(map: &[(String, Json)], key: &str) -> Option<String> {
    if let Some((_, t)) = map.iter().find(|(k, _)| k == key && !k.contains('*')) {
        return target(t, None);
    }
    let mut best: Option<(&str, &Json, String)> = None;
    for (k, t) in map {
        let Some(star) = k.find('*') else { continue };
        let (prefix, suffix) = (&k[..star], &k[star + 1..]);
        if key.len() >= k.len() - 1 && key.starts_with(prefix) && key.ends_with(suffix) && best.as_ref().is_none_or(|(p, _, _)| prefix.len() > p.len()) {
            best = Some((prefix, t, key[prefix.len()..key.len() - suffix.len()].to_string()));
        }
    }
    let (_, t, matched) = best?;
    target(t, Some(&matched))
}

/// A target: a path (its `*` the matched part), the first of an array that resolves, the first
/// condition of an object tsun takes; `null` exports nothing.
fn target(t: &Json, matched: Option<&str>) -> Option<String> {
    match t {
        Json::Str(s) if s.starts_with("./") => Some(match matched {
            Some(m) => s.replace('*', m),
            None => s.clone(),
        }),
        Json::Arr(items) => items.iter().find_map(|i| target(i, matched)),
        Json::Obj(conds) => conds.iter().filter(|(k, _)| k == "default" || CONDITIONS.contains(&k.as_str())).find_map(|(_, v)| target(v, matched)),
        _ => None,
    }
}

/// A package's own `#name` import (its package.json `imports`), from the package that holds
/// `importer`.
pub fn resolve_hash(importer: &Path, spec: &str) -> Result<PathBuf, String> {
    let mut dir = importer.parent();
    while let Some(d) = dir {
        if let Some(json) = manifest(d)? {
            let Some(Json::Obj(map)) = json.get("imports") else {
                return Err(format!("\"{spec}\": the package.json of {} has no \"imports\"", d.display()));
            };
            let t = pattern_match(map, spec).ok_or_else(|| format!("\"{spec}\" is not in the \"imports\" of {}", d.join("package.json").display()))?;
            if !t.starts_with("./") {
                // A package's name as the target: resolved as a bare import from the package.
                return resolve(&d.join("package.json"), &t);
            }
            let file = d.join(t.trim_start_matches("./"));
            return if file.is_file() { Ok(file) } else { Err(format!("\"{spec}\" maps to {t}, which does not exist")) };
        }
        dir = d.parent();
    }
    Err(format!("\"{spec}\": no package.json above {}", importer.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(s: &str) -> Json {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn names_and_subpaths() {
        assert_eq!(split("p"), Some(("p", ".".to_string())));
        assert_eq!(split("p/x/y.js"), Some(("p", "./x/y.js".to_string())));
        assert_eq!(split("@s/p"), Some(("@s/p", ".".to_string())));
        assert_eq!(split("@s/p/x"), Some(("@s/p", "./x".to_string())));
        assert_eq!(split("@s"), None);
    }

    #[test]
    fn exports_by_condition_in_the_package_s_order() {
        let e = json(r#"{".": {"require": "./a.cjs", "import": "./a.mjs", "default": "./a.js"}, "./x/*": {"types": "./t/*.d.ts", "default": "./x/*.js"}, "./x/deep/*": "./deep/*.js", "./no": null}"#);
        assert_eq!(exports_target(&e, ".").as_deref(), Some("./a.mjs"));
        assert_eq!(exports_target(&e, "./x/y").as_deref(), Some("./x/y.js"));
        assert_eq!(exports_target(&e, "./x/deep/z").as_deref(), Some("./deep/z.js"));
        assert_eq!(exports_target(&e, "./no"), None);
        assert_eq!(exports_target(&e, "./other"), None);
        let only_require = json(r#"{"require": "./a.cjs"}"#);
        assert_eq!(exports_target(&only_require, "."), None);
        assert_eq!(exports_target(&json(r#""./main.js""#), ".").as_deref(), Some("./main.js"));
        assert_eq!(exports_target(&json(r#"["./a.js"]"#), "./x"), None);
    }
}
