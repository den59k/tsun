//! What tsun prints when something is wrong: a message at a place in a source file (the path as
//! the user knows it, the line and column, and the line itself with a caret under the column), and
//! the paths chisel and the engine name, turned back into the files on disk.
//!
//! chisel bundles modules whose keys are tsun's own paths (`/src/main.ts`: `/` is the entry's
//! directory, `load.rs`), and a bytecode file records those. [`Paths`] knows which file each one
//! is; for a bytecode file built elsewhere it knows none, and shows the recorded path without its
//! leading `/` (relative to the directory of the entry it was built from).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use chisel_core::Problem;

/// The modules tsun makes itself (the prelude, the "tsun" module) live under this directory of the
/// map.
pub const OWN_DIR: &str = "/__tsun__/";

/// A place in a source file.
#[derive(Clone, Debug)]
pub struct At {
    /// The path as printed.
    pub shown: String,
    /// The file on disk, read for the excerpt; `None` when there is none to read.
    pub real: Option<PathBuf>,
    /// 1-based.
    pub line: usize,
    /// 1-based, in characters.
    pub col: usize,
}

/// One error or warning.
#[derive(Clone, Debug)]
pub struct Diag {
    pub message: String,
    pub at: Option<At>,
}

impl Diag {
    pub fn plain(message: impl Into<String>) -> Diag {
        Diag { message: message.into(), at: None }
    }

    /// The diagnostic as printed: `error: <message>`, then where and the line.
    pub fn render(&self, kind: &str) -> String {
        let mut out = format!("{kind}: {}\n", self.message);
        if let Some(at) = &self.at {
            out += &location(at);
        }
        out
    }
}

/// ` --> path:line:col` and the line with a caret, as the block under a message.
pub fn location(at: &At) -> String {
    let mut out = format!(" --> {}:{}:{}\n", at.shown, at.line, at.col);
    if let Some(text) = at.real.as_deref().and_then(|p| std::fs::read_to_string(p).ok()) {
        out += &excerpt(&text, at.line, at.col);
    }
    out
}

/// The line `line` of `text` with a caret under column `col`; a long line is cut around the
/// column. Empty when the line does not exist.
pub fn excerpt(text: &str, line: usize, col: usize) -> String {
    let Some(src) = text.lines().nth(line.saturating_sub(1)) else { return String::new() };
    let chars: Vec<char> = src.trim_end_matches('\r').chars().collect();
    let col = col.max(1) - 1;
    // A minified line: a window around the column.
    const WIDTH: usize = 120;
    let (from, to) = if chars.len() > WIDTH {
        let from = col.saturating_sub(WIDTH / 3).min(chars.len());
        (from, (from + WIDTH).min(chars.len()))
    } else {
        (0, chars.len())
    };
    let shown: String = chars[from..to].iter().collect();
    let pad: String = chars[from..col.clamp(from, to)].iter().map(|c| if *c == '\t' { '\t' } else { ' ' }).collect();
    let num = line.to_string();
    let gutter = " ".repeat(num.len());
    let (lead, tail) = (if from > 0 { "..." } else { "" }, if to < chars.len() { "..." } else { "" });
    let lead_pad = " ".repeat(lead.len());
    format!("{gutter} |\n{num} | {lead}{shown}{tail}\n{gutter} | {lead_pad}{pad}^\n")
}

/// The program's paths: tsun's path of each module and the file it is.
pub struct Paths {
    /// tsun's path → the file on disk.
    files: HashMap<String, PathBuf>,
    /// tsun's paths, the longest first (so that one that starts another is tried first).
    known: Vec<String>,
    cwd: PathBuf,
}

impl Paths {
    pub fn new(files: HashMap<String, PathBuf>) -> Paths {
        let mut known: Vec<String> = files.keys().cloned().collect();
        known.sort_by_key(|k| std::cmp::Reverse(k.len()));
        Paths { files, known, cwd: std::env::current_dir().unwrap_or_default() }
    }

    /// The paths of a bytecode file built elsewhere: no file is known.
    pub fn none() -> Paths {
        Paths::new(HashMap::new())
    }

    /// The file on disk tsun's path `p` is.
    pub fn real(&self, p: &str) -> Option<&Path> {
        self.files.get(p).map(PathBuf::as_path)
    }

