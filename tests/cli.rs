//! The built `tsun` binary on the projects in `tests/fixtures` and `examples`: what it prints, where
//! it reports errors, and its exit codes.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Out {
    /// stderr with `\` as `/`, so that paths read the same on every system.
    fn err(&self) -> String {
        self.stderr.replace('\\', "/")
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture(dir: &str) -> PathBuf {
    root().join("tests").join("fixtures").join(dir)
}

/// A fresh directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `tsun <args>` run in `dir`, with `stdin` as its input and `env` added to its environment.
fn tsun_with(dir: &Path, args: &[&str], stdin: &str, env: &[(&str, &str)]) -> Out {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tsun"));
    cmd.args(args).current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().expect("tsun runs");
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    Out { code: out.status.code().unwrap_or(-1), stdout: String::from_utf8_lossy(&out.stdout).into_owned(), stderr: String::from_utf8_lossy(&out.stderr).into_owned() }
}

fn tsun(dir: &Path, args: &[&str]) -> Out {
    tsun_with(dir, args, "", &[])
}

#[track_caller]
fn ok(out: &Out) {
    assert_eq!(out.code, 0, "stdout:\n{}\nstderr:\n{}", out.stdout, out.stderr);
}

#[test]
fn version_and_help() {
    let out = tsun(&root(), &["--version"]);
    ok(&out);
    assert!(out.stdout.starts_with(concat!("tsun ", env!("CARGO_PKG_VERSION"))), "{}", out.stdout);
    // The engine by the version Cargo.lock resolved, chisel by the commit Cargo.toml names.
    let lock = std::fs::read_to_string(root().join("Cargo.lock")).unwrap();
    let engine = lock.lines().skip_while(|l| l.trim() != "name = \"tsundere-vm\"").nth(1).and_then(|l| l.trim().strip_prefix("version = \"")).and_then(|v| v.strip_suffix('"')).unwrap();
    let manifest = std::fs::read_to_string(root().join("Cargo.toml")).unwrap();
    let rev = |dep: &str| manifest.lines().find(|l| l.starts_with(dep)).and_then(|l| l.split("rev = \"").nth(1)).map(|r| r[..7].to_string()).unwrap();
    assert!(out.stdout.contains(&format!("engine tsundere {engine},")) && out.stdout.contains(&format!("chisel {}", rev("chisel-core"))), "{}", out.stdout);
    let help = tsun(&root(), &["--help"]);
    ok(&help);
    assert!(help.stdout.contains("tsun is not Node"), "{}", help.stdout);
    let check = tsun(&root(), &["help", "check"]);
    ok(&check);
    assert!(check.stdout.contains("This is not a TypeScript type checker"), "{}", check.stdout);
    assert!(tsun(&root(), &["check", "--help"]).stdout.contains("not a TypeScript type checker"));
}

#[test]
fn command_lines_tsun_does_not_take_exit_with_2() {
    assert_eq!(tsun(&root(), &[]).code, 2);
    assert_eq!(tsun(&root(), &["--frobnicate"]).code, 2);
    assert_eq!(tsun(&root(), &["run", "--frobnicate", "x.ts"]).code, 2);
    let missing = tsun(&root(), &["no-such-file.ts"]);
    assert_eq!(missing.code, 2);
    assert!(missing.stderr.contains("no-such-file.ts"), "{}", missing.stderr);
    assert_eq!(tsun(&root(), &["build", "examples/hello.ts", "-o"]).code, 2);
}

#[test]
fn hello() {
    let out = tsun(&root(), &["examples/hello.ts", "tests"]);
    ok(&out);
    assert_eq!(out.stdout, "Hello, tests!\n");
    // `run` is the long form; arguments after the file are the program's, options included.
    let out = tsun(&root(), &["run", "examples/hello.ts", "--version"]);
    ok(&out);
    assert_eq!(out.stdout, "Hello, --version!\n");
}

#[test]
fn imports_between_a_program_s_files() {
    let out = tsun(&fixture("imports"), &["main.ts"]);
    ok(&out);
    assert_eq!(
        out.stdout,
        "5 3.14\nhello, tsun\n42 2\nfixture 3\nSIDES,area,default 9 3.142\n[object Module] true\nfrom plain JavaScript\ntrue\n"
    );
}

#[test]
fn a_namespace_is_a_value_with_live_bindings() {
    let out = tsun(&fixture("imports"), &["namespace-value.ts"]);
    ok(&out);
    assert_eq!(out.stdout, "bump,count 2 2 true\nSIDES,area,default function\nPI,add\n");
}

#[test]
fn await_at_the_top_level_of_the_entry() {
    let out = tsun(&fixture("imports"), &["await.ts"]);
    ok(&out);
    assert_eq!(out.stdout, "before\nafter 3\nloop 1\nloop 2\n");
    // What it throws after an `await` is a rejection nothing handles.
    let out = tsun(&fixture("runtime"), &["await-reject.ts"]);
    assert_eq!(out.code, 1);
    assert!(out.err().contains("error: Uncaught (in promise) Error: after await") && out.err().contains("await-reject.ts:2:"), "{}", out.stderr);
}

#[test]
fn errors_of_imports_are_at_their_places() {
    let dir = fixture("imports");
    // A name the module does not export: at the import, the module named as its file.
    let out = tsun(&dir, &["no-export.ts"]);
    assert_eq!(out.code, 1);
    assert!(out.err().contains("error: lib/math.ts has no export \"nope\"\n --> no-export.ts:1:15\n"), "{}", out.stderr);
    // JSON that is not: at its place in the file.
    let out = tsun(&dir, &["bad-json.ts"]);
    assert_eq!(out.code, 1);
    assert!(out.err().contains("not JSON") && out.err().contains("--> bad.json:3:1"), "{}", out.stderr);
    // What tsun does not run, at its place in the module imported; nothing when only its types are.
    let out = tsun(&dir, &["meta-value.ts"]);
    assert_eq!(out.code, 1);
    assert!(out.err().contains("error: `import.meta` is not supported") && out.err().contains("--> lib/meta.ts:2:29"), "{}", out.stderr);
    assert!(out.stdout.is_empty());
    let out = tsun(&dir, &["meta-types.ts"]);
    ok(&out);
    assert_eq!(out.stdout, "here\n");
}

#[test]
fn every_error_of_a_build_is_reported() {
    let out = tsun(&fixture("imports"), &["two-errors.ts"]);
    assert_eq!(out.code, 1);
    let err = out.err();
    assert!(err.contains("cannot find module \"./nothing-here\"") && err.contains("--> two-errors.ts:1:19"), "{err}");
    assert!(err.contains("cannot find package \"no-such-package\"") && err.contains("--> two-errors.ts:2:19"), "{err}");
}

#[test]
fn packages_from_node_modules() {
    let dir = fixture("packages");
    let out = tsun(&dir, &["main.ts"]);
    ok(&out);
    assert_eq!(out.stdout, "hello tsun 1.2.3 42 bonjour\n10\n25\n");
}

#[test]
fn an_import_that_does_not_resolve_is_an_error_at_its_place() {
    let dir = fixture("packages");
    for (file, place, words) in [
        ("missing.ts", "missing.ts:2:22", "cannot find package \"no-such-package\""),
        ("missing-file.ts", "missing-file.ts:1:23", "cannot find module \"./nothing-here\" (from missing-file.ts)"),
        ("node-builtin.ts", "node-builtin.ts:1:26", "tsun has only node:fs, node:fs/promises and node:path of Node's modules"),
        ("not-exported.ts", "not-exported.ts:1:24", "package \"greeter\" does not export \"./hidden\""),
        ("cjs.ts", "cjs.ts:1:19", "is a CommonJS module"),
    ] {
        let out = tsun(&dir, &[file]);
        assert_eq!(out.code, 1, "{file}: {}", out.stderr);
        assert!(out.err().contains(words) && out.err().contains(place), "{file}:\n{}", out.stderr);
        assert!(out.stdout.is_empty(), "{file} ran: {}", out.stdout);
    }
}

#[test]
fn typed_code() {
    let dir = fixture("typed");
    let out = tsun(&dir, &["good.ts"]);
    ok(&out);
    assert_eq!(out.stdout, "4.5 4 4 6 52 2.25 7 12\n");
    // The same without the JIT.
    let plain = tsun_with(&dir, &["good.ts"], "", &[("TSUN_DERE", "0")]);
    ok(&plain);
    assert_eq!(plain.stdout, out.stdout);
}

#[test]
fn typed_examples() {
    let out = tsun(&root(), &["examples/nbody.ts", "1000"]);
    ok(&out);
    // The Benchmarks Game's figures for 1,000 steps.
    assert!(out.stdout.starts_with("-0.169075164\n-0.169087605\n1000 steps, "), "{}", out.stdout);
    let out = tsun(&root(), &["examples/mandelbrot.ts", "100"]);
    ok(&out);
    assert!(out.stdout.contains("100 x 100 points, 481210 steps"), "{}", out.stdout);
    let plain = tsun_with(&root(), &["examples/mandelbrot.ts", "100"], "", &[("TSUN_DERE", "0")]);
    assert_eq!(plain.stdout.lines().next(), out.stdout.lines().next());
}

#[test]
fn check_reports_the_rules_of_typed_code_at_their_places() {
    let dir = fixture("typed");
    let good = tsun(&dir, &["check", "good.ts"]);
    ok(&good);
    assert_eq!(good.stdout, "ok: 1 module checked\n");
    let bad = tsun(&dir, &["check", "bad.ts"]);
    assert_eq!(bad.code, 1);
    let err = bad.err();
    assert!(err.contains("error: the result is f64, but this value is dynamic") && err.contains("--> bad.ts:3:10"), "{err}");
    assert!(err.contains("error: the field `x` is declared f64: a typed field has an initialiser") && err.contains("--> bad.ts:7:3"), "{err}");
    assert!(err.contains("3 |   return x / 2\n  |          ^"), "{err}");
    // `run` refuses it the same way, and runs nothing.
    let run = tsun(&dir, &["bad.ts"]);
    assert_eq!(run.code, 1);
    assert!(run.stdout.is_empty());
}

#[test]
fn timers_and_promises_run_in_order() {
    let out = tsun(&fixture("runtime"), &["order.ts"]);
    ok(&out);
    // What node prints for the same file.
    let expected = "async start\ntop level end\nmicrotask\npromise\nasync after await\ntimeout 0\njob from timeout 0\nmicrotask from timeout 0\n\
timeout 10 with x 7\nasync after 20 ms\ntimeout 30\ninterval 1\ninterval 2\ninterval 3\n";
    assert_eq!(out.stdout, expected);
}

#[test]
fn uncaught_errors_print_their_stack_and_exit_with_1() {
    let dir = fixture("runtime");
    let out = tsun(&dir, &["throw.ts"]);
    assert_eq!(out.code, 1);
    let err = out.err();
    assert!(err.starts_with("error: Uncaught Error: boom\n --> throw.ts:2:3\n"), "{err}");
    assert!(err.contains("2 |   throw new Error(\"boom\")"), "{err}");
    assert!(err.contains("    at inner (throw.ts:2:3)\n    at outer (throw.ts:5:3)\n    at throw.ts:7:1"), "{err}");

    let out = tsun(&dir, &["reject.ts"]);
    assert_eq!(out.code, 1);
    assert!(out.err().contains("error: Uncaught (in promise) TypeError: no data") && out.err().contains("at load (reject.ts:3:3)"), "{}", out.stderr);

    let out = tsun(&dir, &["handled.ts"]);
    ok(&out);
    assert_eq!(out.stdout, "caught later\n");

    let out = tsun(&dir, &["timer-throw.ts"]);
    assert_eq!(out.code, 1);
    assert_eq!(out.stdout, "before\n");
    assert!(out.err().contains("Uncaught RangeError: in a timer") && out.err().contains("timer-throw.ts:3:3"), "{}", out.stderr);

    let out = tsun(&dir, &["microtask-throw.ts"]);
    assert_eq!(out.code, 1);
    assert!(out.err().contains("Uncaught Error: in a microtask"), "{}", out.stderr);

    let out = tsun(&dir, &["throw-value.ts"]);
    assert_eq!(out.code, 1);
    assert_eq!(out.stderr, "error: Uncaught a plain string\n");
}

#[test]
fn a_syntax_error_is_reported_at_its_place() {
    let out = tsun(&fixture("runtime"), &["syntax.ts"]);
    assert_eq!(out.code, 1);
    // The parser's message, labelled by chisel, at its place.
    assert!(out.err().starts_with("error: syntax error: Expected ','") && out.err().contains("--> syntax.ts:3:"), "{}", out.stderr);
}

#[test]
fn exit_ends_the_program_with_its_code() {
    let out = tsun(&fixture("runtime"), &["exit.ts"]);
    assert_eq!(out.code, 3);
    assert_eq!(out.stdout, "leaving\n");
}

#[test]
fn the_tsun_module() {
    let out = tsun_with(&fixture("runtime"), &["tsun-module.ts", "x", "y"], "piped input\n", &[("TSUN_TEST_VALUE", "42")]);
    ok(&out);
    assert_eq!(out.stdout, "argv 4 [\"x\",\"y\"] true true\nenv 42 true\ncwd true\nstdin \"piped input\\n\"\nnamespace argv,cwd,env,exit\n");
}

#[test]
fn build_then_run_the_bytecode_file() {
    let dir = scratch("build");
    let tsb = dir.join("shapes.tsb");
    let built = tsun(&root(), &["build", "examples/multi-file/src/main.ts", "-o", tsb.to_str().unwrap()]);
    ok(&built);
    assert!(built.stderr.contains(", 4 modules)"), "{}", built.stderr);
    let from_source = tsun(&root(), &["examples/multi-file/src/main.ts"]);
    ok(&from_source);
    // From another directory: the file needs nothing beside it.
    let from_file = tsun(&dir, &["shapes.tsb"]);
    ok(&from_file);
    assert_eq!(from_file.stdout, from_source.stdout);
    assert_eq!(from_file.stdout, "rect       12.00\ncircle      3.14\nrect        6.25\ntotal area: 21.392\n");
}

#[test]
fn a_bytecode_file_s_stack_names_the_sources_unless_built_without() {
    let dir = scratch("build-debug");
    let src = fixture("runtime").join("throw.ts");
    let with = dir.join("with.tsb");
    let without = dir.join("without.tsb");
    ok(&tsun(&root(), &["build", src.to_str().unwrap(), "-o", with.to_str().unwrap()]));
    ok(&tsun(&root(), &["build", "--no-debug", src.to_str().unwrap(), "-o", without.to_str().unwrap()]));
    let a = tsun(&dir, &["with.tsb"]);
    assert_eq!(a.code, 1);
    assert!(a.err().contains("at inner (throw.ts:2:3)"), "{}", a.stderr);
    let b = tsun(&dir, &["without.tsb"]);
    assert_eq!(b.code, 1);
    assert!(b.err().contains("Uncaught Error: boom") && !b.err().contains("throw.ts"), "{}", b.stderr);
    // Minified, the two functions are inlined into the top level: one frame is left.
    let min = dir.join("min.tsb");
    ok(&tsun(&root(), &["build", "--minify", src.to_str().unwrap(), "-o", min.to_str().unwrap()]));
    let c = tsun(&dir, &["min.tsb"]);
    assert_eq!(c.code, 1);
    assert!(c.err().contains("Uncaught Error: boom") && c.err().contains("throw.ts:2:3"), "{}", c.stderr);
    assert!(std::fs::metadata(&without).unwrap().len() < std::fs::metadata(&with).unwrap().len());
    // A damaged file is refused.
    let mut bytes = std::fs::read(&with).unwrap();
    let n = bytes.len();
    bytes.truncate(n / 2);
    std::fs::write(dir.join("cut.tsb"), bytes).unwrap();
    let cut = tsun(&dir, &["cut.tsb"]);
    assert_eq!(cut.code, 1);
    assert!(cut.stderr.contains("is a bytecode file this tsun does not run"), "{}", cut.stderr);
}

#[test]
fn build_a_javascript_bundle() {
    let dir = scratch("build-js");
    let js = dir.join("shapes.js");
    let out = tsun(&root(), &["build", "examples/multi-file/src/main.ts", "--sourcemap", "-o", js.to_str().unwrap()]);
    ok(&out);
    // The modules counted with no bytecode compiled: three files and a JSON module.
    assert!(out.stderr.contains(", 4 modules)"), "{}", out.stderr);
    let code = std::fs::read_to_string(&js).unwrap();
    assert!(code.contains("sourceMappingURL=shapes.js.map"));
    // Tree-shaken: the class nothing imports is not in it.
    assert!(!code.contains("triangle"), "{code}");
    let map = std::fs::read_to_string(dir.join("shapes.js.map")).unwrap();
    assert!(map.contains("examples/multi-file/src/main.ts"), "{map}");
    // The bundle is ordinary JavaScript: tsun runs it, and so does node where there is one.
    let again = tsun(&dir, &["shapes.js"]);
    ok(&again);
    assert_eq!(again.stdout, "rect       12.00\ncircle      3.14\nrect        6.25\ntotal area: 21.392\n");
    if let Ok(node) = Command::new("node").arg(&js).output() {
        assert_eq!(String::from_utf8_lossy(&node.stdout), again.stdout);
    }
}

#[test]
fn init_writes_the_declarations() {
    let dir = scratch("init");
    let out = tsun(&dir, &["init"]);
    ok(&out);
    let dts = std::fs::read_to_string(dir.join("tsun.d.ts")).unwrap();
    assert!(dts.contains("declare module \"tsun\"") && dts.contains("type f64 = number") && dts.contains("interface Struct"));
    assert!(std::fs::read_to_string(dir.join("tsconfig.json")).unwrap().contains("\"ES2023\""));
    // A tsconfig.json that is there is kept.
    std::fs::write(dir.join("tsconfig.json"), "{}").unwrap();
    ok(&tsun(&dir, &["init"]));
    assert_eq!(std::fs::read_to_string(dir.join("tsconfig.json")).unwrap(), "{}");
}

/// Every name the "tsun" module exports is declared in tsun.d.ts, and the other way round.
#[test]
fn the_module_and_its_declarations_agree() {
    let module = std::fs::read_to_string(root().join("src/js/tsun.ts")).unwrap();
    let dts = std::fs::read_to_string(root().join("src/js/tsun.d.ts")).unwrap();
    let names = |text: &str, prefixes: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = text
            .lines()
            .filter_map(|l| prefixes.iter().find_map(|p| l.trim_start().strip_prefix(p)))
            .map(|rest| rest.chars().take_while(|c| c.is_alphanumeric()).collect())
            .collect();
        v.sort();
        v
    };
    let decl = &dts[dts.find("declare module \"tsun\" {").unwrap()..];
    let decl = &decl[..decl.find("\n}").unwrap()];
    assert_eq!(names(&module, &["export const ", "export function "]), names(decl, &["export const ", "export function "]));
}

