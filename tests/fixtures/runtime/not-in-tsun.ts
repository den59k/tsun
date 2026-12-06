import { readFileSync, createReadStream, readFile } from "node:fs"
import { exists } from "fs"
import { join, matchesGlob } from "node:path"
import { cwd, readText } from "tsun"
console.log(readFileSync, createReadStream, readFile, exists, join, matchesGlob, cwd, readText)
