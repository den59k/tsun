// What node:fs and node:fs/promises share: node's checks of the arguments and its options, its
// errors of failed operations, `Stats`. The operations are the host's (host:fs, src/host/fs.rs),
// which throw `<code> <errno> <syscall>` when the system refuses; `systemError` makes node's
// error of that. Not a module a program imports (it has no specifier).

import { win32 } from "node:path"
import { encode, invalidArgType, invalidArgValue, isWindows, normalizeEncoding, notInTsun, fromUtf8, validateBoolean, type Encoding } from "./internal"

const DESCRIPTIONS: { [code: string]: string } = {
  EPERM: "operation not permitted",
  ENOENT: "no such file or directory",
  EIO: "i/o error",
  EBADF: "bad file descriptor",
  ENOMEM: "not enough memory",
  EACCES: "permission denied",
  EBUSY: "resource busy or locked",
  EEXIST: "file already exists",
  EXDEV: "cross-device link not permitted",
  ENOTDIR: "not a directory",
  EISDIR: "illegal operation on a directory",
  EINVAL: "invalid argument",
  ENFILE: "file table overflow",
  EMFILE: "too many open files",
  ETXTBSY: "text file is busy",
  EFBIG: "file too large",
  ENOSPC: "no space left on device",
  EROFS: "read-only file system",
  EMLINK: "too many links",
  ENAMETOOLONG: "name too long",
  ENOTEMPTY: "directory not empty",
  ELOOP: "too many symbolic links encountered",
  UNKNOWN: "unknown error",
}

/** A path as node's errors show it: on Windows the whole path, elsewhere as it was given. */
function shownPath(path: string): string {
  return isWindows ? win32.resolve(path) : path
}

/** node's error of a failed operation, from the host's (`ENOENT -4058 open`): `ENOENT: no such
 *  file or directory, open 'x'`, with `errno`, `code`, `syscall`, `path` and `dest`. Any other
 *  value is given back as it is. */
export function systemError(e: unknown, path?: string, dest?: string): unknown {
  const m = e instanceof Error ? /^([A-Z]+) (-?\d+) ([a-z]+)$/.exec(e.message) : null
  if (m === null) return e
  const code = m[1]
  const syscall = m[3]
  // A read or a write is of a file open already: node names no path.
  const named = syscall !== "read" && syscall !== "write"
  const p = named && path !== undefined ? shownPath(path) : undefined
  const d = named && dest !== undefined ? shownPath(dest) : undefined
  let message = `${code}: ${DESCRIPTIONS[code] ?? "unknown error"}, ${syscall}`
  if (p !== undefined) message += ` '${p}'`
  if (d !== undefined) message += ` -> '${d}'`
  const err: any = new Error(message)
  err.errno = Number(m[2])
  err.code = code
  err.syscall = syscall
  if (p !== undefined) err.path = p
  if (d !== undefined) err.dest = d
  return err
}

/** node's error of `rm` on a directory without `recursive` (`SystemError [ERR_FS_EISDIR]`). */
export function rmIsDirectory(path: string): Error {
  const err: any = new Error(`Path is a directory: rm returned EISDIR (is a directory) ${path}`)
  Object.defineProperty(err, "name", { value: "SystemError", enumerable: false, writable: true, configurable: true })
  err.code = "ERR_FS_EISDIR"
  err.info = { code: "EISDIR", message: "is a directory", path, syscall: "rm", errno: 21 }
  err.errno = 21
  err.syscall = "rm"
  err.path = path
  Object.defineProperty(err, "toString", {
    value(this: Error) {
      return `SystemError [ERR_FS_EISDIR]: ${this.message}`
    },
    enumerable: false,
    writable: true,
    configurable: true,
  })
  return err
}

/** A path argument: a string, or the UTF-8 bytes of one; with no NUL in it. */
export function validatedPath(path: unknown, name = "path"): string {
  let p: string
  if (typeof path === "string") p = path
  else if (path instanceof Uint8Array) p = fromUtf8(path)
  else throw invalidArgType(name, "of type string or an instance of Buffer or URL", path)
  if (p.includes("\u0000")) throw invalidArgValue(name, p, "must be a string, Uint8Array, or URL without null bytes")
  return p
}

