async function load(): Promise<number> {
  await null
  throw new TypeError("no data")
}
load()
