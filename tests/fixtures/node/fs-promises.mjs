// node:fs/promises against node's answers, errors included, and work in flight together. Run by
// node and by tsun in an empty directory; the two outputs are compared (tests/cli.rs).
import fsp, { readFile, writeFile, appendFile, stat, readdir, mkdir, rm, unlink, rename, copyFile, constants } from "node:fs/promises"
import { promises } from "node:fs"
import * as ns from "fs/promises"

const bytes = (b) => `bytes(${b.length}) [${Array.from(b).join(",")}]`
const error = (e) => {
  const fields = ["errno", "code", "syscall", "path", "dest"].filter((k) => e[k] !== undefined).map((k) => `${k}=${JSON.stringify(e[k])}`)
  return `${e.name} ${e instanceof Error} ${fields.join(" ")} | ${e.message}`
}
const show = async (label, f) => {
  try {
    const p = f()
    console.log(label, "returns a promise", p instanceof Promise)
    const r = await p
    console.log(label, "->", r instanceof Uint8Array ? bytes(r) : JSON.stringify(r))
  } catch (e) {
    console.log(label, "!!", error(e))
  }
}

await show("mkdir", () => mkdir("w"))
await show("mkdir recursive", () => mkdir("w/x/y", { recursive: true }))
await show("mkdir existing", () => mkdir("w"))
await show("write", () => writeFile("w/a.txt", "héllo"))
await show("write bytes", () => writeFile("w/b.bin", new Uint8Array([1, 2, 3])))
await show("write hex", () => writeFile("w/h.txt", "6869", "hex"))
await show("append", () => appendFile("w/a.txt", "!"))
await show("read utf8", () => readFile("w/a.txt", "utf8"))
await show("read bytes", () => readFile("w/b.bin"))
await show("read base64", () => readFile("w/a.txt", { encoding: "base64" }))
await show("read hex file", () => readFile("w/h.txt", "utf8"))
await show("write wx", () => writeFile("w/a.txt", "x", { flag: "wx" }))
const st = await stat("w/a.txt")
console.log("stat", st.isFile(), st.isDirectory(), st.size, typeof st.mtimeMs)
await show("stat missing", () => stat("w/nope"))
await show("readdir", async () => (await readdir("w")).sort())
await show("readdir recursive", () => readdir("w", { recursive: true }))
await show("readdir file", () => readdir("w/a.txt"))
await show("copy", () => copyFile("w/a.txt", "w/c.txt"))
await show("copy excl", () => copyFile("w/a.txt", "w/c.txt", constants.COPYFILE_EXCL))
await show("copy missing", () => copyFile("w/nope", "w/c.txt"))
await show("rename", () => rename("w/c.txt", "w/d.txt"))
await show("rename missing", () => rename("w/nope", "w/e.txt"))
await show("unlink", () => unlink("w/d.txt"))
await show("unlink missing", () => unlink("w/d.txt"))
await show("rm missing", () => rm("w/nope"))
await show("rm missing force", () => rm("w/nope", { force: true }))
await show("rm dir", () => rm("w/x"))
await show("rm dir recursive", () => rm("w/x", { recursive: true }))
await show("read missing", () => readFile("w/nope.txt", "utf8"))
await show("read dir", () => readFile("w"))
await show("path not string", () => readFile(42))
await show("bad encoding", () => readFile("w/a.txt", "klingon"))

// Many at once: each settles when its work is done, in any order; the results are each its own.
const names = Array.from({ length: 50 }, (_, i) => `w/many-${i}.txt`)
await Promise.all(names.map((n, i) => writeFile(n, `file ${i}`)))
const texts = await Promise.all(names.map((n) => readFile(n, "utf8")))
console.log("many", texts.every((t, i) => t === `file ${i}`), texts.length)
const settled = await Promise.allSettled([readFile("w/many-1.txt", "utf8"), readFile("w/none.txt"), stat("w")])
console.log("settled", settled.map((s) => s.status + ":" + (s.status === "fulfilled" ? typeof s.value : s.reason.code)).join(" "))

console.log("default", typeof fsp.readFile, promises.readFile === readFile, ns.stat === stat, fsp.constants.COPYFILE_EXCL)
await show("rm all", () => rm("w", { recursive: true, force: true }))
