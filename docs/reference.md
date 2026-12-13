# tsun: the reference

tsun runs TypeScript and JavaScript programs from the command line. It is one executable with two
parts inside:

- **chisel**, a bundler: it reads the program's modules, links them into one program, leaves out
  what is not used, and checks the program's typed code;
- **tsundere**, a TypeScript engine written in Rust: it compiles the linked program to bytecode and
  runs it, and its JIT compiles typed functions to machine code.

tsun is not Node. Its own surface is small and in Bun's shape: the JavaScript language and its
standard library (`Math`, `JSON`, `Map`, promises, typed arrays, regular expressions, ...),
`console`, timers, an event loop, and a built-in module named `"tsun"` for the process's arguments,
environment and exit. For files it is compatible with Node: `node:fs`, `node:fs/promises` and
`node:path` are there, with the functions listed below. Nothing else of Node is: see
[Not there](#not-there).

## Install

Download the archive for your system from the
[releases](https://github.com/den59k/tsun/releases), unpack it, and put `tsun` (`tsun.exe` on
Windows) in a directory on your `PATH`.

| System | Archive |
|---|---|
| Windows x64 | `tsun-x86_64-pc-windows-msvc.zip` |
| Linux x64 | `tsun-x86_64-unknown-linux-musl.tar.gz` |
| Linux arm64 | `tsun-aarch64-unknown-linux-musl.tar.gz` |
| macOS, Apple silicon | `tsun-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `tsun-x86_64-apple-darwin.tar.gz` |

Each archive has its SHA-256 beside it (`<archive>.sha256`, in the form `sha256sum -c` reads).

The Linux binaries are linked statically and run on any distribution. The macOS binaries are not
notarized; if macOS refuses to start one, run `xattr -d com.apple.quarantine tsun` once.

```
tsun --version
```

To build it yourself: install Rust with [rustup](https://rustup.rs), then run
`cargo build --release` in a checkout of this repository; the binary is `target/release/tsun`. The
engine builds only on one nightly version of Rust, which `rust-toolchain.toml` names; rustup
installs it by itself.

## A first program

```ts
// hello.ts
import { argv } from "tsun"

const who: string = argv[2] ?? "world"
console.log(`Hello, ${who}!`)
```

```
$ tsun hello.ts
Hello, world!
$ tsun hello.ts Ada
Hello, Ada!
```

`tsun hello.ts` is short for `tsun run hello.ts`. There is no separate compile step and nothing to
install next to the program. `argv` is tsun's path, the program's file, then the program's
arguments.

For an editor, `tsun init` writes `tsun.d.ts` (the declarations of what tsun gives a program, the
Node modules as tsun has them included) and, if there is none, a `tsconfig.json`. tsun itself needs
neither of them.

## A first typed program

TypeScript's types are erased before a program runs, so they cannot make it faster. tsun's engine
understands a few names that TypeScript sees as plain numbers and classes, and runs code that uses
them as typed code:

- `f64` is a double and `i32` a 32-bit integer. For TypeScript both are `number`.
- `f64(x)` and `i32(x)` convert any value (`+x`, `x | 0`). They are the only way a value whose
  type is not known enters typed code.
- A class that declares its fields `f64` / `i32` is a *typed class*: its numbers are stored
  unboxed, and its methods are inlined where the object is known.
- A typed class that says `implements Struct` is a *value type*: a field declared with it is a
  value its object owns (below).
- `f64[]` and `i32[]` are arrays that only ever hold numbers of that kind, with no holes.

```ts
// mandelbrot.ts
function steps(x0: f64, y0: f64, maxIter: i32): i32 {
  let x: f64 = 0
  let y: f64 = 0
  let i: i32 = 0
  while (i < maxIter && x * x + y * y <= 4.0) {
    const xt: f64 = x * x - y * y + x0
    y = 2.0 * x * y + y0
    x = xt
    i++
  }
  return i
}

let total = 0
for (let py = 0; py < 1000; py++) {
  for (let px = 0; px < 1000; px++) total += steps((px / 1000) * 3.5 - 2.5, (py / 1000) * 2.0 - 1.0, 200)
}
console.log(total)
```

```
$ tsun mandelbrot.ts
48068165
```

Nothing has to be imported or installed for this: tsun supplies `f64`, `i32`, `Struct` and the
other names itself. The same file runs unchanged anywhere `f64` and `i32` are defined as
`type f64 = number` and `function f64(x) { return +x }` (that is what `tsun.d.ts` tells an editor).

A declared type is proved, not trusted. When the program is compiled, every value that flows into
a typed variable, parameter or result must be a literal, arithmetic on typed values, another typed
value, or a gate. `tsun check` reports each place where that does not hold:

```
$ tsun check half.ts
error: the result is f64, but this value is dynamic: convert it with f64(x)
 --> half.ts:2:10
  |
2 |   return x / 2
  |          ^
```

The rules, in short:

- Declare types where values enter: parameters, results, the fields of classes, `f64[]`
  arrays. A local variable without a type takes the type of what is assigned to it.
- `i32 + i32` is an `f64` (it can overflow), unless it is written `i32(a + b)`. A loop counter
  tested by `i < n` stays an `i32`.
- A function with typed parameters or a typed result is declared at the top level of its module
  and called by its name. A method or an arrow function may have typed parameters too: they are
  converted when it is called. A constructor's parameters cannot be typed.
- A typed field has an initialiser: `x: f64 = 0`.
- A value type has only `f64` / `i32` fields (or fields of other value types) and extends nothing.
- A field whose type is a value type is a value its object owns: reading `ship.pos` gives a copy,
  and `ship.pos.x += 1` changes the ship. To keep a reference instead, declare it `Shared<Vec>`.
  (chisel lays such a field out as the owner's own numbers.)

Values can also be computed when the program is compiled: a call of a function marked `comptime`
with constant arguments becomes its value, and `comptime(f)()` evaluates `f` then.

```ts
const squares = comptime(() => Array.from({ length: 16 }, (_, i) => i * i))()   // computed by tsun
const kelvin = comptime((celsius: number) => celsius + 273.15)
console.log(squares[15], kelvin(25), kelvin(Number("25")))   // kelvin(25) is computed by tsun too
```

The engine's rules in full are in tsundere's
[docs/language.md](https://github.com/letary/tsundere/blob/main/docs/language.md) ("Declared
types"), and what chisel does with typed classes, value types and `comptime` in chisel's docs:
[typed classes](https://github.com/letary/chisel/blob/main/docs/fuse.md),
[value types](https://github.com/letary/chisel/blob/main/docs/owned-values.md),
[`comptime`](https://github.com/letary/chisel/blob/main/docs/comptime.md).

Code that declares none of these is ordinary JavaScript and runs as before. Measured below
([What typed code buys](#what-typed-code-buys)): with the JIT, typed code runs 4 to 11 times faster
than the same code untyped, and the typed Mandelbrot about as fast as on node.

## Commands

```
tsun <file> [args...]                 the same as tsun run
tsun run [--minify] <file> [args...]  run a program (.ts .mts .js .mjs) or a bytecode file (.tsb)
tsun build <file> [-o out] [options]  write the program as a bytecode file or a JavaScript bundle
tsun check <file>                     compile the program without running it; report its errors
tsun init [dir]                       write tsun.d.ts and a tsconfig.json
tsun help [command]
tsun --version
```

**run** reads the program from the given file and the modules it imports, bundles them, compiles
the bundle to bytecode in memory and runs it. The arguments after the file are the program's. A
bytecode file (made by `tsun build`) is loaded and checked by the engine's verifier, and run with
no compiler involved. The program ends when nothing is left to do: no promise job, no timer, no
immediate and no file operation in flight ([The event loop](#the-event-loop)).

**build** writes the program as:

- a bytecode file (`.tsb`, the default: `app.ts` gives `app.tsb`). `tsun run app.tsb` starts it
  without parsing or compiling anything. The file belongs to the version of the engine that wrote
  it; another version refuses it, and it has to be built again.
- a JavaScript bundle, when the output ends in `.js`: the program's modules linked into one file of
  ordinary JavaScript, minified unless `--no-minify` is given. The declared types are not in it.
  A bundle that uses `node:fs`, `node:path` or `"tsun"` reads tsun's functions from global objects
  tsun installs (`__tsun_fs`, `__tsun_process`), so it runs on tsun only.

Options: `-o <path>`; `--minify` / `--no-minify`; `--sourcemap` (with a `.js` output, a source map
beside it); `--no-debug` (with a `.tsb` output, leave out the source positions and function names:
a smaller file whose stack traces name places in the file instead).

**check** does what `run` does up to the point of running: it reports syntax errors, imports that
do not resolve, names a module does not export, and breaks of the rules of typed code, each at its
place. It is not a TypeScript type checker and does not check TypeScript's types; use
`tsc --noEmit` with the `tsconfig.json` from `tsun init` for that.

**Errors.** A compile error and an uncaught exception are printed with the file, the line and the
column in the program's own source files, the line itself, and for an exception its stack trace:

```
error: Uncaught Error: boom
 --> src/throw.ts:2:3
  |
2 |   throw new Error("boom")
  |   ^
    at inner (src/throw.ts:2:3)
    at outer (src/throw.ts:5:3)
    at src/throw.ts:7:1
```

The engine compiles the bundler's syntax tree rather than the text of the bundle, so the positions
and the function names are those of the source files, with no source map. (With `--minify`, a
function the minifier inlined into its caller is not in the stack.) A build reports every error it
finds, not the first one. The engine records a stack when an error is thrown: an error rejected
without being thrown (`Promise.reject(new Error("x"))`) has none.

**Exit codes:** 0 when the program ends normally; 1 for an uncaught exception (from the top level,
a timer, an immediate, a promise job or a file operation's callback), a promise rejected with no
handler, or a program that does not compile; 2 for a command line tsun does not accept or a file
it cannot read; the program's own code when it calls `exit(code)`.

**Environment:** `TSUN_DERE=0` runs without the JIT. `CHISEL_TYPES_LOG=1` prints, when a program is
compiled, what became of its declared types (how many were typed, and why any was left out).

## Modules

A program's imports are resolved by tsun, then bundled into one program; only what the program
uses is kept.

What resolves:

- **The program's own files**, by a relative path (`./x`, `../lib/y`) or an absolute one. tsun tries
  the path as written, then with `.ts`, `.mts`, `.js`, `.mjs` added, then `index.ts` (and the
  other three) inside it as a directory. `./x.js` also finds `x.ts`, as TypeScript's own ES module
  style writes it.
- **JSON files**, imported by their full name, as the default export (`import config from
  "./config.json"`).
- **The built-in modules**: `"tsun"`, `node:fs` (also `"fs"`), `node:fs/promises` (also
  `"fs/promises"`) and `node:path` (also `"path"`), before any package of those names.
- **Packages in `node_modules`**, found in the importing file's directory or the nearest one above
  it that has `node_modules/<name>`. With an `exports` field in the package's `package.json`, only
  what it exports resolves: subpaths, `*` patterns, and the conditions `tsun`, `import`, `module`
  and `default`, in the order the package lists them. Without `exports`, the package's entry is its
  `module` field, then `main`, then `index.*`, and a subpath is a file in the package. A package's
  own `#imports` resolve the same way. A package may be shipped as TypeScript, typed code included.
- `import * as ns from "./x"` and `export * as ns from "./x"`: `ns` is the module's namespace
  object, frozen, and its bindings are live (a later change of an exported `let` is seen through
  it). `ns.name` is read as a named import is, so what the program never reads is left out, unless
  `ns` itself is used as a value (passed on, stored, `Object.keys(ns)`).

`await` works at the top level of the program's own file (the one tsun runs): the code after it
runs once the awaited value is there, after every module it imports has run. In a module that is
imported it is an error.

What does not work:

- CommonJS: `require`, `module.exports`, `.cjs` files, and packages that are only CommonJS;
- Node's other built-in modules (`node:os`, `node:http`, ...);
- dynamic `import()` and `import.meta`;
- JSX and `.tsx`, the `paths` of a `tsconfig.json`, URLs, and files that are not code or JSON
  (images, text).

Each is an error that names the file, the line and the column: the import, or the place in the
imported module. A name a built-in module does not have is an error of the build at the import
(`node:fs has no "createReadStream" in tsun`), not a failure when the program runs. A module only
types are imported from (`import type`) is not part of the program, and none of this is checked in
it.

## Files: node:fs, node:fs/promises, node:path

The functions are Node's, with Node's arguments (an encoding or an options object), results and
errors: a failed operation throws (or rejects with) an `Error` with Node's `code` (`ENOENT`,
`EEXIST`, `EISDIR`, `ENOTDIR`, `EACCES`, `EPERM`, `ENOTEMPTY`, ...), `errno`, `syscall`, `path` (and
`dest`) and Node's message (`ENOENT: no such file or directory, open 'data.txt'`); an argument of
the wrong kind is Node's `TypeError` with `code` `ERR_INVALID_ARG_TYPE` or `ERR_INVALID_ARG_VALUE`.
The tests run the same scripts under node and tsun and compare what they print, errors included.

