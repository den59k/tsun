import type { Shape } from "./geometry/shapes"

export function describe(s: Shape): string {
  return `${s.name.padEnd(7)} ${s.area().toFixed(2).padStart(8)}`
}

export function total(shapes: Shape[]): number {
  return shapes.reduce((sum, s) => sum + s.area(), 0)
}
