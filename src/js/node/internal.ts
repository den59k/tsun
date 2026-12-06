// What tsun's node:path, node:fs and node:fs/promises share: node's argument errors, the
// encodings of text, and the system tsun runs on. Not a module a program imports (it has no
// specifier).

import { platform } from "host:process"

/** Whether paths are Windows' (node's `process.platform === "win32"`). */
export const isWindows: boolean = platform() === "win32"

/** An error of node's with a code (`TypeError [ERR_INVALID_ARG_TYPE]: ...` as a string). */
function withCode<E extends Error>(e: E, code: string): E {
  ;(e as any).code = code
  Object.defineProperty(e, "toString", {
    value(this: Error) {
      return `${this.name} [${code}]: ${this.message}`
    },
    enumerable: false,
    writable: true,
    configurable: true,
  })
  return e
}

/** A value as node's messages name what they received (`type number (1)`, `an instance of Object`). */
export function received(value: unknown): string {
  if (value === null) return "null"
  if (value === undefined) return "undefined"
  switch (typeof value) {
    case "bigint":
      return `type bigint (${value}n)`
    case "number":
      if (value === 0) return 1 / value === -Infinity ? "type number (-0)" : "type number (0)"
      return `type number (${value})`
    case "boolean":
      return `type boolean (${value})`
    case "symbol":
      return `type symbol (${String(value)})`
    case "function":
      return `function ${(value as Function).name}`
    case "object": {
      const ctor = (value as object).constructor
      if (ctor && "name" in ctor) return `an instance of ${ctor.name}`
      return "[Object: null prototype]"
    }
    case "string": {
      const s = value.length > 28 ? `${value.slice(0, 25)}...` : value
      return s.indexOf("'") === -1 ? `type string ('${s}')` : `type string (${JSON.stringify(s)})`
    }
  }
  return String(value)
}

/** A value as node's `inspect` shows a primitive in a message. */
export function shown(value: unknown): string {
  if (typeof value === "string") {
    const escaped = value.replace(/[\\\x00-\x1f]/g, (c) => (c === "\\" ? "\\\\" : `\\x${c.charCodeAt(0).toString(16).padStart(2, "0")}`))
    return escaped.indexOf("'") === -1 ? `'${escaped}'` : JSON.stringify(value)
  }
  return typeof value === "object" && value !== null ? received(value) : String(value)
}

/** `The "path" argument must be of type string. Received ...` (`ERR_INVALID_ARG_TYPE`). */
export function invalidArgType(name: string, expected: string, value: unknown): TypeError {
  const what = name.endsWith(" argument") ? name : `"${name}" ${name.includes(".") ? "property" : "argument"}`
  return withCode(new TypeError(`The ${what} must be ${expected}. Received ${received(value)}`), "ERR_INVALID_ARG_TYPE")
}

/** `The argument 'encoding' is invalid encoding. Received 'x'` (`ERR_INVALID_ARG_VALUE`). */
export function invalidArgValue(name: string, value: unknown, reason = "is invalid"): TypeError {
  const what = name.includes(".") ? "property" : "argument"
  return withCode(new TypeError(`The ${what} '${name}' ${reason}. Received ${shown(value)}`), "ERR_INVALID_ARG_VALUE")
}

/** What tsun's node modules do not do, said so. */
export function notInTsun(what: string): TypeError {
  return withCode(new TypeError(`${what} is not supported by tsun`), "ERR_NOT_SUPPORTED_IN_TSUN")
}

export function validateString(value: unknown, name: string): asserts value is string {
  if (typeof value !== "string") throw invalidArgType(name, "of type string", value)
}

export function validateObject(value: unknown, name: string): asserts value is object {
  if (value === null || typeof value !== "object" || Array.isArray(value)) throw invalidArgType(name, "of type object", value)
}

export function validateBoolean(value: unknown, name: string): asserts value is boolean {
  if (typeof value !== "boolean") throw invalidArgType(name, "of type boolean", value)
}

// ---- Encodings: the ones node's file functions take for text, besides UTF-8 (the host's).

export type Encoding = "utf8" | "utf16le" | "latin1" | "ascii" | "base64" | "base64url" | "hex"

/** node's name of an encoding (`UTF-8` is `utf8`, `binary` is `latin1`), or undefined. */
export function normalizeEncoding(enc: unknown): Encoding | undefined {
  if (enc === undefined || enc === null || enc === "utf8" || enc === "utf-8") return "utf8"
  if (typeof enc !== "string") return undefined
  switch (enc.toLowerCase()) {
    case "utf8":
    case "utf-8":
      return "utf8"
    case "ucs2":
    case "ucs-2":
    case "utf16le":
    case "utf-16le":
      return "utf16le"
    case "latin1":
    case "binary":
      return "latin1"
    case "ascii":
      return "ascii"
    case "base64":
      return "base64"
    case "base64url":
      return "base64url"
    case "hex":
      return "hex"
  }
  return undefined
}

const BASE64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
const BASE64URL = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"

/** Bytes as text in an encoding (not UTF-8: the host decodes that). */
export function decode(bytes: Uint8Array, enc: Encoding): string {
  return (decoder ??= makeDecoder())(bytes, enc)
}

