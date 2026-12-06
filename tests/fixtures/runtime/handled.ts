// A rejection handled before the jobs run out is no error.
const p = Promise.reject(new Error("later"))
setTimeout(() => {}, 1)
p.catch((e: Error) => console.log("caught", e.message))