/// Whether node is there to compare with.
fn has_node() -> bool {
    Command::new("node").arg("--version").output().is_ok_and(|o| o.status.success())
}

/// `script` run by node and by tsun (with its JIT and without) in a fresh directory each time (the
/// same one: node's errors on Windows name whole paths): the same output and the same exit code.
#[track_caller]
fn same_as_node(script: &Path, name: &str) {
    if !has_node() {
        eprintln!("node is not installed: {} is not compared with it", script.display());
        return;
    }
    let dir = scratch(name);
    let node = Command::new("node").arg(script).current_dir(&dir).stdin(Stdio::null()).output().expect("node runs");
    let node_out = String::from_utf8_lossy(&node.stdout).into_owned();
    assert!(!node_out.is_empty(), "node printed nothing: {}", String::from_utf8_lossy(&node.stderr));
    for env in [&[][..], &[("TSUN_DERE", "0")][..]] {
        let dir = scratch(name);
        let out = tsun_with(&dir, &[script.to_str().unwrap()], "", env);
        assert_eq!(out.code, node.status.code().unwrap_or(-1), "{env:?} exit code; stderr:\n{}", out.stderr);
        if out.stdout != node_out {
            let first = out.stdout.lines().zip(node_out.lines()).position(|(a, b)| a != b);
            panic!("{} {env:?}: tsun and node differ (first at line {first:?})\n--- tsun\n{}\n--- node\n{node_out}", script.display(), out.stdout);
        }
    }
}