| node:fs | node:fs/promises | |
|---|---|---|
| `readFileSync(path, options?)` | `readFile(path, options?)` | text with an encoding (`"utf8"`, `"latin1"`, `"ascii"`, `"hex"`, `"base64"`, `"base64url"`, `"utf16le"`), else a `Uint8Array`; `readFileSync(0)` reads standard input |
| `writeFileSync(path, data, options?)` | `writeFile(path, data, options?)` | a string in an encoding (UTF-8 by default), a `Uint8Array` or any other typed array or `DataView`, or an `ArrayBuffer`; the flags `w`, `wx`, `a`, `ax`; `writeFileSync(1, ...)` and `(2, ...)` write to standard output and error |
| `appendFileSync(path, data, options?)` | `appendFile(path, data, options?)` | as `writeFile`, at the end of the file |
| `existsSync(path)` | | false for anything that is no path |
| `statSync(path, options?)` | `stat(path)` | `isFile()`, `isDirectory()`, `isSymbolicLink()` and the other tests, `size`, `mode`, `mtimeMs`, `atimeMs`, `ctimeMs`, `birthtimeMs` and their `Date`s; `{ throwIfNoEntry: false }` |
| `readdirSync(path, options?)` | `readdir(path, options?)` | the names, in the system's order; `{ recursive: true }` |
| `mkdirSync(path, options?)` | `mkdir(path, options?)` | `{ recursive: true }` gives the first directory made |
| `rmSync(path, options?)` | `rm(path, options?)` | `{ recursive, force }` |
| `unlinkSync(path)` | `unlink(path)` | |
| `renameSync(from, to)` | `rename(from, to)` | |
| `copyFileSync(src, dest, mode?)` | `copyFile(src, dest, mode?)` | `constants.COPYFILE_EXCL` |

