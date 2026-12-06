// The Mandelbrot set in typed code: every number in the loops is declared `f64` (a double) or
// `i32` (an int32), so the engine keeps them unboxed and its JIT compiles the loops to machine code.
// To TypeScript and to any other engine the same source is ordinary code (`f64` and `i32` are
// `number`).
//
//   tsun run examples/mandelbrot.ts         a picture, then the set counted on 1000 x 1000 points
//   tsun run examples/mandelbrot.ts 2000    on 2000 x 2000

import { argv } from "tsun"

const MAX_ITER: i32 = 200

/** How many steps the point (x0, y0) takes to leave the circle of radius 2 (at most `maxIter`). */
function steps(x0: f64, y0: f64, maxIter: i32): i32 {
  let x: f64 = 0
  let y: f64 = 0
  let i: i32 = 0
  while (i < maxIter && x * x + y * y <= 4.0) {
    const xt: f64 = x * x - y * y + x0
    y = 2.0 * x * y + y0
    x = xt
    i++
  }
  return i
}

/** The steps of every point of a `size` x `size` grid over the set, summed. */
function total(size: i32, maxIter: i32): f64 {
  let sum: f64 = 0
  for (let py: i32 = 0; py < size; py++) {
    const y0: f64 = (py / size) * 2.0 - 1.0
    for (let px: i32 = 0; px < size; px++) {
      sum += steps((px / size) * 3.5 - 2.5, y0, maxIter)
    }
  }
  return sum
}

/** The set in characters, `width` x `height`. */
function picture(width: i32, height: i32): string {
  const shades = " .:-=+*#%@"
  let out = ""
  for (let row: i32 = 0; row < height; row++) {
    let line = ""
    for (let col: i32 = 0; col < width; col++) {
      const n: i32 = steps((col / width) * 3.5 - 2.5, (row / height) * 2.0 - 1.0, MAX_ITER)
      line += n === MAX_ITER ? "@" : shades[i32(Math.min(8, Math.log2(n) * 1.5))]
    }
    out += line + "\n"
  }
  return out
}

const size: i32 = argv.length > 2 ? i32(argv[2]) : 1000

console.log(picture(72, 24))
const start = performance.now()
const sum: f64 = total(size, MAX_ITER)
const ms = performance.now() - start
console.log(`${size} x ${size} points, ${sum} steps, ${ms.toFixed(1)} ms`)
