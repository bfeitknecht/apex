# Architecture

Two versions of one site, **static** and **dynamic**, and one URL. The static
version is plain HTML from Typst. The dynamic version is one crate and one
state machine with three frontends: **browser**, **ssh** and **native**. The
document at the URL is the static version until a browser with WebAssembly
replaces it with the dynamic one.

```text
                    https://0xbf.ch/                ssh -p 2222 0xbf.ch
                 ┌───────────────────┐           ┌──────────────┐
                 │  static (Typst)   │           │    russh     │
                 │  + dynamic if can │           │    (tcp)     │
                 └─────────┬─────────┘           └──────┬───────┘
                           │                            │
               static/ ────┤                            │
                           │ boot.js → /apex.js         │
                  frontends/browser                frontends/ssh
                           │                            │
                           └──────────┬─────────────────┘
                                      │
                     dynamic: app → ui → visuals
                                      │
                              content/*.toml  ← the only copy
```

## Layout

```text
content/               the content of the site: profile.toml, projects.toml,
                       age.txt, pgp.txt, cv.pdf, portrait.txt
src/
├── main.rs            apex        native frontend (and the browser's wasm entry point)
├── bin/ssh.rs         ssh         SSH server entry point (feature `ssh`)
├── lib.rs             module map
├── content.rs         the content types; build.rs fills them from content/
├── app/               state: mod (views, scroll, tick), input (Command, keys),
│                      focus (Tab order, Enter), pointer (hover, click), clock
├── ui/                rendering, one module per screen: nav, portfolio/ (page
│                      layout, footer), document, help, visuals (lichen);
│                      theme and text are shared helpers
├── visuals/           the lichen simulation; pacer (speed)
└── frontends/         native; ssh/ (settings, decoder, session);
                       browser/ (painter, input, mirror, lichen)
static/                the static version: Typst sources and the favicon
browser/               the browser frontend's shell: dynamic.html (Trunk entry),
                       boot.js, dynamic.css, cursor.js
assets/                Commit Mono and its licence
sws.toml               server configuration for the document root
```

## Five rules

1. **`frontends` → `app` → `content`.** A frontend owns the event loop. It does
   not own navigation. `app` never names a frontend.
2. **`ui` is a pure function of `&App`.** It reads state and returns cells and
   hit ranges. It does not change state and it does not call a backend.
3. **`visuals` does no rendering.** It uses no `ratatui`, no `web-sys` and no
   DOM. Lichen returns grey levels, and `ui` decides how a terminal shows
   them.
4. **`content/` is data and it is the only copy.** `build.rs` parses the TOML at build time
   into Rust statics, so no binary parses TOML. Typst reads the same files with `toml(..)`. No sentence, URL
   or project appears twice.
5. **One clock for all frontends.** `App::tick(elapsed_ms) -> bool` advances the
   animation of the current view and reports whether a new frame is due. Native,
   SSH and the browser all call this function.

## One URL, one document

The site has no second path and no second host. `https://0xbf.ch/` returns one
document, the static version:

| Visitor               | What happens                                                                                                                                                                                                                                  |
| --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| WebAssembly available | `browser/boot.js` (inlined at the end of the static HTML) downloads `/apex.js`, the wasm, the font and `dynamic.css` at once. When all are ready, it replaces the static markup with the dynamic version. Until then the static version stays |
| `/?static`            | `boot.js` returns at once: the static version stays                                                                                                                                                                                           |
| no WebAssembly        | nothing runs and the static version stays as Typst built it                                                                                                                                                                                   |
| scripting off         | the same result, because the script is the only thing that could change it                                                                                                                                                                    |
| terminal              | `ssh -p 2222 0xbf.ch` shows the dynamic version through russh (any username, no prompt)                                                                                                                                                       |

Details of the swap and the document root: section "The static version" below.

## Rendering in the browser