// The decoder is made when it is first needed: the engine's JIT compiles a function with enough
// typed code (this one) when its closure is made, so a function declaration here would be compiled
// when node:fs loads, used or not (about 15 ms).
let decoder: ((bytes: Uint8Array, enc: Encoding) => string) | undefined
function makeDecoder(): (bytes: Uint8Array, enc: Encoding) => string {
  return (bytes, enc) => {
    let out = ""
    switch (enc) {
      case "latin1":
      case "ascii": {
        const mask = enc === "ascii" ? 0x7f : 0xff
        for (let i = 0; i < bytes.length; i += 4096) {
          const part = bytes.subarray(i, i + 4096)
          out += String.fromCharCode(...(mask === 0xff ? part : part.map((b) => b & mask)))
        }
        return out
      }
      case "utf16le":
        for (let i = 0; i + 1 < bytes.length; i += 2) out += String.fromCharCode(bytes[i] | (bytes[i + 1] << 8))
        return out
      case "hex":
        for (let i = 0; i < bytes.length; i++) out += bytes[i].toString(16).padStart(2, "0")
        return out
      case "base64":
      case "base64url": {
        const abc = enc === "base64" ? BASE64 : BASE64URL
        let i = 0
        for (; i + 2 < bytes.length; i += 3) {
          const n = (bytes[i] << 16) | (bytes[i + 1] << 8) | bytes[i + 2]
          out += abc[n >> 18] + abc[(n >> 12) & 63] + abc[(n >> 6) & 63] + abc[n & 63]
        }
        const rest = bytes.length - i
        if (rest === 1) {
          const n = bytes[i] << 16
          out += abc[n >> 18] + abc[(n >> 12) & 63] + (enc === "base64" ? "==" : "")
        } else if (rest === 2) {
          const n = (bytes[i] << 16) | (bytes[i + 1] << 8)
          out += abc[n >> 18] + abc[(n >> 12) & 63] + abc[(n >> 6) & 63] + (enc === "base64" ? "=" : "")
        }
        return out
      }
    }
    return out
  }
}

/** Text as bytes in an encoding (UTF-8 included, for the bytes of a path). */
export function encode(text: string, enc: Encoding): Uint8Array {
  switch (enc) {
    case "utf8":
      return utf8(text)
    case "latin1":
    case "ascii": {
      const out = new Uint8Array(text.length)
      for (let i = 0; i < text.length; i++) out[i] = text.charCodeAt(i) & 0xff
      return out
    }
    case "utf16le": {
      const out = new Uint8Array(text.length * 2)
      for (let i = 0; i < text.length; i++) {
        const c = text.charCodeAt(i)
        out[2 * i] = c & 0xff
        out[2 * i + 1] = c >> 8
      }
      return out
    }
    case "hex": {
      // As node: pairs of hex digits, up to the first pair that is not one.
      const out: number[] = []
      for (let i = 0; i + 1 < text.length; i += 2) {
        const n = parseInt(text.slice(i, i + 2), 16)
        if (Number.isNaN(n) || !/^[0-9a-fA-F]{2}$/.test(text.slice(i, i + 2))) break
        out.push(n)
      }
      return new Uint8Array(out)
    }
    case "base64":
    case "base64url": {
      // As node: either alphabet, anything else skipped, the padding optional.
      const out: number[] = []
      let acc = 0
      let bits = 0
      for (let i = 0; i < text.length; i++) {
        const ch = text[i]
        if (ch === "=") break
        let v = BASE64.indexOf(ch)
        if (v === -1) v = ch === "-" ? 62 : ch === "_" ? 63 : -1
        if (v === -1) continue
        acc = (acc << 6) | v
        bits += 6
        if (bits >= 8) {
          bits -= 8
          out.push((acc >> bits) & 0xff)
        }
      }
      return new Uint8Array(out)
    }
  }
  return new Uint8Array(0)
}

/** Text as UTF-8 (a lone surrogate as U+FFFD). */
export function utf8(text: string): Uint8Array {
  const out: number[] = []
  for (let i = 0; i < text.length; i++) {
    let c = text.charCodeAt(i)
    if (c >= 0xd800 && c <= 0xdbff && i + 1 < text.length) {
      const d = text.charCodeAt(i + 1)
      if (d >= 0xdc00 && d <= 0xdfff) {
        c = 0x10000 + ((c - 0xd800) << 10) + (d - 0xdc00)
        i++
      }
    }
    if (c >= 0xd800 && c <= 0xdfff) c = 0xfffd
    if (c < 0x80) out.push(c)
    else if (c < 0x800) out.push(0xc0 | (c >> 6), 0x80 | (c & 63))
    else if (c < 0x10000) out.push(0xe0 | (c >> 12), 0x80 | ((c >> 6) & 63), 0x80 | (c & 63))
    else out.push(0xf0 | (c >> 18), 0x80 | ((c >> 12) & 63), 0x80 | ((c >> 6) & 63), 0x80 | (c & 63))
  }
  return new Uint8Array(out)
}

/** UTF-8 bytes as text (a sequence that is not UTF-8 as U+FFFD). */
export function fromUtf8(bytes: Uint8Array): string {
  let out = ""
  for (let i = 0; i < bytes.length; ) {
    const b = bytes[i]
    const need = b < 0x80 ? 0 : b >= 0xc2 && b < 0xe0 ? 1 : b >= 0xe0 && b < 0xf0 ? 2 : b >= 0xf0 && b < 0xf5 ? 3 : -1
    let c = need === 0 ? b : need === 1 ? b & 0x1f : need === 2 ? b & 0x0f : b & 0x07
    let ok = need >= 0 && i + need < bytes.length + (need === 0 ? 1 : 0)
    for (let k = 1; ok && k <= need; k++) {
      const n = bytes[i + k]
      if (n === undefined || (n & 0xc0) !== 0x80) ok = false
      else c = (c << 6) | (n & 63)
    }
    if (!ok || (need === 2 && (c < 0x800 || (c >= 0xd800 && c <= 0xdfff))) || (need === 3 && (c < 0x10000 || c > 0x10ffff))) {
      out += "�"
      i++
      continue
    }
    out += String.fromCodePoint(c)
    i += need + 1
  }
  return out
}
