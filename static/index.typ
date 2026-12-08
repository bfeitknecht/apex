#let profile = toml("../content/profile.toml")
#let projects = toml("../content/projects.toml").project
#let ring = toml("../content/polyring.toml")
#let age = read("../content/age.txt").trim()
#let pgp = read("../content/pgp.txt").trim()

#let link(url, label) = if url == "" { label } else { html.a(href: url, label) }

#html.header({
  html.h1("basil feitknecht")
  html.p(profile.description.trim().replace("\n", " "))
  html.p(profile.about.trim().replace("\n", " "))
})

#html.main({
  // The names are big, the descriptions run on between them.
  html.section(class: "projects", {
    html.h2("projects")
    html.p(
      projects
        .map(project => (link(project.url, project.name), project.description))
        .flatten()
        .join(" "),
    )
  })

  html.section({
    html.h2("contact")
    html.ul(for row in profile.contact { html.li(link(row.url, row.label)) })
  })

  html.section({
    html.h2("elsewhere")
    html.ul(for row in profile.link { html.li(link(row.url, row.label)) })
  })

  html.section({
    html.h2("keys")
    html.h3(link("/age.txt", "age.txt"))
    html.pre(age)
    html.h3(link("/pgp.txt", "pgp.txt"))
    html.pre(pgp)
  })
})

#html.footer({
  html.hr()
  html.p({
    link(ring.previous, "previous")
    " · "
    link(ring.hub, "polyring")
    " · "
    link(ring.next, "next")
  })
  html.p(link("/", "dynamic version"))
})
