#!/usr/bin/env bash
# A release binary does what it is for: `bash .github/smoke.sh <path to tsun>`. Run by the release
# workflow on each binary it can run, before the archive is uploaded (the mac ones after, on a Mac).
set -euo pipefail
BIN="$1"
"$BIN" --version
"$BIN" run examples/hello.ts release
"$BIN" run examples/nbody.ts 1000

# The host's side: files, paths, a timer, the process, from source and from a bytecode file.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cat > "$work/smoke.ts" <<'TS'
import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { readFile } from "node:fs/promises"
import { join } from "node:path"
import { argv } from "tsun"

const dir = argv[2]
mkdirSync(join(dir, "out"), { recursive: true })
writeFileSync(join(dir, "out", "a.txt"), "sync ")
await new Promise<void>((done) => setTimeout(done, 5))
const text = readFileSync(join(dir, "out", "a.txt"), "utf8") + (await readFile(join(dir, "out", "a.txt"), "utf8")).trim()
console.log(text === "sync sync" ? "files ok" : "files WRONG: " + text)
TS
[ "$("$BIN" run "$work/smoke.ts" "$work")" = "files ok" ]
"$BIN" build "$work/smoke.ts" -o "$work/smoke.tsb"
[ "$("$BIN" "$work/smoke.tsb" "$work")" = "files ok" ]
echo "smoke ok"
