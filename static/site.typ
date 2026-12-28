#let origin = "https://0xbf.ch"

#let page(
  title: none,
  description: none,
  path: none,
  boot: false,
  css: (),
  body,
) = html.html(lang: "en", {
  html.head({
    html.meta(charset: "utf-8")
    html.meta(name: "viewport", content: "width=device-width, initial-scale=1")
    html.title(title)
    if description != none {
      html.meta(name: "description", content: description)
    }
    if path != none { html.link(rel: "canonical", href: origin + path) }
    html.link(rel: "icon", href: "/assets/favicon.svg", type: "image/svg+xml")
    html.style(("site.css", ..css).map(read).join())
  })
  html.body({
    body
    // Inline, after the content: the static version paints first, and the
    // dynamic version starts without one more request.
    if boot { html.script(read("../browser/boot.js")) }
    if "reload" in sys.inputs { html.script(read("../browser/reload.js")) }
  })
})

#let profile = toml("../content/profile.toml")

#document("index.html", page(
  title: lower(profile.name),
  description: profile.description.trim().replace("\n", " "),
  path: "/",
  boot: true,
  include "index.typ",
))

#document("404.html", page(
  title: "404 Not Found",
  css: ("404.css",),
  include "404.typ",
))

// Every URL of this host, then the subdomains. The subdomains have their own
// sitemaps for their pages: robots.txt lists those.
#let sitemap = (
  ..("/", "/cv", "/age.txt", "/pgp.txt", "/llms.txt").map(path => (
    origin + path
  )),
  "https://blog.0xbf.ch/",
  "https://gallery.0xbf.ch/",
  "https://guestbook.0xbf.ch/",
)

#asset("sitemap.xml", {
  "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"
  "<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n"
  for url in sitemap { "  <url><loc>" + url + "</loc></url>\n" }
  "</urlset>\n"
})
#asset("robots.txt", read("robots.txt"))
#let projects = (
  toml("../content/projects.toml")
    .project
    .map(project => {
      let label = if project.url == "" { project.name } else {
        "[" + project.name + "](" + project.url + ")"
      }
      "- " + label + ": " + project.description
    })
)
#asset(
  "llms.txt",
  read("llms.txt").replace("{{projects}}", projects.join("\n")),
)
#asset("age.txt", read("../content/age.txt", encoding: none))
#asset("pgp.txt", read("../content/pgp.txt", encoding: none))
#asset("cv.pdf", read("../content/cv.pdf", encoding: none))
#asset("assets/favicon.svg", read("assets/favicon.svg", encoding: none))
// The button of the guestbook (its /button.svg).
#asset("assets/guestbook.svg", read("assets/guestbook.svg", encoding: none))
#asset("assets/mark.svg", read("assets/mark.svg", encoding: none))
// Safari and iOS request these from the root without a <link>.
#asset("favicon.ico", read("assets/favicon.ico", encoding: none))
#asset("apple-touch-icon.png", read(
  "assets/apple-touch-icon.png",
  encoding: none,
))