#[test]
fn node_path_answers_as_node() {
    same_as_node(&fixture("node").join("path.mjs"), "node-path");
}

#[test]
fn node_fs_answers_as_node() {
    same_as_node(&fixture("node").join("fs-sync.mjs"), "node-fs-sync");
    same_as_node(&fixture("node").join("fs-promises.mjs"), "node-fs-promises");
}

#[test]
fn the_event_loop_orders_work_as_node() {
    for script in ["order", "interval", "immediate", "rejection", "io-order"] {
        same_as_node(&fixture("loop").join(format!("{script}.mjs")), &format!("loop-{script}"));
    }
}

#[test]
fn a_timer_storm_and_a_thousand_reads() {
    same_as_node(&fixture("loop").join("storm.mjs"), "loop-storm");
    same_as_node(&fixture("loop").join("many-reads.mjs"), "loop-many-reads");
    // Without node to compare with, the outputs as node prints them.
    let dir = scratch("loop-storm-alone");
    let out = tsun(&dir, &[fixture("loop").join("storm.mjs").to_str().unwrap()]);
    ok(&out);
    assert_eq!(out.stdout, "fired 10000 once true in order within a delay true\n");
    let out = tsun(&dir, &[fixture("loop").join("many-reads.mjs").to_str().unwrap()]);
    ok(&out);
    assert_eq!(out.stdout, "1000 true\nafter a timer\n");
}

