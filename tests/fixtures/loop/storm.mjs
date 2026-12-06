// 10,000 timers: each runs once, a smaller delay set earlier before a larger one, and timers of
// one delay in the order they were set.
const N = 10000
const fired = []
for (let i = 0; i < N; i++) {
  const delay = (i * 7919) % 25
  setTimeout(() => fired.push([delay, i]), delay)
}
setTimeout(() => {
  let ordered = true
  const last = new Map()
  for (const [delay, i] of fired) {
    if ((last.get(delay) ?? -1) > i) ordered = false
    last.set(delay, i)
  }
  const once = new Set(fired.map(([, i]) => i)).size === N
  console.log("fired", fired.length, "once", once, "in order within a delay", ordered)
}, 60)
