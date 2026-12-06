// After a file operation's callback: its jobs, then the immediates, then the timers.
import { readFile } from "node:fs/promises"
import { writeFileSync, rmSync } from "node:fs"
writeFileSync("io-order.txt", "x")
await readFile("io-order.txt", "utf8")
setTimeout(() => console.log("timeout"), 0)
setImmediate(() => console.log("immediate"))
Promise.resolve().then(() => console.log("job"))
console.log("after await")
rmSync("io-order.txt")