#[test]
fn exit_codes_of_the_loop() {
    let dir = fixture("runtime");
    // exit() from a long-running interval: its code, and nothing after it (a timer due in a minute
    // is not waited for).
    let start = std::time::Instant::now();
    let out = tsun(&dir, &["interval-exit.ts"]);
    assert_eq!((out.code, out.stdout.as_str()), (4, "exiting after 5\n"), "{}", out.stderr);
    assert!(start.elapsed().as_secs() < 30, "exit() waited for the timer");
    let out = tsun(&dir, &["job-exit.ts"]);
    assert_eq!((out.code, out.stdout.as_str()), (5, "in a job\n"), "{}", out.stderr);
    // An exception in an interval: printed, exit code 1, no more ticks and no other timer.
    let out = tsun(&dir, &["interval-throw.ts"]);
    assert_eq!((out.code, out.stdout.as_str()), (1, "tick 1\ntick 2\n"));
    assert!(out.err().contains("Uncaught Error: in an interval") && out.err().contains("interval-throw.ts:6:16"), "{}", out.stderr);
    // A rejection handled only in a later turn: unhandled when the jobs ran out.
    let out = tsun(&dir, &["rejection-later.ts"]);
    assert_eq!((out.code, out.stdout.as_str()), (1, ""));
    assert_eq!(out.stderr, "error: Uncaught (in promise) Error: too late\n");
}