`frontends::browser` renders `ui::draw` into a Ratatui `TestBackend` and
paints that buffer on a Canvas 2D (`#grid`), one glyph per cell. It paints
again only when the buffer or the scroll offset changes. The cell is the pixel
box of a drawn `█` in Commit Mono, snapped to device pixels. `Reset`
is white on black, `REVERSED` swaps the two. In the light scheme the painter
inverts every colour: WebKit can draw a canvas with a CSS filter at a lower
resolution.

The app owns the text size (`Browser::zoom`, 16 px at 1, from 0.5 to 4). Page
zoom in Safari keeps the device pixel ratio and pinch zoom only scales the
canvas: both blur it. So Cmd or Ctrl with `+` `-` `0`, Ctrl+wheel (a trackpad
pinch in Chrome and Firefox), the gesture events of Safari and a two-finger
pinch on a touch screen set the font size instead. The frame loop then
measures the cell again and the grid reflows. `localStorage` (`apex-zoom`)
keeps the size. `touch-action: none` stops the browser pinch zoom. Two layers sit on top:

- `#lichen-pixels` holds the colony as `ImageData`, max-pooled at
  `1 << pixelation`. Zooming therefore does not run the simulation again.
- `#selectable-text` mirrors every cell as real text at the same positions.
  This layer provides selection, copy and find without one DOM node per cell.

Touch scrolls the portfolio by pixels. The browser keeps the part of a row in
`Browser::fraction` and draws the frame one row taller than `app.height`, so
the next row shows while the body moves under the top bar. After a fling the
page glides on and then settles on a whole row. Keys, the wheel and clicks
scroll by whole rows.

`?verbose` in the URL logs the start, the grid, every command, click and
opened link to the console. Errors and panics always go to the console.

## SSH rendering

`frontends::ssh` gives each session a fixed-size `Buffer`. It renders into the
buffer with the same `ui::draw`, compares it with the previous frame and flushes
every 10 ms. The sessions are independent: each one has its own scroll position,
seeds and visual state.

## Features

- `ssh`: adds `russh` and `tokio`. The `ssh` binary sets
  `required-features = ["ssh"]`, so a plain `cargo build` still targets wasm.

## Navigation and input

This document describes what the code implements. The interface has one
portfolio page with an about, a projects and a contact section, then one
section per destination from `content/profile.toml`, a document viewer, the lichen colony behind the logo and a
help box on top (`?`, or the `?!` footer link). The same keys work in the browser, in the native terminal and
in an SSH session. Pointer input repeats the keyboard.

### View graph

```text
                 ┌─────────────── portfolio ───────────────┐
                 │ about ⇄ projects ⇄ contact ⇄ cv ⇄ blog ⇄ art │
                 └───────┬─────────────────────────┬───────┘
                         │ cv / blog / gallery      │ age, pgp, me
                         ▼                          ▼
                     external link             document ──Esc──▶ portfolio
                         │
         Tab to the logo, then Enter three times
                         ▼
                      lichen ──Esc / click──▶ portfolio
```

A click on the logo only goes to the top. Any other key between the Enter
presses starts the count again.

When you leave a view, the dynamic version returns to the portfolio section, the scroll
position and the focused link that opened it (`App::back`,
`App::document_scroll`).

### Keys

| Key                              | Portfolio                           | Lichen                   |
| -------------------------------- | ----------------------------------- | ------------------------ |
| `j` `k` / arrows / wheel / swipe | scroll                              | pixelation               |
| `d` `u` / PgDn, PgUp             | scroll half a page                  | –                        |
| `gg` / `G`, Home / End           | top / bottom                        | –                        |
| `h` `l` / `1`–`6`                | previous / next / jump to section   | leave to a section       |
| Tab / `n` `N`                    | next / previous link                | –                        |
| Enter                            | open the focused link               | –                        |
| `-` `+`                          | –                                   | speed                    |
| `0`                              | –                                   | default speed            |
| space                            | –                                   | pause / resume           |
| `r`                              | –                                   | new seed                 |
| `?`                              | toggle help                         | toggle help              |
| Esc                              | close help, then close the document | back to the portfolio    |
| `q`                              | quit (native / SSH only)            | quit (native / SSH only) |

