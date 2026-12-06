# tsun

tsun runs TypeScript and JavaScript programs from the command line. It is one executable built from
two projects:

- [chisel](https://github.com/letary/chisel), a bundler: it links the program's modules into one
  program and leaves out what is not used;
- [tsundere](https://github.com/letary/tsundere), a TypeScript engine written in Rust: it compiles
  the program to bytecode and runs it, and its JIT compiles typed functions to machine code.

```ts
// hello.ts
import { argv } from "tsun"
import { readFileSync } from "node:fs"

const file = argv[2] ?? "hello.ts"
console.log(`${file}: ${readFileSync(file, "utf8").split("\n").length} lines`)
```

```
$ tsun hello.ts
hello.ts: 7 lines
```

## Install

Download the archive for your system from the [releases](https://github.com/den59k/tsun/releases),
unpack it, and put `tsun` on your `PATH`. There are builds for Windows x64, Linux x64 and arm64, and
macOS (Apple silicon and Intel).

To build it yourself: `cargo build --release` in a checkout (rustup installs the nightly that
`rust-toolchain.toml` names).

## Commands

```
tsun <file> [args...]        run a program (.ts .js) or a bytecode file (.tsb)
tsun build <file> [-o out]   write the program as a bytecode file, or a .js bundle
tsun check <file>            compile without running; report the errors
tsun init [dir]              write tsun.d.ts and a tsconfig.json for an editor
```

## What a program has

- The JavaScript language and its standard library, `console`, timers, promises and an event loop.
- Its own files, JSON files and packages from `node_modules`, as ES modules.
- Files, as in Node: `node:fs`, `node:fs/promises` and `node:path` (a subset of `node:fs`).
- The module `"tsun"`: `argv`, `env`, `cwd()`, `exit()`.

tsun is not Node: there is no `process`, `require`, `Buffer` or any other Node module, and no
networking yet.

## Typed code

TypeScript's types are erased before a program runs. tsun's engine understands a few of its own:
`f64`, `i32`, arrays of them, and classes that `implements Struct`. Code that declares them is
checked when the program is compiled and runs as typed code, which the JIT compiles.

```ts
function steps(x0: f64, y0: f64, maxIter: i32): i32 {
  let x: f64 = 0, y: f64 = 0, i: i32 = 0
  while (i < maxIter && x * x + y * y <= 4.0) {
    const xt: f64 = x * x - y * y + x0
    y = 2.0 * x * y + y0
    x = xt
    i++
  }
  return i
}
```

With the JIT, typed code runs 4 to 11 times faster than the same code untyped. Code without these
types is ordinary JavaScript and runs in the interpreter.

## More

[docs/reference.md](docs/reference.md) has everything in full: the commands and their options, how
modules resolve, the file functions, the event loop, the rules of typed code, the measurements and
what is not there.

## License

MIT
