# brand

Edit `mark.typ`, `wallpaper.typ` or `palette.json`. Run `just brand` to rebuild the assets.

The mark has one form for every theme: black shape, white `^`, white box, black
`@`. Never invert it, and never color it with theme variables (owner,
2026-12-26). The wallpaper keeps its light and dark versions.

| File                                                | What                                                                                                                                                                                                       |
| --------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `mark.typ`                                          | the mark: `^@` on a shape, a 32pt page. `--input shape=circle\|square\|rounded`                                                                                                                            |
| `wallpaper.typ`                                     | the NULL wallpaper: `^@` on a terminal grid, the menu bar row left empty. Inputs `variant`, `width`, `height`, `band`, `pad`, `cell`, `line` (defaults: MacBook Pro 14", Ghostty grid of CommitMono 12 pt) |
| `palette.json`                                      | the palette, light and dark, as `oklch` and hex                                                                                                                                                            |
| `build.py`                                          | renders the rest (`just brand` = `uv run brand/build.py`, needs `typst`)                                                                                                                                   |
| `mark.svg`                                          | round: logos and avatars                                                                                                                                                                                   |
| `mark-rounded.svg`                                  | rounded square: every favicon and app icon                                                                                                                                                                 |
| `mark-square.svg`                                   | square: where the host rounds or crops the corners itself                                                                                                                                                  |
| `png/mark[-rounded\|-square]-<px>.png`              | 16, 32, 48, 64, 128, 180 (Apple touch), 192, 256, 512, 1024 px, transparent corners                                                                                                                        |
| `png/wallpaper-dark.png`, `png/wallpaper-light.png` | 3024 x 1964 wallpapers; omni sets them on anti                                                                                                                                                             |
| `favicon.ico`                                       | 16, 32, 48, 64 px, rounded                                                                                                                                                                                 |
| `palette.css`                                       | the palette as `light-dark()` custom properties                                                                                                                                                            |

`just brand` also builds `assets/CommitMono-400-Regular.woff2` from the OTF. It adds
`↗` (U+2197), which Commit Mono does not have: its `→`, turned by 45 degrees.

`just brand` also writes what 0xbf.ch serves: `static/assets/favicon.{svg,ico}` and
`apple-touch-icon.png` (rounded), and `static/assets/mark.svg` (round).

## Palette

One grey scale, `oklch(L 0 0)`, no hue.

| Role      | Light                      | Dark                       | Use                   |
| --------- | -------------------------- | -------------------------- | --------------------- |
| `bg`      | `oklch(96% 0 0)` `#f2f2f2` | `oklch(17% 0 0)` `#0f0f0f` | page                  |
| `fg`      | `oklch(21% 0 0)` `#181818` | `oklch(95% 0 0)` `#eeeeee` | text                  |
| `muted`   | `oklch(47% 0 0)` `#5b5b5b` | `oklch(70% 0 0)` `#9e9e9e` | secondary text, rules |
| `surface` | `oklch(92% 0 0)` `#e4e4e4` | `oklch(27% 0 0)` `#262626` | raised blocks, code   |

The blog (thyme's default theme), the gallery and the
authentik brand CSS use these values. The static site uses `static/site.css`.
The dynamic site uses the terminal palette in `src/ui/theme.rs`.

## Copies elsewhere

These are copies, not links. After a change, copy again:

| Where           | What                                                                                                                                               | How                                                                                    |
| --------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| authentik       | logo, favicon                                                                                                                                      | none needed: it loads `https://0xbf.ch/assets/mark.svg` and `favicon.svg`              |
| glob            | `assets/favicon.svg`, `favicon.ico`, `apple-touch-icon.png`                                                                                        | copy `mark-rounded.svg`, `favicon.ico`, `png/mark-rounded-180.png`                     |
| exhib           | `static/favicon.svg`, `favicon.ico`, `apple-touch-icon.png`                                                                                        | same as glob                                                                           |
| infra Jellyfin  | `jellyfin-branding/branding.xml` (login logo, round)                                                                                               | base64 of `mark.svg` in a CSS `data:` URL                                              |
| infra Jellyfin  | `jellyfin-branding/favicon.svg`, `favicon.ico`; `jellyfin-branding-png.yaml`: `apple-touch-icon.png`, `icon-192.png`, `icon-512.png` (all rounded) | copy `mark-rounded.svg`, `favicon.ico`; base64 of `png/mark-rounded-{180,192,512}.png` |
| infra Immich    | `immich/branding/` and `immich-branding-png.yaml` (same files)                                                                                     | same as Jellyfin                                                                       |
| infra copyparty | favicon                                                                                                                                            | none needed: it loads `https://0xbf.ch/assets/favicon.svg`                             |
| infra docs site | `docs/web/mark.svg` (round), `docs/web/favicon.svg` (rounded)                                                                                      | copy `mark.svg`, `mark-rounded.svg`                                                    |