#[test]
fn the_program_ends_when_its_work_is_done() {
    // The pool's threads, idle once the reads are done, keep nothing waiting (tokio's keep their
    // thread for 10 seconds): well under that, on a machine as busy as it may be.
    let dir = scratch("promptly");
    let start = std::time::Instant::now();
    let out = tsun(&dir, &[fixture("runtime").join("promptly.ts").to_str().unwrap()]);
    ok(&out);
    assert_eq!(out.stdout, "x\ndone\n");
    assert!(start.elapsed().as_secs_f64() < 8.0, "took {:?}", start.elapsed());
}

#[test]
fn names_tsun_does_not_have_are_errors_of_the_build() {
    let out = tsun(&fixture("runtime"), &["not-in-tsun.ts"]);
    assert_eq!(out.code, 1);
    assert!(out.stdout.is_empty());
    let err = out.err();
    for (words, place) in [
        ("error: node:fs has no \"createReadStream\" in tsun\n", "not-in-tsun.ts:1:24"),
        ("error: node:fs has no \"readFile\" in tsun: its callback form is not supported; use readFileSync, or readFile from \"node:fs/promises\"", "not-in-tsun.ts:1:42"),
        ("error: node:fs has no \"exists\" in tsun: its callback form is not supported; use existsSync", "not-in-tsun.ts:2:10"),
        ("error: node:path has no \"matchesGlob\" in tsun", "not-in-tsun.ts:3:16"),
        ("error: the \"tsun\" module has no \"readText\"", "not-in-tsun.ts:4:15"),
    ] {
        assert!(err.contains(words) && err.contains(place), "{words}\n{err}");
    }
    // A callback form called through the default export throws, saying so.
    let dir = scratch("callback-form");
    std::fs::write(dir.join("cb.ts"), "import fs from \"node:fs\"\nfs.readFile(\"x\", () => {})\n").unwrap();
    let out = tsun(&dir, &["cb.ts"]);
    assert_eq!(out.code, 1);
    assert!(out.err().contains("The callback form of fs.readFile (use readFileSync, or readFile from \"node:fs/promises\") is not supported by tsun") && out.err().contains("--> cb.ts:2:1"), "{}", out.stderr);
}

