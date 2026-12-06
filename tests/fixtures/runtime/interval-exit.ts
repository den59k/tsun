// A long-running interval ended by exit(): nothing runs after it, not even a timer due later.
import { exit } from "tsun"
let n = 0
setInterval(() => {
  n++
  if (n === 5) {
    console.log("exiting after", n)
    exit(4)
  }
}, 1)
setTimeout(() => console.log("never"), 60_000)
