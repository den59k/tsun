// setImmediate: after the operations the loop waits for, before the next turn's timers; one
// queued by an immediate runs in the next turn.
setTimeout(() => {
  setTimeout(() => console.log("timeout from timeout, 20 ms"), 20)
  setImmediate(() => {
    console.log("immediate 1")
    setImmediate(() => console.log("immediate from immediate"))
    Promise.resolve().then(() => console.log("job of immediate 1"))
  })
  setImmediate((x) => console.log("immediate 2 with", x), 42)
  const gone = setImmediate(() => console.log("never: cleared"))
  clearImmediate(gone)
}, 1)
