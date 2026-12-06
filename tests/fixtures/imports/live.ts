// A binding that changes after its module has run.
export let count = 0
export function bump(): void {
  count++
}
