// Only a type is imported from a module that uses `import.meta`: the module is not bundled.
import type { Where } from "./lib/meta"

const w: Where = "here"
console.log(w)
