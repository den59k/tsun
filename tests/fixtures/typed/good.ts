// Typed code: numbers declared f64 and i32, a value type, a dense array, the gates.
class Vec implements Struct {
  x: f64 = 0
  y: f64 = 0
  constructor(x = 0, y = 0) {
    this.x = x
    this.y = y
  }
  add(o: Vec): Vec {
    return new Vec(this.x + o.x, this.y + o.y)
  }
  dot(o: Vec): f64 {
    return this.x * o.x + this.y * o.y
  }
}

function sum(a: f64[], n: i32): f64 {
  let s: f64 = 0
  for (let i: i32 = 0; i < n; i++) s += f64(a[i])
  return s
}

function count(limit: i32): i32 {
  let c: i32 = 0
  for (let i: i32 = 0; i < limit; i++) {
    if (i % 3 === 0) c = i32(c + 1)
  }
  return c
}

const xs: f64[] = [0.5, 1.5, 2.5]
const v = new Vec(1, 2).add(new Vec(3, 4))
const fromText: f64 = f64("2.25")
console.log(sum(xs, 3), count(10), v.x, v.y, v.dot(v), fromText, i32(7.9), i32("12"))
