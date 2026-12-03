# Details

From the former README.

## Static and dynamic

`https://0xbf.ch/?static` shows the static version in any browser: the boot
script skips the dynamic one. The dynamic version's footer links to it
(`</>`), and the static version's footer links back. Locally,
`just serve --static` builds `static/` and serves only the static version on
`:8080`.

## Polyring

The footer carries the Polyring webring (`<< o >>`: previous, hub, next; `<o>` when narrow) in the
dynamic version (every frontend) and the static one. The ring has no redirect service, so
`content/polyring.toml` holds the two neighbours. Refresh them with
`just polyring` (it reads the ring's own `embed.js`) and release.

## The SSH portfolio

`ssh -p 2222 0xbf.ch` shows the same interface as the terminal. It needs no
account: apex-ssh accepts any username and asks for no password and no client
key. Port `2222` is the sshmux (infra): it sends every
username without a route of its own to apex. It runs the portfolio
only: no shell, no commands, no SFTP and no forwarding. It needs a PTY. It
allows 32 sessions, it times out after 15 idle minutes and it limits the
terminal to 20–240 × 8–120 cells.

```sh
ssh-keygen -t ed25519 -N '' -f ~/.config/apex/ssh_host_ed25519_key   # once
APEX_SSH_HOST_KEY="$HOME/.config/apex/ssh_host_ed25519_key" just ssh
ssh -p 2222 localhost                                              # another terminal
```

The server prints the SHA-256 fingerprint of its host key at startup. Check the
fingerprint out of band before you trust the host. The deployment (two pods,
Traefik routes, Gatus checks and the host-key Secret) is in the `infra`
repository.

| Variable                   | Default        | Meaning                                          |
| -------------------------- | -------------- | ------------------------------------------------ |
| `APEX_SSH_LISTEN`          | `0.0.0.0:2222` | bind address (the cluster routes WAN 2222 to it) |
| `APEX_SSH_HOST_KEY`        | — (required)   | private host key                                 |
| `APEX_SSH_PUBLIC`          | `1`            | accept any username                              |
| `APEX_SSH_USER`            | `apex`         | the only username in key-only mode               |
| `APEX_SSH_AUTHORIZED_KEYS` | —              | allowlist file; `APEX_SSH_PUBLIC=0` for key-only |

If you set an allowlist and do not select a mode, the server does not start.
This behaviour prevents an accidental public service.

## Navigation

- `j`/`k`, arrow keys, wheel and swipe scroll by one line. `gg`/`G` and
  Home/End jump to the top or to the bottom.
- `h`/`l` and `1`–`3` select about, projects or contact. Tab and `n`/`N` move to
  the next or previous link.
- Enter opens the focused link. A terminal shows the destination next to the
  link. `?` opens the help, Esc closes it and `q` quits.
- Hidden visuals: press `^@` three times, or press Tab and Enter three times on
  the logo. Then use `h`/`l` to choose unicode, lichen, fractal or crash.
- In lichen, space pauses the run, `-`/`+` set the interval, `0` resets it and
  scrolling changes the pixelation. In fractal, `h/j/k/l` pan, `+`/`-` zoom and
  `r` resets the camera. Crash takes the speed keys of lichen (space, `-`/`+`,
  `0`), and `r` starts the sweep again. The full table is
  in `docs/architecture.md`.

## Lichen and the Unicode visual

The lichen colony is a differential-growth simulation. Terminals draw it with
half-blocks. The browser draws it with pooled pixels. The browser sizes its
cells from the viewport, so zooming does not run the simulation again. The
output is an approximation: single pixels can differ from the original. It does
not use sixel.

The Unicode visual picks a code point from the bundled font cmaps and shows its
Unicode 17 name, block, font and position. The cmaps hold 106,701 candidates.
The build drops control, formatting, whitespace, combining, private-use and
unassigned characters. 79,761 candidates have outline fonts. GNU Unifont covers
the rest, so some glyphs look pixelated. The visual does not show every Unicode
glyph: some assigned characters have no font coverage and others need contextual
shaping. The font licences are in `assets/`.

To rebuild the catalogue you need `fontTools` and the Unicode 17
`UnicodeData.txt`:

```sh
just unicode /path/to/UnicodeData.txt
```

The command rewrites `assets/{unifont,noto}-cmap.bin`.
`src/visuals/unicode.rs` embeds both files at compile time. The BabelStoneHan
TTF (52 MB) is only an input for that command. The browser loads the 7 MB WOFF2
file.
