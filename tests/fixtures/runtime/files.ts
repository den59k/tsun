// node:fs, node:fs/promises, node:path and "tsun" in one program: run from source, from a
// bytecode file, and as a JavaScript bundle (which reads the host's functions from globals).
import { mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { readFile, writeFile } from "node:fs/promises"
import { basename, join } from "node:path"
import { argv, cwd } from "tsun"

const dir = join(cwd(), "files-out")
rmSync(dir, { recursive: true, force: true })
mkdirSync(join(dir, "sub"), { recursive: true })
writeFileSync(join(dir, "a.txt"), "alpha")
await writeFile(join(dir, "sub", "b.txt"), new Uint8Array([98, 101, 116, 97]))
console.log(readFileSync(join(dir, "a.txt"), "utf8"), await readFile(join(dir, "sub", "b.txt"), "utf8"))
console.log(readdirSync(dir).sort().join(","), statSync(join(dir, "sub")).isDirectory(), basename(argv[1]).replace(/\.\w+$/, ""), argv.slice(2).join(","))
rmSync(dir, { recursive: true })
