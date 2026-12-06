// Imports between a program's own files, every form tsun resolves.
import { add, PI } from "./lib/math"            // no extension: math.ts
import greet from "./lib/greet.js"              // `.js` naming a `.ts` file (TypeScript's ES style)
import { twice, math } from "./lib"             // a directory: lib/index.ts; `export * as math`
import data from "./data.json"                  // JSON, as its default export
import * as shapes from "./lib/shapes.ts"       // a namespace import, with the extension
import { area, type Shape } from "./lib/shapes"
import { legacy } from "./plain.mjs"            // plain JavaScript
import type { Unused } from "./lib/types"       // types only: never loaded

const sq: Shape = { kind: "square", size: 3 }
console.log(add(2, 3), PI.toFixed(2))
console.log(greet("tsun"))
console.log(twice(21), math.add(1, 1))
console.log(data.name, data.items.length)
console.log(Object.keys(shapes).sort().join(","), shapes.area(sq), area({ kind: "circle", size: 1 }).toFixed(3))
console.log(Object.prototype.toString.call(shapes), Object.isFrozen(shapes))
console.log(legacy())
const u: Unused | undefined = undefined
console.log(u === undefined)
