# Architecture

`static/site.typ` builds `/`. `browser/boot.js` upgrades that document in
place. The browser, native terminal and SSH sessions share a Rust app.

## Where to change things

| Change                         | Source                                                                | Check                                                      |
| ------------------------------ | --------------------------------------------------------------------- | ---------------------------------------------------------- |
| Profile, contact, destinations | `content/profile.toml`                                                | Both versions and the top bar                              |
| Projects in display order      | `content/projects.toml`                                               | `summary` in the app, `description` in HTML                |
| Page or 404                    | `static/site.typ`, `static/index.typ`, `static/404.typ` and their CSS | `just serve --static`                                      |
| Commands, focus, hit testing   | `src/app/{input,focus,pointer}.rs`                                    | `src/app/tests.rs`                                         |
| Layout and link ranges         | `src/ui/{nav,portfolio/}`                                             | Wide and narrow screens                                    |
| Browser input and drawing      | `src/frontends/browser/`, `browser/`                                  | [Manual checks](#manual-checks)                            |
| Terminal events                | `src/frontends/native.rs`, `src/frontends/ssh/decoder.rs`             | Native and SSH keys                                        |
| SSH access and session limits  | `src/frontends/ssh/`                                                  | [Settings](details.md#the-ssh-portfolio) and session tests |
| Animation                      | `src/visuals/`                                                        | [Lichen](details.md#lichen) and timing tests               |

Typst reads the TOML directly. `build.rs` generates Rust statics in Cargo's
output directory. Mark a destination in a section with `*label*`. It must
match a `[[link]]` label. The build records which occurrence to link.
`static/site.typ` fills the project list in `static/llms.txt` from the same TOML.

## One document root

`just build` combines Typst output with the non-HTML assets from Trunk.
The Dockerfile copies Typst output last for the same reason: Trunk's HTML
is a build input. `checks/site.py` checks the assembled site.

- `static/site.typ` emits the index, 404, sitemap, icons, public documents,
  `robots.txt` and `llms.txt`. Add pages with `#document` and files with
  `#asset`. Only the index sets `boot: true`.
- `Trunk.toml` keeps asset names stable. The inline boot script needs
  these names before Trunk runs. `sws.toml` makes clients revalidate them
  and rewrites `/cv` to `/cv.pdf`.
- `sws.toml` redirects `/work` to `/#work`, and so on for each navigation
  label. The static page has these ids. `Browser::open_fragment` reads the
  fragment in the dynamic version. `checks/site.py` compares the labels.
- `/?static` skips the upgrade. Without JavaScript or WebAssembly the
  static page remains usable. Otherwise the script loads the module,
  WebAssembly, CSS and font together. It mounts the canvases before Rust
  starts and replaces the static page after startup succeeds.

## Rendering

`App::resize` builds the portfolio layout when the grid size changes.
Scrolling, keyboard focus, hit testing and drawing share the same rows and
link ranges. The footer appears only at the end. Extra rows let the last
section scroll to the top even on tall displays.

The rail replaces the top bar on touch screens, and wherever the bar does not
fit (`nav::bar_fits`). `PortfolioPage::rail` selects the layout. Native scroll
depends only on the touch screen.

`ui::draw` writes to a Ratatui buffer. Native and SSH terminals use
Crossterm. They wrap runs of equally styled cells in OSC 8 hyperlinks
after drawing. The SSH session uses the client's PTY size. Replacing its
terminal on resize avoids querying the server's tty.

### Browser

The frame loop checks the viewport, pixel ratio and colour scheme. Input
marks the grid dirty. Update that flag when adding an input path that
changes the visible state. The renderer skips idle frames.

- `#grid` paints one glyph per cell. The painter measures a solid block
  in device pixels. It inverts colours itself in light mode because WebKit
  can reduce canvas resolution with a CSS filter. The logo keeps its colours.
- `#selectable-text` mirrors the cells behind the canvas. The canvas hides
  the browser selection tint and passes pointer events through. `cursor.js`
  reads the cell dimensions and draws the cursor and selection over the grid.
- `#lichen-pixels` displays the colony directly. The terminal half-block
  renderer does not run while this canvas is visible.

On a touch screen the browser scrolls the document. `#grid` then holds the
whole page, painted once, so a scroll needs no code to stay smooth. iOS runs
page code at 30 fps in Low Power Mode. `#screen` sticks to the top. Its
`#overlay` holds the header with the current heading
(`PortfolioPage::heading_at`), or the help. `#rail` holds the
navigation and the gutter line. Only the text scrolls. `#screen` needs its CSS
background: Safari paints the area behind the clock with it. Safari looks for an
element that sticks to the top over 90% of the width, in
`LocalFrameView::fixedContainerEdges` of WebKit. `Browser::follow` keeps the page
position and `App::scroll_offset` together: a scroll moves the app, and a
command moves the page. `Browser::settle` goes on to a whole row after
`scrollend`. Do not detect the end from the position: iOS reports it late during
a swipe, and a scroll from code then pulls the page back. Do not use CSS scroll snap: iOS then loses the momentum.
Elsewhere the document does not scroll and the app moves by whole rows.

The grid takes its size from `#viewport` (`100lvh`). Do not use `innerWidth`
or `scrollY`: Safari changes them during a pinch. A scroll clears the
selection and the cell cursor. A row has a height of whole CSS pixels on a touch
screen, because Safari rounds scroll positions. The browser handles pinch zoom and panning on touch screens.
Desktop zoom changes the text size and reflows the grid. Cmd or Ctrl with
`0` resets both text size and browser zoom. Reload starts at 16 px.

## Keys

| Keys                         | Portfolio                         |
| ---------------------------- | --------------------------------- |
| `j` `k`, up/down             | Scroll one row                    |
| `d` `u`, PgDn/PgUp           | Scroll half a page                |
| `gg` `G`, Home/End           | Top or bottom                     |
| `h` `l`, left/right, `1`–`6` | Change section                    |
| Tab, Shift-Tab, `n` `N`      | Next or previous link             |
| Enter                        | Activate focus                    |
| `?`, Esc                     | Toggle help, close help or return |
| `q`                          | Quit a terminal session           |

The browser opens links. A terminal shows the destination and opens the
footer documents in place. `</>` opens `/?static`. A logo click returns
to the top. To open lichen, focus the logo and press Enter three times.
Scroll to change pixelation. Use `+` `-` `0` for speed, space to pause,
`r` to reseed and Esc to leave.

## Manual checks

Run `just serve`. Use `http://localhost:8080/?verbose` to inspect startup,
grid size, commands and links.

- Open `/?static`, disable JavaScript, or block WebAssembly. Check that
  the portfolio remains readable. Check `/cv` and an unknown path.
- Resize until the rail replaces the top bar, and back. Check focused and clicked links,
  the footer, help and the return from lichen.
- Change the desktop text size. Reset with Cmd+0 or Ctrl+0. Check the
  cursor and selection in both colour schemes.
- On a phone, select and copy text, swipe, pinch and pan. Check that a
  swipe clears the highlight and a pinch keeps the line breaks.
