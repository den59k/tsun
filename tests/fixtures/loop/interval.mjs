// An interval cleared from its own callback runs no more; one cleared from a timeout too.
let n = 0
const id = setInterval(() => {
  n++
  console.log("tick", n)
  Promise.resolve().then(() => console.log("job after tick", n))
  if (n === 3) {
    clearInterval(id)
    setTimeout(() => console.log("after the last tick, n =", n), 20)
  }
}, 2)
let m = 0
const other = setInterval(() => {
  m++
}, 1)
setTimeout(() => {
  clearInterval(other)
  const seen = m
  setTimeout(() => console.log("the other interval stopped:", m === seen, m > 0), 200)
}, 15)
