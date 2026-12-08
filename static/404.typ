// The cells of the grid in static/404.css, row by row. The middle one holds the text.
#let (columns, rows) = (23, 21)
#let (middle-x, middle-y) = (calc.quo(columns, 2), calc.quo(rows, 2))

// The failure as a JSON response body. The script below fills in path and
// timestamp. Without JavaScript they stay null.
#let body = html.pre({
  "{\n"
  "  \"status\": 404,\n"
  "  \"error\": \"Not Found\",\n"
  "  \"message\": \"Nothing is here.\",\n"
  "  \"method\": \"GET\",\n"
  "  \"path\": "
  html.span(id: "path", "null")
  ",\n"
  "  \"timestamp\": "
  html.span(id: "timestamp", "null")
  ",\n"
  "  \"home\": \""
  html.a(href: "/", "/")
  "\"\n"
  "}"
})

#html.div(class: "grid", for y in range(rows) {
  for x in range(columns) {
    if (x, y) == (middle-x, middle-y) {
      html.main(body)
    } else if calc.odd(calc.abs(x - middle-x) + calc.abs(y - middle-y)) {
      html.div(class: "hatched")
    } else {
      html.div()
    }
  }
})

// textContent and JSON.stringify: the path cannot inject markup.
#html.script(
  "document.getElementById(\"path\").textContent = JSON.stringify(location.pathname + location.search);\n"
    + "document.getElementById(\"timestamp\").textContent = JSON.stringify(new Date().toISOString().slice(0, 19) + \"Z\");\n",
)
