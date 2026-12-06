// Two errors of the rules of typed code, each reported at its place.
function half(x: number): f64 {
  return x / 2
}

class Named implements Struct {
  x: f64 = 0
  name: string = ""
}

console.log(half(3), new Named().x)
