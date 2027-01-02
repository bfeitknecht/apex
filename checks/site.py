"""Check the files that the web server and boot script use."""

import re
import tomllib
from html import unescape
from pathlib import Path

root = Path("public")
index = (root / "index.html").read_text()
error = (root / "404.html").read_text()

for name in ("robots.txt", "llms.txt", "sitemap.xml", "assets/favicon.svg"):
    if not (root / name).is_file():
        raise SystemExit(f"Missing {root / name}")

for name in ("age.txt", "pgp.txt", "cv.pdf"):
    if (root / name).read_bytes() != (Path("content") / name).read_bytes():
        raise SystemExit(f"Published {name} differs from content/{name}")

for name in (
    "apex.js",
    "apex_bg.wasm",
    "dynamic.css",
    "cursor.js",
    "CommitMono-400-Regular.woff2",
):
    if (root / name).read_bytes() != (Path("dist") / name).read_bytes():
        raise SystemExit(f"Published {name} differs from the browser build")
    if f"/{name}" not in index:
        raise SystemExit(f"The boot script does not reference {name}")

if '<a href="/">dynamic version</a>' not in index:
    raise SystemExit("Expected the static index with the boot script and return link")
for html in (index, error):
    if any(
        marker in html
        for marker in ('rel="stylesheet"', 'id="dynamic-shell"', "data-trunk")
    ):
        raise SystemExit(
            "Static pages must stand alone before the dynamic version starts"
        )

projects = tomllib.loads(Path("content/projects.toml").read_text())["project"]
section = re.search(r'<section[^>]* class="projects">(.*?)</section>', index, re.DOTALL)
expected = []
for project in projects:
    if project["url"]:
        expected.append((project["url"], project["name"]))
    if "source" in project:
        expected.append((project["source"], "source"))
if (
    not section
    or [
        (unescape(url), unescape(name))
        for url, name in re.findall(r'<a href="([^"]+)">([^<]+)</a>', section[1])
    ]
    != expected
):
    raise SystemExit("Project links differ from content/projects.toml")
llms = (root / "llms.txt").read_text()
for url, name in expected:
    if f"[{name}]({url})" not in llms:
        raise SystemExit(f"Missing project in llms.txt: {name}")

profile = tomllib.loads(Path("content/profile.toml").read_text())
for link in profile["link"]:
    if f'href="{link["url"]}">{link["label"]}</a>' not in index:
        raise SystemExit(f"Missing destination: {link['label']}")

server = tomllib.loads(Path("sws.toml").read_text())["advanced"]["redirects"]
labels = ["about", "projects", "contact"]
labels += [link.get("nav", link["label"]) for link in profile["link"]]
if server[0]["source"] != "/{" + ",".join(labels) + "}":
    raise SystemExit("The section addresses in sws.toml differ from the navigation")
for label in labels:
    if f'id="{label}"' not in index:
        raise SystemExit(f"The static page has no #{label}")
