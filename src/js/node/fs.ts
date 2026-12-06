// node:fs (also "fs"): node's synchronous file functions, the ones tsun has, on the host's
// operations (host:fs, src/host/fs.rs). The promise forms are node:fs/promises (also here as
// `promises`); node's callback forms are not tsun's. A name node:fs has and this module has not
// is an error when the program is built (`node:fs has no "createReadStream" in tsun`).

import {
  copyFile as hostCopyFile,
  exists as hostExists,
  makeDir as hostMakeDir,
  readBytes as hostReadBytes,
  readDir as hostReadDir,
  readStdin as hostReadStdin,
  readText as hostReadText,
  remove as hostRemove,
  rename as hostRename,
  stat as hostStat,
  unlink as hostUnlink,
  writeBytes as hostWriteBytes,
  writeStdio as hostWriteStdio,
  writeText as hostWriteText,
} from "host:fs"
import { join, relative } from "node:path"
import { decode, fromUtf8, utf8 } from "./internal"
import {
  Stats,
  badFd,
  constants,
  copyExclusive,
  mkdirOptions,
  mkdirResult,
  noCallback,
  pathOrFd,
  readOptions,
  readdirOptions,
  rmIsDirectory,
  rmOptions,
  statOptions,
  systemError,
  validatedPath,
  writeData,
  type Data,
} from "./fs-shared"
import * as promises from "./fs/promises"

export { Stats, constants, promises }

/** The file's contents: text with an encoding (`"utf8"`), else its bytes. `0` reads standard input. */
export function readFileSync(path: string | number | Uint8Array, options?: string | { encoding?: string | null; flag?: string } | null): any {
  const p = pathOrFd(path)
  const encoding = readOptions(options)
  try {
    if (typeof p === "number") {
      if (p !== 0) throw badFd("read")
      const bytes = hostReadStdin()
      return encoding === undefined || encoding === "buffer" ? bytes : encoding === "utf8" ? fromUtf8(bytes) : decode(bytes, encoding)
    }
    if (encoding === "utf8") return hostReadText(p)
    const bytes = hostReadBytes(p)
    return encoding === undefined || encoding === "buffer" ? bytes : decode(bytes, encoding)
  } catch (e) {
    throw systemError(e, typeof p === "string" ? p : undefined)
  }
}

function write(p: string | number, data: Data): void {
  try {
    if (typeof p === "number") {
      if (p !== 1 && p !== 2) throw badFd("write")
      hostWriteStdio(p, data.bytes ?? utf8(data.text as string))
    } else if (data.text !== undefined) hostWriteText(p, data.text, data.flags)
    else hostWriteBytes(p, data.bytes, data.flags)
  } catch (e) {
    throw systemError(e, typeof p === "string" ? p : undefined)
  }
}

/** Writes the data (a string in an encoding, UTF-8 by default, or bytes), replacing the file.
 *  `1` and `2` write to standard output and error. */
export function writeFileSync(path: string | number | Uint8Array, data: string | ArrayBufferView | ArrayBuffer, options?: string | { encoding?: string | null; flag?: string; mode?: number } | null): void {
  const p = pathOrFd(path)
  write(p, writeData(data, options, "w"))
}

/** Writes the data at the end of the file, which is made when there is none. */
export function appendFileSync(path: string | number | Uint8Array, data: string | ArrayBufferView | ArrayBuffer, options?: string | { encoding?: string | null; flag?: string; mode?: number } | null): void {
  const p = pathOrFd(path)
  write(p, writeData(data, options, "a"))
}

/** Whether there is a file or a directory at `path` (false for anything that is no path). */
export function existsSync(path: string | Uint8Array): boolean {
  let p: string
  try {
    p = validatedPath(path)
  } catch {
    return false
  }
  return hostExists(p)
}

/** What the file is (`isFile()`, `isDirectory()`, `size`, `mtimeMs`, ...); with
 *  `{ throwIfNoEntry: false }`, undefined when there is none. */
export function statSync(path: string | Uint8Array, options?: { throwIfNoEntry?: boolean; bigint?: false }): Stats | undefined {
  const p = validatedPath(path)
  const throwIfNoEntry = statOptions(options)
  try {
    return new Stats(hostStat(p, true))
  } catch (e) {
    const err = systemError(e, p)
    if (!throwIfNoEntry && (err as { code?: string }).code === "ENOENT") return undefined
    throw err
  }
}