    /// tsun's path `p` as printed: the file relative to the working directory (absolute when it
    /// is not under it); a module of tsun's own as `tsun:<name>`; an unknown one without its `/`.
    pub fn show(&self, p: &str) -> String {
        if let Some(own) = p.strip_prefix(OWN_DIR) {
            return format!("tsun:{own}");
        }
        match self.real(p) {
            Some(real) => show_file(real, &self.cwd),
            None => p.strip_prefix('/').unwrap_or(p).to_string(),
        }
    }

    /// A place, `p` at `line:col`.
    pub fn at(&self, p: &str, line: usize, col: usize) -> At {
        At { shown: self.show(p), real: self.real(p).map(Path::to_path_buf), line, col }
    }

    /// tsun's paths of the program's modules.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.known.iter().map(String::as_str)
    }

    /// The tsun's path that starts `text` at its first byte and is followed by `:<digit>`: a known
    /// one or one of tsun's own modules, else (with no file known, a bytecode file's stack) any
    /// `/name...`. `alone`: a known or own one followed by nothing that goes on a path, too (a
    /// module a build's message names).
    fn path_at<'t>(&self, text: &'t str, alone: bool) -> Option<&'t str> {
        let goes_on = |c: char| c.is_alphanumeric() || matches!(c, '.' | '/' | '\\' | '_' | '-');
        let followed = |n: usize| text[n..].starts_with(':') && text[n + 1..].starts_with(|c: char| c.is_ascii_digit());
        let ends = |n: usize| alone && !text[n..].starts_with(goes_on);
        for k in &self.known {
            if text.starts_with(k.as_str()) && (followed(k.len()) || ends(k.len())) {
                return Some(&text[..k.len()]);
            }
        }
        if let Some(name) = text.strip_prefix(OWN_DIR) {
            let end = OWN_DIR.len() + name.find(|c: char| !goes_on(c)).unwrap_or(name.len());
            if end > OWN_DIR.len() && (followed(end) || ends(end)) {
                return Some(&text[..end]);
            }
        }
        if self.files.is_empty() && text.starts_with('/') {
            let end = text.find(|c: char| c == ':' || c == ')' || c.is_whitespace()).unwrap_or(text.len());
            if end > 1 && end < text.len() && followed(end) {
                return Some(&text[..end]);
            }
        }
        None
    }

    /// `text` (a stack, an exception's message) with tsun's paths shown as the files they are.
    pub fn rewrite(&self, text: &str) -> String {
        self.rewrite_with(text, false)
    }

    fn rewrite_with(&self, text: &str, alone: bool) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        let mut prev: Option<char> = None;
        while let Some(c) = rest.chars().next() {
            if c == '/'
                && prev.is_none_or(|p| p == '(' || p.is_whitespace())
                && let Some(p) = self.path_at(rest, alone)
            {
                out += &self.show(p);
                rest = &rest[p.len()..];
                prev = Some('x');
                continue;
            }
            out.push(c);
            prev = Some(c);
            rest = &rest[c.len_utf8()..];
        }
        out
    }

    /// The first place in `text` (`<path>:<line>:<col>`) that is in a file of the program (not one
    /// of tsun's own modules): where a stack's excerpt is taken from.
    pub fn first_place(&self, text: &str) -> Option<(String, usize, usize)> {
        let mut i = 0;
        while let Some(off) = text[i..].find('/') {
            let start = i + off;
            let before = text[..start].chars().next_back();
            if before.is_none_or(|p| p == '(' || p.is_whitespace())
                && let Some(p) = self.path_at(&text[start..], false)
                && let Some((line, col)) = line_col(&text[start + p.len() + 1..])
                && !p.starts_with(OWN_DIR)
            {
                return Some((p.to_string(), line, col));
            }
            i = start + 1;
        }
        None
    }

    /// A message of chisel's or of the engine's compiler (`Output.errors`, `warnings`) as a
    /// diagnostic, at its place when it has one, the modules it names shown as their files.
    pub fn problem(&self, p: &Problem) -> Diag {
        let at = match (&p.path, p.line, p.col) {
            (Some(path), Some(line), Some(col)) => Some(self.at(path, line, col)),
            _ => None,
        };
        Diag { message: self.rewrite_with(&p.message, true), at }
    }
}

