// The 0xbf mark: "^@", the "@" inverted in a box, on a filled shape.
//
// Inputs, with `--input name=value`:
// - variant: light (default; black shape, white glyphs) or dark.
// - shape: circle (default), square or rounded. The circle needs smaller
//   glyphs to keep them inside its edge.
#let variant = sys.inputs.at("variant", default: "light")
#let shape = sys.inputs.at("shape", default: "circle")
#let (fill, ink) = if variant == "dark" { (white, black) } else {
  (black, white)
}
#let size = if shape == "circle" { 19pt } else { 23pt }

#set page(width: 32pt, height: 32pt, margin: 0pt, fill: none)
#set text(font: "CommitMono", size: size, fill: ink)

#let background = if shape == "circle" {
  circle(radius: 16pt, fill: fill, stroke: none)
} else {
  rect(width: 32pt, height: 32pt, fill: fill, stroke: none, radius: if shape
    == "rounded" { 7pt } else { 0pt })
}
#let at = box(fill: ink)[#text(fill: fill)[@]]

#place(background)
#place(center + horizon, dx: -0.8pt * (size / 19pt), dy: 0.1pt, [^#at])