#[test]
fn the_host_s_functions_from_source_a_bytecode_file_and_a_bundle() {
    // From source, a bytecode file (the engine links its imports of host:fs at load) and a
    // JavaScript bundle (which reads them from the globals tsun installs): the same.
    let dir = scratch("host-forms");
    let src = fixture("runtime").join("files.ts");
    let expected = "alpha beta\na.txt,sub true files x,y\n";
    for env in [&[][..], &[("TSUN_DERE", "0")][..]] {
        let out = tsun_with(&dir, &[src.to_str().unwrap(), "x", "y"], "", env);
        ok(&out);
        assert_eq!(out.stdout, expected);
    }
    ok(&tsun(&dir, &["build", src.to_str().unwrap(), "-o", "files.tsb"]));
    let out = tsun(&dir, &["files.tsb", "x", "y"]);
    ok(&out);
    assert_eq!(out.stdout, expected);
    ok(&tsun(&dir, &["build", src.to_str().unwrap(), "-o", "files.js"]));
    let bundle = std::fs::read_to_string(dir.join("files.js")).unwrap();
    assert!(bundle.contains("__tsun_fs") && !bundle.contains("host:fs"), "{bundle}");
}

#[test]
fn a_javascript_bundle_reads_the_host_s_functions_from_globals() {
    let dir = scratch("host-bundle");
    let src = fixture("runtime").join("files.ts");
    ok(&tsun(&dir, &["build", src.to_str().unwrap(), "-o", "files.js"]));
    let out = tsun(&dir, &["files.js", "x", "y"]);
    ok(&out);
    assert_eq!(out.stdout, "alpha beta\na.txt,sub true files x,y\n");
}
