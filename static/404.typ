// The cells of the grid in static/404.css, row by row. The middle one holds the text.
#let (columns, rows) = (23, 21)
#let (middle-x, middle-y) = (calc.quo(columns, 2), calc.quo(rows, 2))

#html.div(class: "grid", for y in range(rows) {
  for x in range(columns) {
    if (x, y) == (middle-x, middle-y) {
      html.main({
        html.h1("404")
        html.p("Not Found")
        html.p(html.a(href: "/", "home"))
      })
    } else if calc.odd(calc.abs(x - middle-x) + calc.abs(y - middle-y)) {
      html.div(class: "hatched")
    } else {
      html.div()
    }
  }
})
