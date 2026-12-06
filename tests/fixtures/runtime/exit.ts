import { exit } from "tsun"
console.log("leaving")
setTimeout(() => console.log("never"), 10)
exit(3)
