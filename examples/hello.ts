// tsun run examples/hello.ts [name]
import { argv } from "tsun"

// argv: tsun, this file, then the arguments.
const who: string = argv[2] ?? "world"
console.log(`Hello, ${who}!`)
