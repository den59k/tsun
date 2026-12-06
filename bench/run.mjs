// The measurements of the README: the typed examples on tsun (the JIT on and off, typed and with
// the annotations replaced by `number`), the same programs on node (with and without its JIT), bun
// and QuickJS, and the start-up of `tsun run`. Each figure is the minimum of the runs.
//
//   node bench/run.mjs [--runs 5] [--tsun target/release/tsun] [--qjs <QuickJS binary>]
//
// The other engines run the bundle `tsun build --no-minify` makes of the same example (the types
// are not in the text), with a few lines in front of it for what the example reads of tsun (its
// arguments) and, for QuickJS's minimal host, `console` and `performance`. The time of the work is
// the program's own (`performance.now()` around it, printed as "<n> ms"); the time of the whole
// process is measured here around its start and end.
//
// QuickJS: a host that defines `print` and `now` and runs a file as a module (the one in the
// tsundere repository, bench/qjs_host.c), given with --qjs or QJS=<path>.

import { spawnSync } from "node:child_process"
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs"
import { join, dirname } from "node:path"
import { fileURLToPath } from "node:url"

const root = join(dirname(fileURLToPath(import.meta.url)), "..")
const arg = (name, fallback) => {
  const i = process.argv.indexOf(name)
  return i >= 0 ? process.argv[i + 1] : fallback
}
const exe = process.platform === "win32" ? ".exe" : ""
const tsun = arg("--tsun", join(root, "target", "release", "tsun" + exe))
const qjs = arg("--qjs", process.env.QJS)
const runs = Number(arg("--runs", "5"))
const out = join(root, "bench", "out")
mkdirSync(out, { recursive: true })

const found = (cmd) => spawnSync(cmd, ["--version"], { encoding: "utf8" }).status === 0

function run(cmd, args, env = {}) {
  const t0 = process.hrtime.bigint()
  const r = spawnSync(cmd, args, { encoding: "utf8", cwd: root, env: { ...process.env, ...env } })
  const wall = Number(process.hrtime.bigint() - t0) / 1e6
  if (r.status !== 0) throw new Error(`${cmd} ${args.join(" ")}: ${r.stderr || r.stdout}`)
  const m = /([\d.]+) ms\s*$/.exec(r.stdout.trim())
  return { work: m ? Number(m[1]) : NaN, wall, stdout: r.stdout }
}

function best(cmd, args, env) {
  let work = Infinity, wall = Infinity
  for (let i = 0; i < runs; i++) {
    const r = run(cmd, args, env)
    work = Math.min(work, r.work)
    wall = Math.min(wall, r.wall)
  }
  return { work, wall }
}

/** The example with its declared types replaced by `number` (and no struct marker). */
function untyped(example) {
  const text = readFileSync(join(root, "examples", example + ".ts"), "utf8")
    .replace(/:\s*(f64|i32)\[\]/g, ": number[]")
    .replace(/:\s*(f64|i32)\b(?!\s*\()/g, ": number")
    .replace(/ implements Struct/g, "")
  const file = join(out, example + ".untyped.ts")
  writeFileSync(file, text)
  return file
}

/** The example as one JavaScript file the other engines run. */
function bundle(example) {
  const js = join(out, example + ".bundle.js")
  const r = spawnSync(tsun, ["build", "--no-minify", join("examples", example + ".ts"), "-o", js], { cwd: root, encoding: "utf8" })
  if (r.status !== 0) throw new Error(r.stderr)
  const shim = `globalThis.__tsun = { args: [] };
if (typeof console === "undefined") globalThis.console = { log: (...a) => print(...a) };
if (typeof performance === "undefined") globalThis.performance = { now: () => now() };
`
  const file = join(out, example + ".js")
  writeFileSync(file, shim + readFileSync(js, "utf8"))
  return file
}

const rows = []
for (const example of ["mandelbrot", "nbody"]) {
  const src = join("examples", example + ".ts")
  const plain = untyped(example)
  const js = bundle(example)
  const row = { example }
  row["tsun, typed, JIT"] = best(tsun, ["run", src])
  row["tsun, typed, interpreter"] = best(tsun, ["run", src], { TSUN_DERE: "0" })
  row["tsun, `number`, JIT"] = best(tsun, ["run", plain])
  row["tsun, `number`, interpreter"] = best(tsun, ["run", plain], { TSUN_DERE: "0" })
  if (found("node")) {
    row["node"] = best("node", [js])
    row["node --jitless"] = best("node", ["--jitless", js])
  }
  if (found("bun")) row["bun"] = best("bun", [js])
  if (qjs && existsSync(qjs)) row["QuickJS"] = best(qjs, [js])
  rows.push(row)
}

const columns = Object.keys(rows[0]).filter((k) => k !== "example")
console.log(`| | ${rows.map((r) => r.example).join(" | ")} |`)
console.log(`|---|${rows.map(() => "---|").join("")}`)
for (const c of columns) {
  console.log(`| ${c} | ${rows.map((r) => (r[c] ? `${r[c].work.toFixed(0)} ms (${r[c].wall.toFixed(0)})` : "")).join(" | ")} |`)
}

// Start-up: a program that prints a line, from source and from its bytecode file.
const hello = join("examples", "hello.ts")
const tsb = join(out, "hello.tsb")
spawnSync(tsun, ["build", hello, "-o", tsb], { cwd: root })
const helloJs = bundle("hello")
console.log("")
console.log("| start-up | ms |")
console.log("|---|---|")
console.log(`| tsun run hello.ts | ${best(tsun, ["run", hello]).wall.toFixed(1)} |`)
console.log(`| tsun run hello.tsb | ${best(tsun, ["run", tsb]).wall.toFixed(1)} |`)
if (found("node")) console.log(`| node hello.js | ${best("node", [helloJs]).wall.toFixed(1)} |`)
if (found("bun")) console.log(`| bun hello.js | ${best("bun", [helloJs]).wall.toFixed(1)} |`)
if (qjs && existsSync(qjs)) console.log(`| QuickJS hello.js | ${best(qjs, [helloJs]).wall.toFixed(1)} |`)
