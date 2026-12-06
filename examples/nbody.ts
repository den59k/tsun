// The N-body simulation of the Computer Language Benchmarks Game (the Sun and the four giant
// planets), in typed code. `Body` is a struct class: it implements `Struct` and every field is an
// `f64`, so each instance keeps one layout for life and the engine reads and writes its fields as
// unboxed doubles. Types are declared where values enter (fields, parameters, results, the arrays
// as `Body[]`); the locals in the functions take the types of what is assigned to them.
//
//   tsun run examples/nbody.ts            1,000,000 steps
//   tsun run examples/nbody.ts 5000000

import { argv } from "tsun"

const PI: f64 = 3.141592653589793
const SOLAR_MASS: f64 = 4 * PI * PI
const DAYS_PER_YEAR: f64 = 365.24

class Body implements Struct {
  // Each field starts as a number (`= 0`): to tsun a struct's field is a number from the start
  // anyway, and an engine that tracks how a field is stored (V8) keeps it unboxed only if it never
  // held `undefined`, which a field declared without a value does at first.
  x: f64 = 0
  y: f64 = 0
  z: f64 = 0
  vx: f64 = 0
  vy: f64 = 0
  vz: f64 = 0
  mass: f64 = 0

  // A constructor's parameters cannot be typed (it is called as a value): its stores convert.
  constructor(x: number, y: number, z: number, vx: number, vy: number, vz: number, mass: number) {
    this.x = x
    this.y = y
    this.z = z
    this.vx = vx
    this.vy = vy
    this.vz = vz
    this.mass = mass
  }
}

function system(): Body[] {
  return [
    new Body(0, 0, 0, 0, 0, 0, SOLAR_MASS),
    // Jupiter
    new Body(4.84143144246472090e+00, -1.16032004402742839e+00, -1.03622044471123109e-01,
      1.66007664274403694e-03 * DAYS_PER_YEAR, 7.69901118419740425e-03 * DAYS_PER_YEAR, -6.90460016972063023e-05 * DAYS_PER_YEAR,
      9.54791938424326609e-04 * SOLAR_MASS),
    // Saturn
    new Body(8.34336671824457987e+00, 4.12479856412430479e+00, -4.03523417114321381e-01,
      -2.76742510726862411e-03 * DAYS_PER_YEAR, 4.99852801234917238e-03 * DAYS_PER_YEAR, 2.30417297573763929e-05 * DAYS_PER_YEAR,
      2.85885980666130812e-04 * SOLAR_MASS),
    // Uranus
    new Body(1.28943695621391310e+01, -1.51111514016986312e+01, -2.23307578892655734e-01,
      2.96460137564761618e-03 * DAYS_PER_YEAR, 2.37847173959480950e-03 * DAYS_PER_YEAR, -2.96589568540237556e-05 * DAYS_PER_YEAR,
      4.36624404335156298e-05 * SOLAR_MASS),
    // Neptune
    new Body(1.53796971148509165e+01, -2.59193146099879641e+01, 1.79258772950371181e-01,
      2.68067772490389322e-03 * DAYS_PER_YEAR, 1.62824170038242295e-03 * DAYS_PER_YEAR, -9.51592254519715870e-05 * DAYS_PER_YEAR,
      5.15138902046611451e-05 * SOLAR_MASS),
  ]
}

/** The Sun moves so that the system's momentum is zero. */
function offsetMomentum(bodies: Body[]): void {
  let px = 0
  let py = 0
  let pz = 0
  const n = bodies.length
  for (let i = 0; i < n; i++) {
    const b = bodies[i]
    px += b.vx * b.mass
    py += b.vy * b.mass
    pz += b.vz * b.mass
  }
  const sun = bodies[0]
  sun.vx = -px / SOLAR_MASS
  sun.vy = -py / SOLAR_MASS
  sun.vz = -pz / SOLAR_MASS
}

/** One step of `dt`: every pair pulls on each other, then every body moves. */
function advance(bodies: Body[], dt: f64): void {
  const n = bodies.length
  for (let i = 0; i < n; i++) {
    const bi = bodies[i]
    for (let j = i + 1; j < n; j++) {
      const bj = bodies[j]
      const dx = bi.x - bj.x
      const dy = bi.y - bj.y
      const dz = bi.z - bj.z
      const d2 = dx * dx + dy * dy + dz * dz
      const mag = dt / (d2 * Math.sqrt(d2))
      const mi = bi.mass * mag
      const mj = bj.mass * mag
      bi.vx -= dx * mj
      bi.vy -= dy * mj
      bi.vz -= dz * mj
      bj.vx += dx * mi
      bj.vy += dy * mi
      bj.vz += dz * mi
    }
  }
  for (let i = 0; i < n; i++) {
    const b = bodies[i]
    b.x += dt * b.vx
    b.y += dt * b.vy
    b.z += dt * b.vz
  }
}

/** The system's energy: kinetic minus potential. */
function energy(bodies: Body[]): f64 {
  let e = 0
  const n = bodies.length
  for (let i = 0; i < n; i++) {
    const bi = bodies[i]
    e += 0.5 * bi.mass * (bi.vx * bi.vx + bi.vy * bi.vy + bi.vz * bi.vz)
    for (let j = i + 1; j < n; j++) {
      const bj = bodies[j]
      const dx = bi.x - bj.x
      const dy = bi.y - bj.y
      const dz = bi.z - bj.z
      e -= (bi.mass * bj.mass) / Math.sqrt(dx * dx + dy * dy + dz * dz)
    }
  }
  return e
}

const steps: i32 = argv.length > 2 ? i32(argv[2]) : 1000000
const bodies: Body[] = system()
offsetMomentum(bodies)
console.log(energy(bodies).toFixed(9))
const start = performance.now()
for (let s: i32 = 0; s < steps; s++) advance(bodies, 0.01)
const ms = performance.now() - start
console.log(energy(bodies).toFixed(9))
console.log(`${steps} steps, ${ms.toFixed(1)} ms`)
