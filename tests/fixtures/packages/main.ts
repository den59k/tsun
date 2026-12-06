// Packages from node_modules: `exports` with conditions, subpaths and a pattern, a package's own
// `#imports`, the `module` field, and a package shipped as TypeScript.
import { hello, version } from "greeter"
import extra from "greeter/extra"
import { word } from "greeter/locale/fr"
import { clamp } from "@scope/util"
import { hypot2 } from "typed-math"

console.log(hello("tsun"), version, extra, word)
console.log(clamp(15, 0, 10))
const h: f64 = hypot2(3, 4)
console.log(h)
