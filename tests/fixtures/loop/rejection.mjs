// A rejection handled later in the same turn (before the jobs run out) is no error; the program
// goes on to its timers.
const p = Promise.reject(new Error("late"))
queueMicrotask(() => {
  p.catch((e) => console.log("handled in a later job:", e.message))
})
const q = Promise.reject(new Error("later"))
Promise.resolve()
  .then(() => null)
  .then(() => q.catch((e) => console.log("handled two jobs later:", e.message)))
setTimeout(() => console.log("the timer still runs"), 1)
