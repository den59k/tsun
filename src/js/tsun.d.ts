// Declarations for programs run by tsun: the globals the runner gives a program, the names of typed
// code, the "tsun" module, and the part of Node's node:fs, node:fs/promises and node:path that tsun
// has. Written by `tsun init`; tsun itself does not read this file (it supplies all of it at run
// time). The tsconfig.json beside it leaves out the DOM's and Node's declarations
// (`"lib": ["ES2023"]`, `"types": []`), which would clash with these.
//
// This file is a script (no import or export at its top level): what it declares is global, and
// `declare module "tsun"` declares the module rather than adding to one.

// ---- Typed code (tsundere's declared types). To TypeScript these are numbers and an ordinary
// ---- interface; tsun's engine holds a value declared so as a double or an int32.

/** A double. For TypeScript a `number`; typed code holds it as a double, unchecked. */
type f64 = number
/** An int32. For TypeScript a `number`; typed code holds it as an int32, unchecked. */
type i32 = number
/** `x` as an `f64` (`+x`): the gate through which any other value enters typed code. */
declare function f64(x: unknown): f64
/** `x` as an `i32` (`x | 0`: wraps, truncates, NaN is 0). `i32 + i32` is an `f64` until wrapped so. */
declare function i32(x: unknown): i32
/** The marker of a value type: `class Vec implements Struct { x: f64 = 0; y: f64 = 0 }`. Its fields
 *  are `f64` / `i32` (or other value types) and it extends nothing; a field declared with it is a
 *  value its owner holds (a read is a copy). */
interface Struct {}
/** A field of a value type that holds a reference: `target: Shared<Vec>`. Without it,
 *  such a field is a value its object owns (a read is a copy). */
type Shared<T> = T
/** `comptime(f)` is `f`; a call of it with constant arguments is evaluated when the program is
 *  built, and `comptime(f)()` evaluates `f` then. */
declare const comptime: {
  <F>(f: F): F
  /** The key of a class's method that returns an instance as plain data, for a value built ahead. */
  readonly emit: unique symbol
}

// ---- The runner's globals.

/** `log`, `info`, `debug` print a line on stdout, `warn` and `error` on stderr; objects are shown
 *  as node's inspector shows them. */
declare const console: {
  log(...data: unknown[]): void
  info(...data: unknown[]): void
  debug(...data: unknown[]): void
  warn(...data: unknown[]): void
  error(...data: unknown[]): void
}
/** Calls `callback(...args)` once, `ms` milliseconds from now (1 at least, node's rule). */
declare function setTimeout(callback: (...args: any[]) => void, ms?: number, ...args: any[]): number
/** Calls `callback(...args)` every `ms` milliseconds (1 at least) until it is cleared. */
declare function setInterval(callback: (...args: any[]) => void, ms?: number, ...args: any[]): number
declare function clearTimeout(id: number | undefined): void
declare function clearInterval(id: number | undefined): void
/** Calls `callback(...args)` once the event loop has handed back the operations it waits for, before
 *  the next timers. */
declare function setImmediate(callback: (...args: any[]) => void, ...args: any[]): number
declare function clearImmediate(id: number | undefined): void
/** Calls `callback` after the code running now, before any timer: a promise job of its own. */
declare function queueMicrotask(callback: () => void): void
declare const performance: {
  /** Milliseconds since the program started, from a monotonic clock. */
  now(): number
}

/** What a program has of its process, in Bun's shape (not node's `process`). Files are node:fs's. */
declare module "tsun" {
  /** tsun's path, the program's file (both absolute), then the program's arguments:
   *  `tsun app.ts a b` gives `[".../tsun", ".../app.ts", "a", "b"]`. */
  export const argv: string[]
  /** The environment variables as the program started with them. */
  export const env: { [name: string]: string | undefined }
  /** The working directory. */
  export function cwd(): string
  /** Ends the program now with this exit code (0 by default): timers, operations and promise jobs
   *  left do not run. */
  export function exit(code?: number): never
}

// ---- Node's modules, the part tsun has. A name of node's that is not here is an error when the
// ---- program is built.

/** What a file is: its kind, its size, its mode and its times (the fields tsun has of node's). */
interface TsunStats {
  mode: number
  size: number
  mtimeMs: number
  atimeMs: number
  ctimeMs: number
  birthtimeMs: number
  readonly mtime: Date
  readonly atime: Date
  readonly ctime: Date
  readonly birthtime: Date
  isFile(): boolean
  isDirectory(): boolean
  isSymbolicLink(): boolean
  isBlockDevice(): boolean
  isCharacterDevice(): boolean
  isFIFO(): boolean
  isSocket(): boolean
}

/** A path: a string, or its UTF-8 bytes. */
type TsunPath = string | Uint8Array
type TsunEncoding = "utf8" | "utf-8" | "utf16le" | "ucs2" | "latin1" | "binary" | "ascii" | "base64" | "base64url" | "hex"
type TsunData = string | ArrayBufferView | ArrayBuffer
type TsunWriteOptions = TsunEncoding | { encoding?: TsunEncoding | null; flag?: "w" | "wx" | "a" | "ax"; mode?: number } | null
type TsunRmOptions = { force?: boolean; recursive?: boolean; maxRetries?: number; retryDelay?: number }
type TsunMkdirOptions = number | string | { recursive?: boolean; mode?: number | string } | null
type TsunReaddirOptions = "utf8" | { encoding?: "utf8" | null; recursive?: boolean; withFileTypes?: false } | null

declare const TsunConstants: {
  readonly F_OK: 0
  readonly R_OK: 4
  readonly W_OK: 2
  readonly X_OK: 1
  readonly COPYFILE_EXCL: 1
  readonly COPYFILE_FICLONE: 2
  readonly COPYFILE_FICLONE_FORCE: 4
}

