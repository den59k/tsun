// setImmediate: after the operations the loop waits for, before the next turn's timers; one
// queued by an immediate runs in the next turn, after the timers due by then (one set for 1 ms
// and waited out here) and long before a later timer (the delay far off, for a slow machine).
setTimeout(() => {
  setTimeout(() => console.log("timeout from timeout, 200 ms"), 200)
  setImmediate(() => {
    console.log("immediate 1")
    setImmediate(() => console.log("immediate from immediate"))
    setTimeout(() => console.log("timeout from immediate 1, due by the next turn"), 1)
    Promise.resolve().then(() => console.log("job of immediate 1"))
    const start = performance.now()
    while (performance.now() - start < 5) {}
  })
  setImmediate((x) => console.log("immediate 2 with", x), 42)
  const gone = setImmediate(() => console.log("never: cleared"))
  clearImmediate(gone)
}, 1)