/// `<line>:<col>` at the start of `text`.
fn line_col(text: &str) -> Option<(usize, usize)> {
    let mut parts = text.splitn(3, ':');
    let line = parts.next()?.parse().ok()?;
    let col: String = parts.next()?.chars().take_while(char::is_ascii_digit).collect();
    Some((line, col.parse().ok()?))
}

/// A file as printed: relative to `cwd` when it is under it.
pub fn show_file(path: &Path, cwd: &Path) -> String {
    match path.strip_prefix(cwd) {
        Ok(rel) if !rel.as_os_str().is_empty() => rel.display().to_string(),
        _ => path.display().to_string(),
    }
}

/// An uncaught exception or rejection as printed: `error: Uncaught <text>`, the place its stack
/// starts at with the line, then the stack.
pub fn uncaught(prefix: &str, text: &str, stack: Option<&str>, paths: &Paths) -> String {
    let mut out = format!("error: {prefix} {}\n", paths.rewrite(text));
    if let Some(stack) = stack.filter(|s| !s.is_empty()) {
        if let Some((p, line, col)) = paths.first_place(stack) {
            out += &location(&paths.at(&p, line, col));
        }
        let _ = writeln!(out, "{}", paths.rewrite(stack.trim_end()));
    }
    out
}

/// Prints diagnostics on stderr.
pub fn print(kind: &str, diags: &[Diag]) {
    let mut out = String::new();
    for d in diags {
        out += &d.render(kind);
    }
    eprint!("{out}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths() -> Paths {
        let mut files = HashMap::new();
        files.insert("/src/main.ts".to_string(), PathBuf::from("/nowhere/proj/src/main.ts"));
        files.insert("/src/main.tsx".to_string(), PathBuf::from("/nowhere/proj/src/main.tsx"));
        let mut p = Paths::new(files);
        p.cwd = PathBuf::from("/nowhere/proj");
        p
    }

    #[test]
    fn paths_in_a_stack_are_the_files() {
        let p = paths();
        let shown = p.rewrite("    at f (/src/main.ts:2:9)\n    at /src/main.ts:4:1").replace('\\', "/");
        assert_eq!(shown, "    at f (src/main.ts:2:9)\n    at src/main.ts:4:1");
        assert_eq!(p.first_place("    at f (/src/main.ts:2:9)"), Some(("/src/main.ts".to_string(), 2, 9)));
        // Not a path: a division, a URL's part.
        assert_eq!(p.rewrite("a/src/main.ts:1:1 x"), "a/src/main.ts:1:1 x");
    }

    #[test]
    fn a_bytecode_file_s_paths_lose_their_slash() {
        let p = Paths::none();
        assert_eq!(p.rewrite("    at f (/src/main.ts:2:9)"), "    at f (src/main.ts:2:9)");
        assert_eq!(p.rewrite("1 / 2:3"), "1 / 2:3");
    }

    #[test]
    fn problems_at_their_places_name_the_files() {
        let p = paths();
        let problem = |path: Option<&str>, message: &str| Problem { path: path.map(str::to_string), line: Some(3), col: Some(7), message: message.to_string() };
        let d = p.problem(&problem(Some("/src/main.ts"), "/src/main.tsx has no export \"x\""));
        assert_eq!(d.message.replace('\\', "/"), "src/main.tsx has no export \"x\"");
        assert_eq!(p.problem(&problem(None, "/__tsun__/tsun.ts has no export \"x\"")).message, "tsun:tsun.ts has no export \"x\"");
        let at = d.at.as_ref().unwrap();
        assert_eq!((at.shown.replace('\\', "/").as_str(), at.line, at.col), ("src/main.ts", 3, 7));
        // A key that goes on is no key; one of the build as a whole has no place.
        assert_eq!(p.problem(&problem(None, "/src/main.tsy and /src/main.ts/x")).message, "/src/main.tsy and /src/main.ts/x");
        assert!(p.problem(&problem(None, "x")).at.is_none());
    }

    #[test]
    fn excerpts_point_at_the_column() {
        assert_eq!(excerpt("a\n  bad()\n", 2, 3), "  |\n2 |   bad()\n  |   ^\n");
        assert_eq!(excerpt("\tx", 1, 2), "  |\n1 | \tx\n  | \t^\n");
    }
}
