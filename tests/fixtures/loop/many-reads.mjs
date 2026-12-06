// 1,000 reads in flight at once, and top-level await on them.
import { writeFileSync, mkdirSync, rmSync } from "node:fs"
import { readFile } from "node:fs/promises"
mkdirSync("many", { recursive: true })
for (let i = 0; i < 20; i++) writeFileSync(`many/${i}.txt`, `${i}`.repeat(i + 1))
const reads = []
for (let i = 0; i < 1000; i++) reads.push(readFile(`many/${i % 20}.txt`, "utf8"))
const texts = await Promise.all(reads)
console.log(texts.length, texts.every((t, i) => t === `${i % 20}`.repeat((i % 20) + 1)))
await new Promise((r) => setTimeout(r, 10))
console.log("after a timer")
rmSync("many", { recursive: true })
