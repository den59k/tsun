export interface Shape {
  readonly name: string
  area(): number
}

export class Rect implements Shape {
  readonly name = "rect"
  constructor(readonly w: number, readonly h: number) {}
  area(): number {
    return this.w * this.h
  }
}

export class Circle implements Shape {
  readonly name = "circle"
  constructor(readonly r: number) {}
  area(): number {
    return Math.PI * this.r * this.r
  }
}

// Never imported by the program: the bundle leaves it out.
export class Triangle implements Shape {
  readonly name = "triangle"
  constructor(readonly b: number, readonly h: number) {}
  area(): number {
    return (this.b * this.h) / 2
  }
}
