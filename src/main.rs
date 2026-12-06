//! tsun: runs TypeScript and JavaScript programs. chisel bundles a program's modules into one and
//! checks its typed code; the tsundere engine compiles the bundle to bytecode and runs it, with the
//! timers, the event loop and the "tsun" module this crate adds. The parts:
//!
//! - `load.rs`: the modules chisel asks for, their imports resolved (the program's files, packages
//!   in `node_modules`, the built-in modules "tsun", node:fs, node:fs/promises, node:path) and read;
//! - `bundle.rs`: chisel and the engine's compiler;
//! - `runtime.rs`: the engine and the globals tsun adds; `event_loop.rs`: the loop that runs the
//!   timers, the immediates and the work done on other threads;
//! - `host.rs`: the host's functions the built-in modules import (`host:fs`, `host:process`);
//! - `diag.rs`: errors at their places in the user's files.
//!
//! Exit codes: 0 done; 1 the program threw, rejected with no handler, or did not compile; 2 a
//! command line tsun does not take or a file it cannot read; a program's `exit(code)` its code.

mod bundle;
mod diag;
mod event_loop;
mod host;
mod load;
mod packages;
mod runtime;

use std::path::{Path, PathBuf};

use diag::Diag;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The JIT is in this build (`dere`, x86_64 and aarch64: Cargo.toml).
const JIT: bool = cfg!(any(target_arch = "x86_64", target_arch = "aarch64"));

/// The stack of the thread tsun runs on: the engine's JS takes up to `runtime::STACK_BUDGET` of it,
/// and chisel's passes recurse over deep trees.
const STACK: usize = 64 << 20;

const HELP: &str = "\
tsun: runs TypeScript and JavaScript programs

Usage:
  tsun <file> [args...]                 the same as `tsun run <file> [args...]`
  tsun run [options] <file> [args...]   run a program (.ts, .mts, .js, .mjs) or a bytecode file (.tsb)
  tsun build [options] <file> [-o out]  write the program's bytecode file (.tsb) or its bundle (.js)
  tsun check <file>                     check the program as `run` compiles it, without running it
  tsun init [dir]                       write tsun.d.ts and a tsconfig.json for an editor
  tsun help [command]                   this text, or a command's
  tsun --version

A program's imports are its own files, packages in node_modules that are ES modules, the
built-in module \"tsun\" (argv, env, cwd, exit), and node:fs, node:fs/promises and node:path.
tsun is not Node: it has no other Node module, no process, require or Buffer.

Environment:
  TSUN_DERE=0          run without the JIT
  CHISEL_TYPES_LOG=1   print what became of the declared types when a program is compiled
";

const HELP_RUN: &str = "\
tsun run [options] <file> [args...]

Bundles the program from <file> (its imports with it), compiles it to bytecode in memory and runs
it; a bytecode file (.tsb, from `tsun build`) is loaded, verified and run as it is. The arguments
after <file> are the program's (the \"tsun\" module's `argv` from its third element). The program
ends when no promise job, no timer, no immediate and no file operation is left; an uncaught
exception or an unhandled rejection prints its stack and exits with code 1.

Options (before <file>):
  --minify      minify the bundle before it is compiled (off by default)
";

const HELP_BUILD: &str = "\
tsun build [options] <file> [-o <out>]

Writes the program from <file> as a bytecode file (by default <file> with the extension .tsb),
which `tsun run` loads with no compiling, or, when <out> ends in .js, as its bundle: one
JavaScript file with the program's modules linked (the declared types are not in it).

Options:
  -o, --out <path>  the file to write
  --minify          minify (the default for a .js output)
  --no-minify       do not minify (the default for a .tsb output: the program `run` runs, with
                    every function in its stacks)
  --sourcemap       with a .js output: a source map beside it (<out>.map)
  --no-debug        with a .tsb output: without the source positions and function names
                    (a stack then names places in the file); a smaller file
";

const HELP_CHECK: &str = "\
tsun check <file>

Reads, bundles and compiles the program from <file> as `tsun run` would, without running it, and
reports what stops it: a syntax error, an import that does not resolve, and the rules the engine
holds typed code to (`f64` / `i32` declarations, struct classes, dense arrays). Each error is
printed at its place, and the exit code is 1 when there is one.

This is not a TypeScript type checker: it does not check TypeScript's types. For those, run
`tsc --noEmit` with the tsconfig.json that `tsun init` writes.
";

const HELP_INIT: &str = "\
tsun init [dir]

Writes into <dir> (the working directory by default) the declarations an editor needs for a
program tsun runs: tsun.d.ts (the names of typed code, the timers, `console`, the \"tsun\" module,
node:fs, node:fs/promises and node:path as tsun has them), and a tsconfig.json when there is none.
tsun itself needs neither.
";

fn main() {
    runtime::start_clock();
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    // On a thread with a deep stack: the engine's JS and chisel's recursive passes take it.
    let code = std::thread::Builder::new()
        .name("tsun".into())
        .stack_size(STACK)
        .spawn(move || command(args))
        .map(|t| t.join().unwrap_or(101))
        .unwrap_or_else(|e| {
            eprintln!("error: cannot start: {e}");
            2
        });
    runtime::exit(code);
}

