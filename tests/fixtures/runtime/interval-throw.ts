// An interval that throws: the program ends with the error, no more ticks, no other timer.
let n = 0
setInterval(() => {
  n++
  console.log("tick", n)
  if (n === 2) throw new Error("in an interval")
}, 1)
setTimeout(() => console.log("never"), 1000)
