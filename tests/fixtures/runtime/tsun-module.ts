// The "tsun" module: the command line, the environment, the working directory; and standard input
// through node:fs (`readFileSync(0)`).
import { argv, env, cwd } from "tsun"
import * as tsun from "tsun"
import { readFileSync } from "node:fs"
import { resolve } from "node:path"

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase()
console.log("argv", argv.length, JSON.stringify(argv.slice(2)), same(argv[1], resolve("tsun-module.ts")), /tsun(\.exe)?$/.test(argv[0]))
console.log("env", env.TSUN_TEST_VALUE, env.TSUN_TEST_MISSING === undefined)
console.log("cwd", same(cwd(), resolve(".")))
console.log("stdin", JSON.stringify(readFileSync(0, "utf8")))
console.log("namespace", Object.keys(tsun).sort().join(","))