/// A command line that tsun does not take: the message and the exit code 2.
fn usage(message: &str) -> i32 {
    eprintln!("error: {message}\n(tsun help: how tsun is used)");
    2
}

fn command(args: Vec<String>) -> i32 {
    let Some(first) = args.first() else {
        eprint!("{HELP}");
        return 2;
    };
    match first.as_str() {
        "-h" | "--help" | "help" => help(args.get(1).map(String::as_str)),
        "-V" | "--version" | "version" => {
            println!(
                "tsun {VERSION} (engine tsundere {}, bytecode format {}, bundler chisel {}, JIT {})",
                env!("TSUN_ENGINE_VERSION"),
                tsundere_vm::file::VERSION,
                env!("TSUN_CHISEL_REV"),
                if JIT { "on" } else { "not in this build" }
            );
            0
        }
        "run" => run_command(&args[1..]),
        "build" => build_command(&args[1..]),
        "check" => check_command(&args[1..]),
        "init" => init_command(&args[1..]),
        s if s.starts_with('-') => usage(&format!("unknown option {s}")),
        _ => run_command(&args),
    }
}

fn help(topic: Option<&str>) -> i32 {
    match topic {
        None => print!("{HELP}"),
        Some("run") => print!("{HELP_RUN}"),
        Some("build") => print!("{HELP_BUILD}"),
        Some("check") => print!("{HELP_CHECK}"),
        Some("init") => print!("{HELP_INIT}"),
        Some(other) => return usage(&format!("no command {other}")),
    }
    0
}

fn wants_help(args: &[String]) -> bool {
    args.iter().any(|a| a == "-h" || a == "--help")
}

fn run_command(args: &[String]) -> i32 {
    let mut minify = false;
    let mut i = 0;
    while let Some(a) = args.get(i).filter(|a| a.starts_with('-')) {
        match a.as_str() {
            "--minify" => minify = true,
            "-h" | "--help" => return help(Some("run")),
            other => return usage(&format!("unknown option {other} for run")),
        }
        i += 1;
    }
    let Some(file) = args.get(i) else { return usage("run: which file?") };
    run_file(Path::new(file), &args[i + 1..], minify)
}

fn run_file(file: &Path, args: &[String], minify: bool) -> i32 {
    let bytes = match std::fs::read(file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error: cannot read {}: {e}", file.display());
            return 2;
        }
    };
    // The "tsun" module's `argv`: tsun's path, the program's file, its arguments.
    let path = |p: &Path| load::canonical(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().into_owned();
    let exe = std::env::current_exe().map(|p| path(&p)).unwrap_or_else(|_| "tsun".to_string());
    let argv: Vec<String> = [exe, path(file)].into_iter().chain(args.iter().cloned()).collect();
    if tsundere_vm::file::is_bytecode(&bytes) {
        return match tsundere_vm::Program::from_bytes(&bytes) {
            Ok(program) => runtime::run(&program, argv, &diag::Paths::none()),
            Err(e) => {
                let built_by = tsundere_vm::file::preamble(&bytes).map(|p| p.trim().trim_start_matches("// ").to_string()).filter(|p| !p.is_empty());
                let note = match built_by {
                    Some(b) if !tsundere_vm::file::fits(&bytes) => format!(" (it was built by {b}; this is tsun {VERSION}: build it again)"),
                    _ if !tsundere_vm::file::fits(&bytes) => " (another version of the engine wrote it: build it again)".to_string(),
                    _ => String::new(),
                };
                eprintln!("error: {} is a bytecode file this tsun does not run: {e}{note}", file.display());
                1
            }
        };
    }
    let built = match compile(file, bundle::Options { minify, debug: true, sourcemap: false, bytecode: true }) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let bytecode = built.bytecode.expect("asked for the bytecode");
    match tsundere_vm::Program::from_bytes(&bytecode) {
        Ok(program) => runtime::run(&program, argv, &built.paths),
        Err(e) => {
            eprintln!("error: the compiled program does not load (an error of tsun or the engine): {e}");
            1
        }
    }
}

/// The program read and bundled; on failure its errors printed and the exit code.
fn compile(file: &Path, options: bundle::Options) -> Result<bundle::Built, i32> {
    if !file.is_file() {
        eprintln!("error: cannot read {}: no such file", file.display());
        return Err(2);
    }
    let failed = |diags: Vec<Diag>| {
        diag::print("error", &diags);
        1
    };
    let loader = load::Loader::new(file).map_err(failed)?;
    let built = bundle::bundle(&loader, options).map_err(failed)?;
    diag::print("warning", &built.warnings);
    Ok(built)
}

