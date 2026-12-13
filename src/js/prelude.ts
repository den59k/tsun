// The names typed code uses, global to every module of a program: tsun hands this module to chisel
// as its inject entry, so each export below is an ambient global that a module uses without an
// import (and the bundle keeps only what the program uses). The engine and chisel know the names
// through the vocabulary tsun gives chisel (src/bundle.rs).
//
// For TypeScript `f64` and `i32` are `number` and `Struct` an empty interface: the same
// source type-checks with tsc (tsun.d.ts, which `tsun init` writes) and runs on any engine. The
// tsundere engine reads them: a variable, a parameter or a result declared `f64` / `i32` holds a
// double / an int32 and nothing else, proved when the program is compiled.

/** A double. For TypeScript a `number`; typed code holds it as a double, unchecked. */
export type f64 = number
/** An int32. For TypeScript a `number`; typed code holds it as an int32, unchecked. */
export type i32 = number

// The gates: where a value of any other kind enters typed code. `f64(x)` is `+x`, `i32(x)` is
// `x | 0`, on every engine; the tsundere engine compiles a call of one to the conversion. Keep them
// function declarations of this one statement: the engine knows a gate by its form.

/** `x` as an `f64`: `+x`. */
export function f64(x: number): number { return +x }

/** `x` as an `i32`: `x | 0` (ToInt32: wraps, truncates, NaN is 0). */
export function i32(x: number): number { return x | 0 }

/** The marker of a value type: `class V implements Struct { x: f64 = 0; y: f64 = 0 }`. A field
 *  declared with it is a value its owner holds: a read is a copy. */
export interface Struct {}

/** A field of a value type that holds a reference (`target: Shared<Vec3>`): to
 *  TypeScript it is `T`. Without it such a field is a value its object owns. */
export type Shared<T> = T

const emit: unique symbol = Symbol("comptime.emit")

/** `comptime(f)` is `f` at run time; chisel evaluates at build the calls it marks. */
export const comptime = Object.assign(<F>(f: F): F => f, { emit } as { readonly emit: typeof emit })
