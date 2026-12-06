// The "tsun" module: what a program has of its process, in Bun's shape (not node's `process`).
// tsun resolves the specifier "tsun" to this source; the functions are the host's, imported from
// its bridge `host:process` (src/host/process.rs). Its declarations for an editor are in
// tsun.d.ts (src/js/tsun.d.ts, written by `tsun init`): keep the two the same.

import { argv as hostArgv, env as hostEnv, cwd as hostCwd, exit as hostExit } from "host:process"

/** tsun's path, the program's file (both absolute), then the program's arguments:
 *  `tsun app.ts a b` gives `[".../tsun", ".../app.ts", "a", "b"]`. */
export const argv: string[] = hostArgv()
/** The environment variables as the program started with them. */
export const env: { [name: string]: string | undefined } = hostEnv()
/** The working directory. */
export function cwd(): string {
  return hostCwd()
}
/** Ends the program now with this exit code (0 by default): timers, operations and promise jobs
 *  left do not run. */
export function exit(code?: number): never {
  hostExit(code)
  throw new Error("exit returned")
}
