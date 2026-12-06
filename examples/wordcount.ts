// Counts the words of the text files in a directory and writes a report, with node:fs.
//
//   tsun run examples/wordcount.ts <dir> [report.txt]
//   echo "some text" | tsun run examples/wordcount.ts -

import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { argv, exit } from "tsun"

const [source, out] = argv.slice(2)
if (source === undefined) {
  console.error("usage: tsun run wordcount.ts <dir | -> [report.txt]")
  exit(2)
}

/** The words of `text` and how often each is there. */
function count(text: string, into: Map<string, number>): number {
  let n = 0
  for (const word of text.toLowerCase().split(/[^\p{L}\p{N}']+/u)) {
    if (word === "") continue
    into.set(word, (into.get(word) ?? 0) + 1)
    n++
  }
  return n
}

const words = new Map<string, number>()
const lines: string[] = []
if (source === "-") {
  lines.push(`stdin: ${count(readFileSync(0, "utf8"), words)} words`)
} else if (statSync(source).isDirectory()) {
  for (const name of readdirSync(source).sort()) {
    if (!/\.(txt|md|ts)$/.test(name)) continue
    lines.push(`${name}: ${count(readFileSync(join(source, name), "utf8"), words)} words`)
  }
} else {
  lines.push(`${source}: ${count(readFileSync(source, "utf8"), words)} words`)
}

const top = [...words].sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1)).slice(0, 10)
lines.push("", "most frequent:", ...top.map(([w, n]) => `  ${String(n).padStart(5)}  ${w}`))
const report = lines.join("\n") + "\n"

if (out !== undefined) {
  writeFileSync(out, report)
  console.log(`wrote ${out}`)
} else {
  console.log(report)
}