In lichen, scrolling while the simulation runs changes the pixelation, not the
position. The simulation has a fixed resolution, so zoom is a property of the
display.

### Pointer and touch

Hover reports the item under the cursor (logo, nav item or link)
and `click` activates it. Both use `App::hover`, `App::clear_hover` and
`App::click`, so the browser and a terminal with mouse reporting share one hit
test, `App::target_at`: `ui::nav_item_at` for the top bar, `PortfolioPage::link_at`
for the portfolio.

The browser handles text selection natively. A mirrored text layer sits at the
same cell positions, so selection, copy and the browser search work. Cell
positions come from the renderer's own cell size (`set_cell_size`), not from
`window / columns`. The cell cursor and the selection swap black and white:
the selection is one rect per row, snapped to whole cells.

### Boundaries

- Every view is a `View` variant and every transition is an `App` method. A
  frontend only decodes input into a `Command` (or a pointer call).
- Links come from `content` and carry a `LinkTarget`. The terminal shows the
  destination next to the focused link. The browser opens the link.
- Reduced motion: `tick` is the only clock. A frontend that does not call it, or
  calls it with `0`, stops lichen and changes no state.

## The static version (`static/`)

`static/` is plain Typst. Its bundle export writes every file with the two
built-in functions `document(path, …)` and `asset(path, data)`; no package is
involved. It is plain HTML with a little CSS, inlined in a `<style>` element:
`site.css` on every page (Helvetica Neue, with tracking), and `404.css` on the
404 page (an irregular checkerboard, the failure as a JSON object in Commit
Mono). The 404 page loads `/CommitMono-400-Regular.otf`, the font file of the
dynamic version in the same document root. An inline script fills in the path
and the time; without JavaScript they stay `null`.

| File                   | Holds                                                                                         |
| ---------------------- | --------------------------------------------------------------------------------------------- |
| `site.typ`             | the entry point: `page` (the `<head>`), one `#document` per page, one `#asset` per plain file |
| `index.typ`, `404.typ` | the body of each page; it reads its data from `content/`                                      |
| `site.css`, `404.css`  | the styles, inlined into the `<head>`                                                         |

The static HTML has no element of the dynamic version. `boot.js` creates
`#dynamic-shell` (the canvases, the text layer, the cursor and the tone filter)
when it swaps.

It is the document at `https://0xbf.ch/`, not a fallback behind a separate URL.
A browser that can run WebAssembly replaces it in place with the dynamic
version (see above), unless the URL has `?static`. All other browsers read it
as it is. The dynamic version's footer links to it (`</>`, `/?static`).

### One document root

The container serves one tree with one URL space:

```text
public/
├── index.html                     static, with boot.js inlined (it may swap in dynamic)
├── 404.html, sitemap.xml, robots.txt, llms.txt
├── assets/favicon.svg, favicon.ico, apple-touch-icon.png
├── age.txt, pgp.txt, cv.pdf       emitted by the same build, from content/
├── apex.js, apex_bg.wasm          dynamic, browser frontend (Trunk)
├── dynamic.css, cursor.js         its shell
└── CommitMono-400-Regular.otf     its font, and the licence
```

Two toolchains write into this directory and their output does not overlap.
`static/` builds the document. `browser/` and `src/` build the assets of the
dynamic version.

The fallback has no separate URL. No visitor is sent to another address, and no
crawler must know about the second version. The cost is the download order: a
modern visitor downloads the static HTML (a few KB) before the dynamic version
replaces it. The asset names of the dynamic version cannot include a content
hash, because a different toolchain builds the static version that loads them. `Trunk.toml` therefore sets
`filehash = false`, and `sws.toml` sends `no-cache` (ETag revalidation).

### Content

