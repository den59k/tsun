// The order of a program's work: its top level, then the promise jobs (microtasks, in the order
// queued), then the timers by when they are due, with the jobs a timer makes run before the next.
const log: string[] = []
const say = (s: string) => log.push(s)

setTimeout(() => say("timeout 30"), 30)
setTimeout(() => {
  say("timeout 0")
  Promise.resolve().then(() => say("job from timeout 0"))
  queueMicrotask(() => say("microtask from timeout 0"))
}, 0)
setTimeout((a: string, b: number) => say(`timeout 10 with ${a} ${b}`), 10, "x", 7)
const cleared = setTimeout(() => say("never"), 5)
clearTimeout(cleared)

let ticks = 0
const every = setInterval(() => {
  ticks++
  say(`interval ${ticks}`)
  if (ticks === 3) clearInterval(every)
}, 60)

queueMicrotask(() => say("microtask"))
Promise.resolve().then(() => say("promise"))
;(async () => {
  say("async start")
  await null
  say("async after await")
  await new Promise((done) => setTimeout(done, 20))
  say("async after 20 ms")
})()
say("top level end")

// Late enough that a slow machine still runs every timer above first.
setTimeout(() => console.log(log.join("\n")), 500)
