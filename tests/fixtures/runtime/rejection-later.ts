// A rejection whose handler comes in a later turn (a timer) is unhandled when the jobs run out.
const p = Promise.reject(new Error("too late"))
setTimeout(() => p.catch(() => console.log("never: handled too late")), 1)
