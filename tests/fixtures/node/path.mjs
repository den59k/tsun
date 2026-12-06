// node:path against node's answers: every function of posix, win32 and the system's on a table of
// inputs. Run by node and by tsun; the two outputs are compared (tests/cli.rs).
import path, { posix, win32, sep, delimiter, join, resolve, dirname, basename, extname, relative, normalize, isAbsolute, parse, format, toNamespacedPath } from "node:path"
import * as ns from "path"

const paths = [
  "", ".", "..", "/", "//", "///", "a", "a/", "a//b", "/a/b/c", "/a/b/c/", "a/./b/../c", "../../x", "./x/../../y",
  "foo.txt", ".bashrc", ".bashrc.bak", "a/b.c.d", "a/b.", "a/.b", "a/..b", "a.b/c", "/a/b/c.d/", "...", "a/...",
  "C:", "C:\\", "C:/", "c:\\x\\y.z", "C:x", "C:..\\x", "\\x\\y", "\\\\server\\share", "\\\\server\\share\\",
  "\\\\server\\share\\a\\b", "//server/share/a", "\\\\?\\C:\\x", "\\\\.\\pipe\\x", "a\\b/c", "x:\\..\\..", "a:b", "a:b/c",
]
const show = (f) => {
  try {
    return JSON.stringify(f())
  } catch (e) {
    return `throws ${e.name} ${e.code}: ${e.message}`
  }
}
for (const [name, p] of [["posix", posix], ["win32", win32]]) {
  console.log(`== ${name} sep=${JSON.stringify(p.sep)} delimiter=${JSON.stringify(p.delimiter)}`)
  for (const x of paths) {
    console.log(JSON.stringify(x), "normalize", show(() => p.normalize(x)), "dirname", show(() => p.dirname(x)), "basename", show(() => p.basename(x)),
      "extname", show(() => p.extname(x)), "isAbsolute", show(() => p.isAbsolute(x)), "parse", show(() => p.parse(x)))
    console.log("   ", "basename .c", show(() => p.basename(x, ".c")), "basename c", show(() => p.basename(x, "c")), "format(parse)", show(() => p.format(p.parse(x))))
  }
  const pairs = [["a", "b"], ["/a", "b"], ["a", "/b"], ["/a/b", "../c"], ["", ""], ["a", ""], ["C:\\a", "b"], ["C:\\a", "D:b"], ["\\\\s\\h", "x"], ["a/b/", "c/"], ["/", "/"], ["//a", "b"], ["\\\\", "a"]]
  for (const [a, b] of pairs) {
    console.log(JSON.stringify([a, b]), "join", show(() => p.join(a, b)), "absolute resolve", show(() => p.isAbsolute(p.resolve(a, b))))
  }
  const rel = [
    ["/a/b/c", "/a/d"], ["/a/b", "/a/b/c/d"], ["/a/b/c", "/a"], ["/", "/a"], ["/a", "/"], ["/a/b", "/a/b"], ["/a/bc", "/a/b"],
    ["C:\\a\\b", "C:\\a\\c"], ["C:\\A\\b", "c:\\a\\B\\x"], ["C:\\a", "D:\\a"], ["\\\\s\\h\\a", "\\\\s\\h\\b"], ["C:\\", "C:\\x"], ["C:\\x\\y", "C:\\"],
  ]
  for (const [a, b] of rel) console.log("relative", JSON.stringify([a, b]), show(() => p.relative(a, b)))
  const abs = name === "posix" ? ["/x/y", "/x/../y/./z"] : ["C:\\x\\y", "c:/x/../y/z", "\\\\server\\share\\x\\..\\y", "\\\\?\\C:\\x"]
  for (const a of abs) console.log("resolve", JSON.stringify(a), show(() => p.resolve(a)), show(() => p.resolve("/ignored", a, "z")), "toNamespacedPath", show(() => p.toNamespacedPath(a)))
  for (const o of [{ dir: "/x", base: "y.z" }, { root: "/", base: "y" }, { root: "C:\\", dir: "C:\\x", name: "n", ext: "e" }, { name: "n", ext: ".e" }, { base: "b", name: "ignored", ext: ".ignored" }, {}]) {
    console.log("format", JSON.stringify(o), show(() => p.format(o)))
  }
  for (const bad of [undefined, null, 1, true, {}, ["a"]]) {
    console.log("bad", show(() => p.join("a", bad)), show(() => p.basename(bad)), show(() => p.relative(bad, "a")), show(() => p.resolve(bad)), show(() => p.format(bad)))
  }
}
// The system's own: the same as one of the two, and relative paths resolved against the working
// directory (the same for both runs).
const win = sep === "\\"
const sys = win ? win32 : posix
console.log("system", sep === sys.sep, delimiter === sys.delimiter, path === sys, ns.default === sys, path.posix === posix, path.win32 === win32, posix.win32 === win32)
for (const x of ["a/b", "../x", "", "."]) {
  console.log(JSON.stringify(x), join(x, "y") === sys.join(x, "y"), resolve(x) === sys.resolve(x), isAbsolute(resolve(x)), relative(resolve(x), resolve("z")),
    dirname(x) === sys.dirname(x), basename(x) === sys.basename(x), extname(x) === sys.extname(x), normalize(x) === sys.normalize(x),
    JSON.stringify(parse(x)) === JSON.stringify(sys.parse(x)), format(parse(x)) === sys.format(sys.parse(x)), toNamespacedPath(x) === sys.toNamespacedPath(x))
}
