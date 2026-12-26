# apex

The site at [0xbf.ch](https://0xbf.ch). One URL, one set of content, two
versions.

| Version     | Made with         | Source    |
| ----------- | ----------------- | --------- |
| **static**  | Typst, plain HTML | `static/` |
| **dynamic** | Rust, Ratatui     | `src/`    |

`/` returns the static version. A boot script replaces it with the dynamic
version if the browser can run WebAssembly. `/?static` keeps the static one.

Try it in a terminal:

```sh
ssh -p 2222 0xbf.ch
```

## Develop

Run `nix develop` or use direnv. The flake pins the build tools.

```sh
just serve    # build both versions, serve :8080
just native   # dynamic version in this terminal
just ssh      # dynamic version over SSH (needs APEX_SSH_HOST_KEY)
just fmt      # format sources
just check    # format check, lint, tests, release build and site checks
```

Run `just` for all commands. Use `just lint`, `just test`, or
`just build verify` for a shorter feedback loop.

## Release

Date the release in `CHANGELOG.md`. Set the version in `Cargo.toml` and
`Cargo.lock`. Run `just check`. Commit and push before you tag:

```sh
just release --check
just release
```

The tag starts the image build and the GitHub release. Keel deploys the image.

## Layout

```text
content/    profile, projects, keys, CV
src/        dynamic version: app, ui, lichen, frontends
static/     static version: Typst sources
browser/    HTML shell and boot script of the browser frontend
assets/     Commit Mono, the font of the dynamic version
brand/      the 0xbf mark; every copy is listed in brand/README.md
```

## Documentation

- [docs/architecture.md](docs/architecture.md): layers, rendering, keys, manual checks
- [docs/details.md](docs/details.md): SSH settings, lichen, Polyring
- Deployment: [infra](https://github.com/bfeitknecht/infra), `kubernetes/applications/apex`
