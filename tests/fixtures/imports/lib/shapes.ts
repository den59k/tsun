export type Shape = { kind: "square" | "circle"; size: number }
export const SIDES = { square: 4, circle: 0 }
export function area(s: Shape): number {
  return s.kind === "square" ? s.size * s.size : Math.PI * s.size * s.size
}
export default "shapes"
