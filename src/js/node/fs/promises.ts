// node:fs/promises (also "fs/promises", and node:fs's `promises`): node's promise file functions,
// the ones tsun has. Each runs its operation on the event loop's pool of threads (host:fs's
// `...Async` functions, src/host/fs.rs) and settles when the loop hands the result back; the
// program goes on meanwhile.

import {
  copyFileAsync,
  makeDirAsync,
  readBytesAsync,
  readDirAsync,
  readTextAsync,
  removeAsync,
  renameAsync,
  statAsync,
  unlinkAsync,
  writeBytesAsync,
  writeTextAsync,
} from "host:fs"
import { join, relative } from "node:path"
import { decode } from "../internal"
import {
  Stats,
  constants,
  copyExclusive,
  mkdirOptions,
  mkdirResult,
  readOptions,
  readdirOptions,
  rmIsDirectory,
  rmOptions,
  statOptions,
  systemError,
  validatedPath,
  writeData,
} from "../fs-shared"

export { constants }

/** The host's operation as a promise: `start(done)` begins it, the loop calls `done(error, value)`. */
function run<T>(start: (done: (error: string | null, value: T | null) => void) => void, path?: string, dest?: string): Promise<T> {
  return new Promise((resolve, reject) => {
    start((error, value) => {
      if (error === null) resolve(value as T)
      else reject(systemError(new Error(error), path, dest))
    })
  })
}

/** The file's contents: text with an encoding (`"utf8"`), else its bytes. */
export async function readFile(path: string | Uint8Array, options?: string | { encoding?: string | null; flag?: string } | null): Promise<any> {
  const p = validatedPath(path)
  const encoding = readOptions(options)
  if (encoding === "utf8") return run<string>((done) => readTextAsync(p, done), p)
  const bytes = await run<Uint8Array>((done) => readBytesAsync(p, done), p)
  return encoding === undefined || encoding === "buffer" ? bytes : decode(bytes, encoding)
}

function write(p: string, data: string | ArrayBufferView | ArrayBuffer, options: unknown, flag: string): Promise<void> {
  const d = writeData(data, options, flag)
  // The bytes are copied as the operation starts: the program may change its array meanwhile.
  if (d.text !== undefined) return run<void>((done) => writeTextAsync(p, d.text, d.flags, done), p)
  return run<void>((done) => writeBytesAsync(p, d.bytes, d.flags, done), p)
}

/** Writes the data (a string in an encoding, UTF-8 by default, or bytes), replacing the file. */
export async function writeFile(path: string | Uint8Array, data: string | ArrayBufferView | ArrayBuffer, options?: string | { encoding?: string | null; flag?: string; mode?: number } | null): Promise<void> {
  return write(validatedPath(path), data, options, "w")
}

/** Writes the data at the end of the file, which is made when there is none. */
export async function appendFile(path: string | Uint8Array, data: string | ArrayBufferView | ArrayBuffer, options?: string | { encoding?: string | null; flag?: string; mode?: number } | null): Promise<void> {
  return write(validatedPath(path), data, options, "a")
}

/** What the file is (`isFile()`, `isDirectory()`, `size`, `mtimeMs`, ...). */
export async function stat(path: string | Uint8Array, options?: { bigint?: false }): Promise<Stats> {
  const p = validatedPath(path)
  statOptions(options)
  return new Stats(await run<Float64Array>((done) => statAsync(p, true, done), p))
}

/** The names in a directory, in node's order (the host's `readDir`); with `{ recursive: true }`, the paths of
 *  everything under it, relative to it (node's order). */
export async function readdir(path: string | Uint8Array, options?: string | { encoding?: string | null; recursive?: boolean; withFileTypes?: false } | null): Promise<string[]> {
  const p = validatedPath(path)
  const recursive = readdirOptions(options)
  const names = (dir: string) => run<string[]>((done) => readDirAsync(dir, done), dir)
  if (!recursive) return names(p)
  const out: string[] = []
  const queue = [p]
  for (let i = 0; i < queue.length; i++) {
    for (const name of await names(queue[i])) {
      const full = join(queue[i], name)
      out.push(relative(p, full))
      const kind = await run<Float64Array>((done) => statAsync(full, true, done)).then(
        (s) => s[2] & 0o170000,
        () => 0,
      )
      if (kind === 0o040000) queue.push(full)
    }
  }
  return out
}

/** Makes the directory; with `{ recursive: true }` also those above it, and gives the first one
 *  made (undefined when none was). */
export async function mkdir(path: string | Uint8Array, options?: number | string | { recursive?: boolean; mode?: number | string } | null): Promise<string | undefined> {
  const p = validatedPath(path)
  const recursive = mkdirOptions(options)
  const first = await run<string | null>((done) => makeDirAsync(p, recursive, done), p)
  return recursive ? mkdirResult(first) : undefined
}

/** Removes a file or, with `{ recursive: true }`, a directory and what is in it; with
 *  `{ force: true }`, nothing at `path` is no error. */
export async function rm(path: string | Uint8Array, options?: { force?: boolean; recursive?: boolean; maxRetries?: number; retryDelay?: number }): Promise<void> {
  const p = validatedPath(path)
  const { force, recursive } = rmOptions(options)
  const missing = (e: unknown) => force && (e as { code?: string }).code === "ENOENT"
  let st: Float64Array
  try {
    st = await run<Float64Array>((done) => statAsync(p, false, done), p)
  } catch (e) {
    // As node: what is there is read first (its error names an lstat).
    if (missing(e)) return
    throw e
  }
  if ((st[2] & 0o170000) === 0o040000 && !recursive) throw rmIsDirectory(p)
  try {
    await run<void>((done) => removeAsync(p, recursive, done), p)
  } catch (e) {
    if (!missing(e)) throw e
  }
}

/** Removes a file. */
export async function unlink(path: string | Uint8Array): Promise<void> {
  const p = validatedPath(path)
  return run<void>((done) => unlinkAsync(p, done), p)
}

/** Moves a file or a directory, replacing a file at `newPath`. */
export async function rename(oldPath: string | Uint8Array, newPath: string | Uint8Array): Promise<void> {
  const from = validatedPath(oldPath, "oldPath")
  const to = validatedPath(newPath, "newPath")
  return run<void>((done) => renameAsync(from, to, done), from, to)
}

/** Copies a file, replacing `dest` unless `mode` has `constants.COPYFILE_EXCL`. */
export async function copyFile(src: string | Uint8Array, dest: string | Uint8Array, mode?: number): Promise<void> {
  const from = validatedPath(src, "src")
  const to = validatedPath(dest, "dest")
  const exclusive = copyExclusive(mode)
  return run<void>((done) => copyFileAsync(from, to, exclusive, done), from, to)
}

/** The module as node's `require("fs/promises")` is. */
export default { readFile, writeFile, appendFile, stat, readdir, mkdir, rm, unlink, rename, copyFile, constants }