/** The names in a directory, in node's order (the host's `readDir`); with `{ recursive: true }`, the paths of
 *  everything under it, relative to it, each directory's after the names before it (node's
 *  order). */
export function readdirSync(path: string | Uint8Array, options?: string | { encoding?: string | null; recursive?: boolean; withFileTypes?: false } | null): string[] {
  const p = validatedPath(path)
  const recursive = readdirOptions(options)
  const names = (dir: string): string[] => {
    try {
      return hostReadDir(dir)
    } catch (e) {
      throw systemError(e, dir)
    }
  }
  if (!recursive) return names(p)
  const out: string[] = []
  const queue = [p]
  for (let i = 0; i < queue.length; i++) {
    for (const name of names(queue[i])) {
      const full = join(queue[i], name)
      out.push(relative(p, full))
      if (hostExists(full) && isDirectory(full)) queue.push(full)
    }
  }
  return out
}

function isDirectory(path: string): boolean {
  try {
    return (hostStat(path, true)[2] & 0o170000) === 0o040000
  } catch {
    return false
  }
}

/** Makes the directory; with `{ recursive: true }` also those above it, and gives the first one
 *  made (undefined when none was). */
export function mkdirSync(path: string | Uint8Array, options?: number | string | { recursive?: boolean; mode?: number | string } | null): string | undefined {
  const p = validatedPath(path)
  const recursive = mkdirOptions(options)
  try {
    const first = hostMakeDir(p, recursive)
    return recursive ? mkdirResult(first) : undefined
  } catch (e) {
    throw systemError(e, p)
  }
}

/** Removes a file or, with `{ recursive: true }`, a directory and what is in it; with
 *  `{ force: true }`, nothing at `path` is no error. */
export function rmSync(path: string | Uint8Array, options?: { force?: boolean; recursive?: boolean; maxRetries?: number; retryDelay?: number }): void {
  const p = validatedPath(path)
  const { force, recursive } = rmOptions(options)
  // As node: what is there is read first.
  let st: Float64Array
  try {
    st = hostStat(p, false)
  } catch (e) {
    const err = systemError(e, p)
    if (force && (err as { code?: string }).code === "ENOENT") return
    throw err
  }
  if ((st[2] & 0o170000) === 0o040000 && !recursive) throw rmIsDirectory(p)
  try {
    hostRemove(p, recursive)
  } catch (e) {
    const err = systemError(e, p)
    if (force && (err as { code?: string }).code === "ENOENT") return
    throw err
  }
}

/** Removes a file. */
export function unlinkSync(path: string | Uint8Array): void {
  const p = validatedPath(path)
  try {
    hostUnlink(p)
  } catch (e) {
    throw systemError(e, p)
  }
}

/** Moves a file or a directory, replacing a file at `newPath`. */
export function renameSync(oldPath: string | Uint8Array, newPath: string | Uint8Array): void {
  const from = validatedPath(oldPath, "oldPath")
  const to = validatedPath(newPath, "newPath")
  try {
    hostRename(from, to)
  } catch (e) {
    throw systemError(e, from, to)
  }
}

/** Copies a file, replacing `dest` unless `mode` has `constants.COPYFILE_EXCL`. */
export function copyFileSync(src: string | Uint8Array, dest: string | Uint8Array, mode?: number): void {
  const from = validatedPath(src, "src")
  const to = validatedPath(dest, "dest")
  const exclusive = copyExclusive(mode)
  try {
    hostCopyFile(from, to, exclusive)
  } catch (e) {
    throw systemError(e, from, to)
  }
}

/** The module as node's `require("fs")` is: the functions above, `promises`, `constants`; the
 *  callback forms throw, saying so. */
export default {
  readFileSync,
  writeFileSync,
  appendFileSync,
  existsSync,
  statSync,
  readdirSync,
  mkdirSync,
  rmSync,
  unlinkSync,
  renameSync,
  copyFileSync,
  Stats,
  constants,
  promises,
  readFile: noCallback("readFile", "readFileSync"),
  writeFile: noCallback("writeFile", "writeFileSync"),
  appendFile: noCallback("appendFile", "appendFileSync"),
  stat: noCallback("stat", "statSync"),
  readdir: noCallback("readdir", "readdirSync"),
  mkdir: noCallback("mkdir", "mkdirSync"),
  rm: noCallback("rm", "rmSync"),
  unlink: noCallback("unlink", "unlinkSync"),
  rename: noCallback("rename", "renameSync"),
  copyFile: noCallback("copyFile", "copyFileSync"),
}
