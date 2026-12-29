# apex

GitHub is `origin`. Push there. The knot is a mirror. Run `just release` and `just admin` only on request.

- Read [architecture](docs/architecture.md) for the affected path. Use
  [details](docs/details.md) for SSH settings and Polyring.
- Edit shared copy in `content/`. Typst and `build.rs` both read it.
  Keep the static page usable without JavaScript. Its HTML owns `/`.
- Put navigation in `src/app/`. Use the same layout for drawing and hit
  testing. Keep browser and terminal APIs in `src/frontends/`.
- SSH serves the portfolio only. Keep PTY, input and session limits.
  Never read host keys or commit files from `.private/`.
- Edit brand sources, then run `just generate --brand`. See [brand](brand/README.md).
- Use `nix develop` or direnv. Run `just fmt` then `just check`.
  For browser changes, run the relevant [manual checks](docs/architecture.md#manual-checks).
  Report which browsers you tested.
- Record user-visible changes under `Unreleased` in `CHANGELOG.md`.