/** A path, or a file descriptor (standard input, output and error only). */
export function pathOrFd(path: unknown, name = "path"): string | number {
  if (typeof path === "number" && Number.isInteger(path) && path >= 0) return path
  return validatedPath(path, name)
}

/** The error of a file descriptor tsun has not (any but 0, 1, 2). */
export function badFd(syscall: string): unknown {
  return systemError(new Error(`EBADF ${isWindows ? -4083 : -9} ${syscall}`))
}

/** An encoding option: node's name of it, or "buffer" for bytes. */
function encodingOf(enc: unknown): Encoding | "buffer" | undefined {
  if (enc === undefined || enc === null) return undefined
  if (enc === "buffer") return "buffer"
  const e = normalizeEncoding(enc)
  if (e === undefined) throw invalidArgValue("encoding", enc, "is invalid encoding")
  return e
}

/** `readFile`'s options: an encoding, or `{ encoding, flag }`. */
export function readOptions(options: unknown): Encoding | "buffer" | undefined {
  if (options === undefined || options === null || typeof options === "function") return undefined
  if (typeof options === "string") return encodingOf(options)
  if (typeof options !== "object") throw invalidArgType("options", "one of type string or object", options)
  return encodingOf((options as { encoding?: unknown }).encoding)
}

/** The host's flags of a write: added at the end (1), refused when the file exists (2). */
function writeFlags(flag: unknown): number {
  switch (flag) {
    case "w":
    case "w+":
      return 0
    case "wx":
    case "xw":
    case "wx+":
    case "xw+":
      return 2
    case "a":
    case "a+":
    case "as":
    case "as+":
      return 1
    case "ax":
    case "xa":
    case "ax+":
    case "xa+":
      return 3
  }
  throw notInTsun(`The flag ${JSON.stringify(flag)} of a write (tsun's are w, wx, a and ax)`)
}

/** What a write writes: the text as UTF-8 (the host's), or bytes. */
export type Data = { text: string; bytes?: undefined; flags: number } | { text?: undefined; bytes: Uint8Array; flags: number }

/** `writeFile`'s and `appendFile`'s data and options (an encoding, or `{ encoding, flag }`). */
export function writeData(data: unknown, options: unknown, defaultFlag: string): Data {
  let encoding: unknown = "utf8"
  let flag: unknown = defaultFlag
  if (typeof options === "string") encoding = options
  else if (options !== undefined && options !== null && typeof options === "object") {
    const o = options as { encoding?: unknown; flag?: unknown }
    if (o.encoding !== undefined && o.encoding !== null) encoding = o.encoding
    if (o.flag !== undefined) flag = o.flag
  }
  const flags = writeFlags(flag)
  if (typeof data === "string") {
    const enc = encodingOf(encoding)
    return enc === undefined || enc === "utf8" || enc === "buffer" ? { text: data, flags } : { bytes: encode(data, enc), flags }
  }
  if (data instanceof Uint8Array) return { bytes: data, flags }
  if (ArrayBuffer.isView(data)) return { bytes: new Uint8Array(data.buffer, data.byteOffset, data.byteLength), flags }
  // tsun takes a buffer itself too, where node asks for a view of it.
  if (data instanceof ArrayBuffer) return { bytes: new Uint8Array(data), flags }
  throw invalidArgType("data", "of type string or an instance of Buffer, TypedArray, or DataView", data)
}

/** `readdir`'s options: `{ recursive }`; `withFileTypes` and other encodings than UTF-8 are not
 *  tsun's. */
export function readdirOptions(options: unknown): boolean {
  if (options === undefined || options === null || typeof options === "function") return false
  if (typeof options === "string") {
    if (encodingOf(options) !== "utf8") throw notInTsun(`readdir with the encoding ${JSON.stringify(options)}`)
    return false
  }
  const o = options as { encoding?: unknown; withFileTypes?: unknown; recursive?: unknown }
  if (o.withFileTypes) throw notInTsun("readdir with withFileTypes")
  const enc = encodingOf(o.encoding)
  if (enc !== undefined && enc !== "utf8") throw notInTsun(`readdir with the encoding ${JSON.stringify(o.encoding)}`)
  if (o.recursive !== undefined) validateBoolean(o.recursive, "options.recursive")
  return o.recursive === true
}