node:fs also has `constants`, `Stats` and `promises` (node:fs/promises); node:fs/promises has
`constants`. A path is a string or the UTF-8 bytes of one. Each module has a default export, an
object of its functions (`import fs from "node:fs"`), and `import * as fs` works as for any module.

node:path is Node's, all of it but `matchesGlob`: `join`, `resolve`, `normalize`, `isAbsolute`,
`relative`, `dirname`, `basename`, `extname`, `parse`, `format`, `toNamespacedPath`, `sep`,
`delimiter`, and `posix` and `win32`. The module's own functions follow the system the program runs
on (Windows' rules on Windows), decided when it runs.

Where tsun differs from Node in these:

- There is no `Buffer`: bytes are a `Uint8Array` (which `console.log` shows as one).
- `writeFile` takes an `ArrayBuffer` too, which Node refuses.
- A `Stats` has the fields above and not `dev`, `ino`, `nlink`, `uid`, `gid`, `rdev`, `blksize`,
  `blocks`; `{ bigint: true }` is refused. On Windows `ctimeMs` is the time of the last write.
- `readdir` refuses `withFileTypes` and encodings other than UTF-8; a file descriptor is only 0
  (read) and 1, 2 (written), and the promise functions take paths only (no `FileHandle`). URL
  objects are not paths. The `mode` of a write or a `mkdir`, and `rm`'s `maxRetries` and
  `retryDelay`, are not used.
- Node's callback functions (`fs.readFile(path, callback)`, ...) are not there: importing one is an
  error of the build that names the promise or the synchronous function to use instead.
- A promise function's error is made when its operation fails, on no frame of the program: its
  stack is empty.

The promise functions run their operation on the event loop's threads ([The event
loop](#the-event-loop)): many may be in flight at once, and the program goes on meanwhile.

## The "tsun" module

```ts
import { argv, env, cwd, exit } from "tsun"
```

| Name | What it is |
|---|---|
| `argv: string[]` | tsun's path, the program's file (both absolute), then the program's arguments: `argv.slice(2)` are the arguments. |
| `env: { [name]: string \| undefined }` | The environment variables as the program started with them, a plain object. |
| `cwd(): string` | The working directory. |
| `exit(code = 0): never` | Ends the program at once with the code; timers, file operations and promise jobs left do not run. |

## The event loop

The program's globals besides the language's: `console` (`log`, `info`, `debug` on standard
output, `warn`, `error` on standard error; objects shown as Node's inspector shows them),
`setTimeout`, `setInterval`, `clearTimeout`, `clearInterval`, `setImmediate`, `clearImmediate`
(a timer is a number), `queueMicrotask` and `performance.now()`.

One thread runs the program's code: the top level, then each callback the loop hands it. The order
is Node's:

1. After the top level and after every callback, the promise jobs run until none is left (a
   promise's reaction, a `queueMicrotask` callback, the code after an `await`).
2. Each turn of the loop runs the timers that are due, in the order they are due, then the order
   they were made. A delay is Node's: 1 ms unless it is a number from 1 to 2³¹ − 1, counted in
   whole milliseconds. A timer a callback makes waits for a later turn.
3. Then the loop hands back the file operations that are done (their promises settle), waiting
   for the next one or the next timer when there is nothing else to do.
4. Then the immediates queued before this step run; one an immediate queues runs in the next turn.

The loop ends, and with it the program, when there is no timer, no immediate and no operation in
flight. An exception nothing catches, in any callback, ends the program with its stack and exit
code 1; so does a promise rejected with no handler once the jobs after it have run (a handler
added by a later job still counts, one added by a timer does not).

## How the built-in modules reach the host

The built-in modules are TypeScript inside the tsun binary (`src/js/`). What they need of the
system they import from **bridges**, modules that are no file: `import { readText, stat } from
"host:fs"`. The engine links each such import to tsun's native function when the program is
loaded, checking the function's signature against the one the program was compiled with, and a
call of it looks nothing up. The bridges:

| Bridge | Its functions | Used by |
|---|---|---|
| `host:fs` | `readText`, `readBytes`, `writeText`, `writeBytes`, `exists`, `stat`, `readDir`, `makeDir`, `remove`, `unlink`, `rename`, `copyFile`, standard input and output; and the same with `Async`, which run on the loop's threads and call back with `(error, value)` | `node:fs`, `node:fs/promises` |
| `host:process` | `argv`, `env`, `cwd`, `exit`, `platform` | `"tsun"`, `node:path` |

The bridges are small and typed (a path is a string, data a `Uint8Array`); Node's shape (the
encodings, the options, the errors) is the modules' TypeScript. tsun declares each native function
once, a typed Rust closure, and makes both the engine's bridge and chisel's table of the bridges'
signatures from it, so the two cannot disagree. A program may import from `host:fs` and
`host:process` itself; they are tsun's internals and change with it.

## What typed code buys

Measured on one machine (AMD Ryzen 9 9900X, Windows 11), tsun 0.1.0, node 24.15.0, bun 1.4.3, and
QuickJS 2026-06-04 (a minimal host that runs a file as a module, built with clang `-O2`). Each figure is the best of 7 runs: the time of
the work as the program measures it with `performance.now()`, and in parentheses the time of the
whole process (start, compile, run, exit). The programs are [examples/mandelbrot.ts](examples/mandelbrot.ts)
(1000 x 1000 points, at most 200 steps each) and [examples/nbody.ts](examples/nbody.ts) (1,000,000
steps). "`number`" is the same file with every `f64` and `i32` annotation replaced by `number` and
the `implements Struct` removed. node, bun and QuickJS run the JavaScript bundle `tsun build` makes
of the same file. `bench/run.mjs` makes this table.

| | Mandelbrot | N-body |
|---|---|---|
| tsun, typed, JIT | **93 ms** (108) | **260 ms** (297) |
| tsun, typed, interpreter (`TSUN_DERE=0`) | 552 ms (563) | 811 ms (822) |
| tsun, `number`, JIT | 995 ms (1008) | 986 ms (1004) |
| tsun, `number`, interpreter | 990 ms (1002) | 975 ms (988) |
| node | 83 ms (129) | 46 ms (87) |
| node `--jitless` | 1628 ms (1676) | 1578 ms (1623) |
| bun | 87 ms (102) | 63 ms (76) |
| QuickJS | 2304 ms (2313) | 1860 ms (1866) |

What the table says:

- The annotations make the difference on tsun: typed code with the JIT is 10.7 times faster than
  the same code untyped on Mandelbrot and 3.8 times on the N-body. Untyped code runs in the
  interpreter whether the JIT is on or not: the JIT compiles only functions of which at least a
  tenth of the instructions are typed.
- Without the JIT, typed code is 1.8 times (Mandelbrot) and 1.2 times (N-body) faster than
  untyped code. tsun's interpreter runs untyped code 1.6 times faster than node without its JIT and
  2 times faster than QuickJS.
- node and bun compile all code with their JITs and need no annotations; they are the reference
  for what is left. tsun's typed Mandelbrot is 1.1 times slower than node's; its typed N-body 5.7
  times slower.
- node's N-body depends on how the class declares its fields: `x: f64 = 0` (the example's form)
  takes 46 ms, `x: f64` with no value takes about 370 ms, because V8 then stores a field that held
  `undefined` first as a boxed value. tsun requires the value (a typed field has an initialiser);
  bun takes the same time either way.

Start-up, for a program that prints one line (best of 7, the whole process):

| | ms |
|---|---|
| `tsun run hello.ts` (read, bundle, compile, run) | 8.2 |
| `tsun run hello.tsb` (load, verify, run) | 6.6 |
| `node hello.js` | 37.8 |
| `bun hello.js` | 11.4 |
| QuickJS `hello.js` | 4.0 |

A program that imports node:fs starts about 26 ms later from source than one that imports nothing
(the built-in modules are about 1,900 lines of TypeScript, bundled and compiled with the program),
and no later from a bytecode file.

The binary for Windows x64 is 17.5 MB (6.8 MB in its zip archive): the engine and its JIT
(Cranelift), chisel, whose parser, linker and minifier (SWC) are in every binary because tsun
bundles and compiles programs itself, and the event loop (tokio's current-thread runtime, its
timers and its pool of threads).

## How it works

1. chisel reads the program from its file and follows its imports; tsun resolves each one to a file
   (its own files, `node_modules`, the built-in modules) and reads it.
2. chisel links the modules into one program, leaves out what nothing uses (down to single methods
   of classes), inlines the methods of typed classes, evaluates the calls marked `comptime`, and
   checks the modules' typed code by the engine's rules. The built-in modules' imports from the
   bridges stay imports, with the signatures tsun's table gives them.
3. The engine compiles chisel's syntax tree, with a table of the declared types beside it, to
   bytecode. A type that holds is compiled typed; the bytecode records the source files' positions
   and function names, and the program's imports from the bridges.
4. The engine verifies the bytecode, links its imports to tsun's functions and runs it; its JIT
   compiles the functions with typed code (a tenth of their instructions at least) to machine code
   with Cranelift. The event loop runs the program's callbacks until nothing is left.

`tsun build` stops after step 3 and writes the bytecode to a file.

## Not there

- Node's other modules and globals: `node:os`, `node:http`, `node:child_process`, ..., `process`,
  `require`, `Buffer`, `__dirname`; Node's callback-style file functions;
- networking (`fetch`, sockets, `serve`);
- child processes, workers and threads;
- a package manager (tsun reads `node_modules`, installed by npm, pnpm, bun or yarn);
- a test runner, a watch mode, a REPL;
- source maps for a browser (`--sourcemap` maps a `.js` bundle to its sources, nothing more);
- JSX;
- `TextEncoder` / `TextDecoder`, `structuredClone`, `URL` and other web APIs.

## License

MIT
