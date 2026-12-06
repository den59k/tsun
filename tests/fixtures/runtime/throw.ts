function inner(): never {
  throw new Error("boom")
}
function outer() {
  inner()
}
outer()