/** node:fs/promises (also "fs/promises"): each runs on the event loop's threads and settles when done. */
declare module "node:fs/promises" {
  export function readFile(path: TsunPath, options?: { encoding?: null; flag?: string } | null): Promise<Uint8Array>
  export function readFile(path: TsunPath, options: TsunEncoding | { encoding: TsunEncoding; flag?: string }): Promise<string>
  export function writeFile(path: TsunPath, data: TsunData, options?: TsunWriteOptions): Promise<void>
  export function appendFile(path: TsunPath, data: TsunData, options?: TsunWriteOptions): Promise<void>
  export function stat(path: TsunPath): Promise<TsunStats>
  export function readdir(path: TsunPath, options?: TsunReaddirOptions): Promise<string[]>
  export function mkdir(path: TsunPath, options?: TsunMkdirOptions): Promise<string | undefined>
  export function rm(path: TsunPath, options?: TsunRmOptions): Promise<void>
  export function unlink(path: TsunPath): Promise<void>
  export function rename(oldPath: TsunPath, newPath: TsunPath): Promise<void>
  export function copyFile(src: TsunPath, dest: TsunPath, mode?: number): Promise<void>
  export const constants: typeof TsunConstants
  const promises: {
    readFile: typeof readFile
    writeFile: typeof writeFile
    appendFile: typeof appendFile
    stat: typeof stat
    readdir: typeof readdir
    mkdir: typeof mkdir
    rm: typeof rm
    unlink: typeof unlink
    rename: typeof rename
    copyFile: typeof copyFile
    constants: typeof TsunConstants
  }
  export default promises
}
declare module "fs/promises" {
  export * from "node:fs/promises"
  export { default } from "node:fs/promises"
}

/** node:fs (also "fs"): the synchronous functions; the promise ones are `promises`
 *  (node:fs/promises). Node's callback forms are not tsun's. */
declare module "node:fs" {
  import * as promisesModule from "node:fs/promises"
  /** The file's contents: text with an encoding, else its bytes. `0` reads standard input. */
  export function readFileSync(path: TsunPath | number, options?: { encoding?: null; flag?: string } | null): Uint8Array
  export function readFileSync(path: TsunPath | number, options: TsunEncoding | { encoding: TsunEncoding; flag?: string }): string
  /** Writes the data, replacing the file; `1` and `2` are standard output and error. */
  export function writeFileSync(path: TsunPath | number, data: TsunData, options?: TsunWriteOptions): void
  export function appendFileSync(path: TsunPath | number, data: TsunData, options?: TsunWriteOptions): void
  export function existsSync(path: TsunPath): boolean
  export function statSync(path: TsunPath): TsunStats
  export function statSync(path: TsunPath, options: { throwIfNoEntry: false }): TsunStats | undefined
  export function readdirSync(path: TsunPath, options?: TsunReaddirOptions): string[]
  export function mkdirSync(path: TsunPath, options?: TsunMkdirOptions): string | undefined
  export function rmSync(path: TsunPath, options?: TsunRmOptions): void
  export function unlinkSync(path: TsunPath): void
  export function renameSync(oldPath: TsunPath, newPath: TsunPath): void
  export function copyFileSync(src: TsunPath, dest: TsunPath, mode?: number): void
  export const constants: typeof TsunConstants
  export const promises: typeof promisesModule
  export type Stats = TsunStats
  const fs: {
    readFileSync: typeof readFileSync
    writeFileSync: typeof writeFileSync
    appendFileSync: typeof appendFileSync
    existsSync: typeof existsSync
    statSync: typeof statSync
    readdirSync: typeof readdirSync
    mkdirSync: typeof mkdirSync
    rmSync: typeof rmSync
    unlinkSync: typeof unlinkSync
    renameSync: typeof renameSync
    copyFileSync: typeof copyFileSync
    constants: typeof TsunConstants
    promises: typeof promisesModule
  }
  export default fs
}
declare module "fs" {
  export * from "node:fs"
  export { default } from "node:fs"
}

/** node:path (also "path"): the system's rules (Windows' on Windows), with `posix` and `win32`. */
declare module "node:path" {
  interface ParsedPath {
    root: string
    dir: string
    base: string
    ext: string
    name: string
  }
  interface FormatInputPathObject {
    root?: string
    dir?: string
    base?: string
    ext?: string
    name?: string
  }
  interface PlatformPath {
    readonly sep: "\\" | "/"
    readonly delimiter: ";" | ":"
    join(...paths: string[]): string
    resolve(...paths: string[]): string
    normalize(path: string): string
    isAbsolute(path: string): boolean
    relative(from: string, to: string): string
    dirname(path: string): string
    basename(path: string, suffix?: string): string
    extname(path: string): string
    parse(path: string): ParsedPath
    format(pathObject: FormatInputPathObject): string
    toNamespacedPath(path: string): string
    readonly posix: PlatformPath
    readonly win32: PlatformPath
  }
  export const sep: "\\" | "/"
  export const delimiter: ";" | ":"
  export function join(...paths: string[]): string
  export function resolve(...paths: string[]): string
  export function normalize(path: string): string
  export function isAbsolute(path: string): boolean
  export function relative(from: string, to: string): string
  export function dirname(path: string): string
  export function basename(path: string, suffix?: string): string
  export function extname(path: string): string
  export function parse(path: string): ParsedPath
  export function format(pathObject: FormatInputPathObject): string
  export function toNamespacedPath(path: string): string
  export const posix: PlatformPath
  export const win32: PlatformPath
  const path: PlatformPath
  export default path
}
declare module "path" {
  export * from "node:path"
  export { default } from "node:path"
}