fn build_command(args: &[String]) -> i32 {
    if wants_help(args) {
        return help(Some("build"));
    }
    let (mut minify, mut debug, mut sourcemap) = (None, true, false);
    let (mut file, mut out): (Option<&String>, Option<&String>) = (None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" | "--out" => match it.next() {
                Some(o) => out = Some(o),
                None => return usage("build: -o takes a path"),
            },
            "--minify" => minify = Some(true),
            "--no-minify" => minify = Some(false),
            "--sourcemap" => sourcemap = true,
            "--no-debug" => debug = false,
            s if s.starts_with('-') => return usage(&format!("unknown option {s} for build")),
            _ if file.is_none() => file = Some(a),
            _ => return usage("build takes one file"),
        }
    }
    let Some(file) = file else { return usage("build: which file?") };
    let file = Path::new(file);
    let out = out.map(PathBuf::from).unwrap_or_else(|| file.with_extension("tsb"));
    let js = out.extension().is_some_and(|e| e.eq_ignore_ascii_case("js") || e.eq_ignore_ascii_case("mjs"));
    if js && !debug {
        return usage("build: --no-debug is for a .tsb output");
    }
    if !js && sourcemap {
        return usage("build: --sourcemap is for a .js output");
    }
    // A bundle is minified unless asked not to be; a bytecode file is what `run` compiles: minifying
    // would save little (names are in its debug section either way) and inline functions out of
    // its stacks.
    let minify = minify.unwrap_or(js);
    let built = match compile(file, bundle::Options { minify, debug, sourcemap, bytecode: !js }) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let write = |path: &Path, bytes: &[u8]| -> Result<(), i32> {
        std::fs::write(path, bytes).map_err(|e| {
            eprintln!("error: cannot write {}: {e}", path.display());
            1
        })
    };
    let modules = built.modules;
    if js {
        let mut code = built.code;
        if let Some(map) = built.map {
            let map_path = PathBuf::from(format!("{}.map", out.display()));
            let name = map_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if let Err(c) = write(&map_path, source_map(&map, &built.paths, &out).as_bytes()) {
                return c;
            }
            code += &format!("//# sourceMappingURL={name}\n");
        }
        if let Err(c) = write(&out, code.as_bytes()) {
            return c;
        }
    } else if let Err(c) = write(&out, &built.bytecode.expect("asked for the bytecode")) {
        return c;
    }
    let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
    eprintln!("wrote {} ({} bytes, {} module{})", out.display(), size, modules, if modules == 1 { "" } else { "s" });
    0
}

/// chisel's source map with its `sources` (tsun's paths of the modules) as the files, relative to
/// the map's directory.
fn source_map(map: &str, paths: &diag::Paths, out: &Path) -> String {
    let Ok(mut json) = serde_json::from_str::<serde_json::Value>(map) else { return map.to_string() };
    let dir = load::canonical(out.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."))).unwrap_or_default();
    if let Some(sources) = json.get_mut("sources").and_then(|s| s.as_array_mut()) {
        for s in sources {
            let Some(p) = s.as_str().and_then(|p| paths.real(p)) else { continue };
            *s = serde_json::Value::String(relative(p, &dir).replace('\\', "/"));
        }
    }
    json.to_string()
}

/// `path` relative to the directory `from` (`../src/x.ts`).
fn relative(path: &Path, from: &Path) -> String {
    let (a, b): (Vec<_>, Vec<_>) = (path.components().collect(), from.components().collect());
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if common == 0 {
        return path.display().to_string();
    }
    let mut parts: Vec<String> = std::iter::repeat_n("..".to_string(), b.len() - common).collect();
    parts.extend(a[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    parts.join("/")
}

fn check_command(args: &[String]) -> i32 {
    if wants_help(args) {
        return help(Some("check"));
    }
    let [file] = args else { return usage("check takes one file") };
    if file.starts_with('-') {
        return usage(&format!("unknown option {file} for check"));
    }
    match compile(Path::new(file), bundle::Options { minify: false, debug: true, sourcemap: false, bytecode: true }) {
        Ok(built) => {
            println!("ok: {} module{} checked", built.modules, if built.modules == 1 { "" } else { "s" });
            0
        }
        Err(code) => code,
    }
}

const DTS: &str = include_str!("js/tsun.d.ts");
const TSCONFIG: &str = include_str!("js/tsconfig.json");

fn init_command(args: &[String]) -> i32 {
    if wants_help(args) {
        return help(Some("init"));
    }
    let dir = match args {
        [] => Path::new("."),
        [d] if !d.starts_with('-') => Path::new(d.as_str()),
        _ => return usage("init takes one directory"),
    };
    let result = (|| -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let dts = dir.join("tsun.d.ts");
        let existed = dts.exists();
        std::fs::write(&dts, DTS)?;
        println!("{} {}", if existed { "updated" } else { "wrote" }, dts.display());
        let tsconfig = dir.join("tsconfig.json");
        if tsconfig.exists() {
            println!("kept {}: for tsun's globals it needs \"lib\": [\"ES2023\"] and \"types\": [] (no DOM, no Node), and tsun.d.ts among its files", tsconfig.display());
        } else {
            std::fs::write(&tsconfig, TSCONFIG)?;
            println!("wrote {}", tsconfig.display());
        }
        Ok(())
    })();
    match result {
        Ok(()) => 0,
        Err(e) => {
            diag::print("error", &[Diag::plain(format!("cannot write into {}: {e}", dir.display()))]);
            1
        }
    }
}
