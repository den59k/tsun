// `await` at the top level of the entry: its code waits; the modules it imports have run before.
import { add } from "./lib/math"

const later = (v: number) => new Promise<number>((resolve) => setTimeout(() => resolve(v), 5))
console.log("before")
const x = await later(add(1, 2))
console.log("after", x)
for (const v of [1, 2]) console.log("loop", await later(v))
