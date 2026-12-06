// Done as soon as its work is: the pool's threads, idle by then, are not waited for.
import { readFile, writeFile, rm } from "node:fs/promises"
await writeFile("promptly.txt", "x")
console.log(await readFile("promptly.txt", "utf8"))
await rm("promptly.txt")
await new Promise((resolve) => setTimeout(resolve, 5))
console.log("done")
