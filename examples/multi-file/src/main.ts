// A program of several modules: tsun follows the imports from this file and bundles them into one
// program (only what is used is kept), then compiles and runs it.
//
//   tsun run examples/multi-file/src/main.ts
//   tsun build examples/multi-file/src/main.ts -o shapes.tsb && tsun run shapes.tsb

import { Circle, Rect, type Shape } from "./geometry/shapes"
import { describe, total } from "./report"
import config from "../config.json"

const shapes: Shape[] = [new Rect(3, 4), new Circle(1), new Rect(config.side, config.side)]
for (const s of shapes) console.log(describe(s))
console.log(`total area: ${total(shapes).toFixed(config.digits)}`)
