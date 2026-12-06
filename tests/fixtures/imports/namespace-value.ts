// A namespace as a value: passed on and stored, it is the module's namespace object, whose
// bindings are live.
import * as live from "./live"
import * as shapes from "./lib/shapes"
import { math } from "./lib"                     // `export * as math`

function names(ns: object): string {
  return Object.keys(ns).join(",")
}
function read(ns: typeof live): number {
  return ns.count
}

const held = live
held.bump()
live.bump()
console.log(names(live), read(held), live.count, held === live)
console.log(names(shapes), typeof (shapes as { area?: unknown }).area)
console.log(names(math))