/** `mkdir`'s options: a mode, or `{ recursive, mode }`; whether it is recursive. */
export function mkdirOptions(options: unknown): boolean {
  if (options === undefined || options === null || typeof options === "number" || typeof options === "string") return false
  const recursive = (options as { recursive?: unknown }).recursive
  if (recursive === undefined) return false
  validateBoolean(recursive, "options.recursive")
  return recursive
}

/** What `mkdir` with `recursive` gives: the first directory made, as node names it (on Windows
 *  its whole path with `\\?\`), or undefined when there was none to make. */
export function mkdirResult(first: string | null): string | undefined {
  if (first === null) return undefined
  return isWindows ? win32.toNamespacedPath(first) : first
}

/** `rm`'s options: `{ force, recursive }`. */
export function rmOptions(options: unknown): { force: boolean; recursive: boolean } {
  const o = (options ?? {}) as { force?: unknown; recursive?: unknown }
  if (o.force !== undefined) validateBoolean(o.force, "options.force")
  if (o.recursive !== undefined) validateBoolean(o.recursive, "options.recursive")
  return { force: o.force === true, recursive: o.recursive === true }
}

/** `stat`'s options: `{ throwIfNoEntry }` (`bigint` is not tsun's). */
export function statOptions(options: unknown): boolean {
  const o = (options ?? {}) as { bigint?: unknown; throwIfNoEntry?: unknown }
  if (o.bigint) throw notInTsun("stat with bigint")
  return o.throwIfNoEntry !== false
}

export const constants = {
  F_OK: 0,
  R_OK: 4,
  W_OK: 2,
  X_OK: 1,
  COPYFILE_EXCL: 1,
  COPYFILE_FICLONE: 2,
  COPYFILE_FICLONE_FORCE: 4,
} as const

/** Whether `copyFile`'s mode refuses a copy that exists. */
export function copyExclusive(mode: unknown): boolean {
  if (mode === undefined || mode === null) return false
  if (typeof mode !== "number" || !Number.isInteger(mode)) throw invalidArgType("mode", "of type number", mode)
  if (mode & constants.COPYFILE_FICLONE_FORCE) throw notInTsun("copyFile with COPYFILE_FICLONE_FORCE")
  return (mode & constants.COPYFILE_EXCL) !== 0
}

const S_IFMT = 0o170000

/** What a stat says of a file: node's `Stats`, with the fields tsun reads (`size`, `mode`, the
 *  times) and the tests of its kind. */
export class Stats {
  mode: number
  size: number
  mtimeMs: number
  atimeMs: number
  ctimeMs: number
  birthtimeMs: number
  constructor(s: Float64Array) {
    this.mode = s[2]
    this.size = s[1]
    this.mtimeMs = s[3]
    this.atimeMs = s[4]
    this.ctimeMs = s[5]
    this.birthtimeMs = s[6]
  }
  get mtime(): Date {
    return new Date(Math.round(this.mtimeMs))
  }
  get atime(): Date {
    return new Date(Math.round(this.atimeMs))
  }
  get ctime(): Date {
    return new Date(Math.round(this.ctimeMs))
  }
  get birthtime(): Date {
    return new Date(Math.round(this.birthtimeMs))
  }
  isFile(): boolean {
    return (this.mode & S_IFMT) === 0o100000
  }
  isDirectory(): boolean {
    return (this.mode & S_IFMT) === 0o040000
  }
  isSymbolicLink(): boolean {
    return (this.mode & S_IFMT) === 0o120000
  }
  isBlockDevice(): boolean {
    return (this.mode & S_IFMT) === 0o060000
  }
  isCharacterDevice(): boolean {
    return (this.mode & S_IFMT) === 0o020000
  }
  isFIFO(): boolean {
    return (this.mode & S_IFMT) === 0o010000
  }
  isSocket(): boolean {
    return (this.mode & S_IFMT) === 0o140000
  }
}

/** A message for the callback forms node:fs has and tsun has not. */
export function noCallback(name: string, instead: string): () => never {
  return () => {
    throw notInTsun(`The callback form of fs.${name} (use ${instead}, or ${name} from "node:fs/promises")`)
  }
}
