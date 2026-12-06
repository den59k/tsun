setTimeout(() => {
  console.log("before")
  throw new RangeError("in a timer")
}, 1)
setTimeout(() => console.log("never printed"), 50)