`content/` holds what both versions share: the projects, the keys and the
links. Everything else is each version's own: the dynamic version's words are
in `content/profile.toml` (and `src/`), the static version's in its page
files (`static/index.typ`, `static/404.typ`).

| File                         | Dynamic (Rust)                    | Static (Typst)                             |
| ---------------------------- | --------------------------------- | ------------------------------------------ |
| `content/projects.toml`      | `build.rs`: name, summary, url    | `name` and `url`: the projects section     |
| `content/profile.toml`       | all of it: words, links, contacts | only `link` and `contact`                  |
| `content/polyring.toml`      | `<< o >>` in the footer           | links in the footer                        |
| `content/age.txt`, `pgp.txt` | embedded                          | shown in `<pre>`, emitted with `#asset(…)` |
| `content/cv.pdf`             | linked                            | linked, emitted with `#asset(…)`           |
| `content/portrait.txt`       | the `me` document                 | –                                          |

`static/llms.txt` is written by hand, as in glob. It follows
[llmstxt.org](https://llmstxt.org). `static/robots.txt` points a crawler at the
sitemap and at those of the blog and the gallery. `site.typ` copies both into the bundle root with `#asset`. No build
step generates them, so update `llms.txt` when `projects.toml` changes.

### Build

```sh
just serve      # both toolchains, then serve ./public on :8080
just serve --static  # Typst only: the static version, rebuilt on every change
just serve --dynamic # Trunk only: the browser frontend over the existing static version
just build      # ./public: page, then dist over it
just static        # ./public: page + artifacts
just browser    # ./dist: the browser frontend's assets only
```

The entry point is `static/site.typ`. It includes the page files and reads
`robots.txt`, `llms.txt` and `assets/` (the favicon from `brand/`). Typst uses
the same flags locally and in the container, and needs no network:

```sh
typst compile --features html,bundle --format bundle --root . static/site.typ public
```

`--root .` lets `static/` read `../content/…`. Typst marks the bundle
export as experimental; it prints a warning on every build.

### Writing HTML in Typst

The static version uses only `html.*`, the built-in module of Typst 0.15. Three rules
matter:

- **Use the typed constructors** (`html.div`, `html.section`, `html.p`, …).
  Attributes are arguments: `html.details(open: true)`. Boolean
  attributes take `true`, not a string.
- **Use `html.elem` for names without a constructor**, for example
  `html.elem("marquee", …)`.
- **End an expression before a full stop in markup.** `#mail.` reads as a field
  access. Write `#mail;.`.

### Adding a page

Write the body in a new file, for example `static/notes.typ`. Then add a
document to `site.typ`:

```typst
#document("notes/index.html", page(title: "notes", path: "/notes/", include "notes.typ"))
```

Add the path to `sitemap` in `site.typ` and link the page from
`index.typ`. Content pages are static only:
the dynamic version runs at `/`, and a content page does not start it.

## Checks CI cannot do

Before a release that changes the look or the build, by hand:

- Run `just build` and open `public/index.html`. The file must contain the
  static version (with the inlined `boot.js` and without `<link data-trunk>`),
  not the Trunk stub. Both builds write into one root and the entry document of
  Trunk also has the name `index.html`.
- Run `just serve` and open `http://localhost:8080/`. The static version loads
  and the console shows `/apex.js`; then the dynamic version replaces it.
  `</>` in its footer goes to `/?static` in the same tab, and the static
  version's link to the dynamic one goes back. Block WebAssembly (`delete window.WebAssembly` in the
  console) and reload: the static version must stay.
- Run `just static` alone. `public/index.html`,
  `404.html`, `sitemap.xml`, `robots.txt`, `llms.txt`, `age.txt`, `pgp.txt`
  and `cv.pdf` must exist, and `grep dynamic-shell public/index.html` must
  match.
- Disable JavaScript and reload. The static version must not change, `/cv`
  must work. There must be no redirect.
- Test touch, keyboard and selection in the dynamic version. Test lichen.
  Open `/?verbose` and check that the console shows no error.
