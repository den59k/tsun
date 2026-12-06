// exit() in a promise job: the jobs after it and the timers do not run.
import { exit } from "tsun"
Promise.resolve().then(() => {
  console.log("in a job")
  exit(5)
})
Promise.resolve().then(() => console.log("never: a later job"))
setTimeout(() => console.log("never: a timer"), 0)
