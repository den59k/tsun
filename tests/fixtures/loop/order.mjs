// The order of work against node's: the top level, then the jobs (promise reactions and
// queueMicrotask, in the order queued), then the timers due (in the order of when they are due,
// then made; the jobs after each), the immediates, the timers made by those. The delays are far
// apart, for a slow machine.
setTimeout(() => {
  console.log("timeout 1")
  setTimeout(() => console.log("nested timeout 0"), 0)
  setImmediate(() => console.log("immediate from timeout"))
  Promise.resolve().then(() => console.log("promise from timeout 1"))
  queueMicrotask(() => console.log("microtask from timeout 1"))
}, 1)
setTimeout(() => console.log("timeout 1, made second"), 1)
setTimeout(() => console.log("timeout 0 is 1"), 0)
setTimeout(() => console.log("timeout 300"), 300)
setTimeout(() => console.log("timeout 100"), 100)
setTimeout((a, b) => console.log("timeout 100 with", a, b), 100, "x", 7)
const gone = setTimeout(() => console.log("never: cleared"), 5)
clearTimeout(gone)
Promise.resolve().then(() => console.log("promise"))
queueMicrotask(() => console.log("microtask"))
;(async () => {
  console.log("async start")
  await null
  console.log("async after await")
  await new Promise((r) => setTimeout(r, 200))
  console.log("async after 200 ms")
})()
Promise.reject(new Error("handled")).catch((e) => console.log("caught", e.message))
console.log("top level end")
