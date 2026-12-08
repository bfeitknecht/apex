# apex

The site at [0xbf.ch](https://0xbf.ch). One URL, one set of content, two
versions.

| Version     | Made with         | Source    |
| ----------- | ----------------- | --------- |
| **static**  | Typst, plain HTML | `static/` |
| **dynamic** | Rust, Ratatui     | `src/`    |

```mermaid
flowchart LR
  content[content/] --> static[static: Typst]
  content --> app[dynamic: App and UI]
  app --> wasm[browser: WebAssembly]
  app --> ssh[ssh: apex-ssh]
  app --> native[native: your terminal]
  static --> doc[one document at /]
  doc -->|WebAssembly available| wasm
```

`/` returns the static version. A boot script replaces it with the dynamic
version if the browser can run WebAssembly. `/?static` keeps the static one.

Try it in a terminal:

```sh
ssh -p 2222 0xbf.ch
```

## Develop

```sh
just serve    # build both versions, serve :8080 (needs Docker)
just native   # dynamic version in this terminal
just ssh      # dynamic version over SSH (needs APEX_SSH_HOST_KEY)
just check    # lints, tests, wasm32 build
```

You need stable Rust with `wasm32-unknown-unknown`, `trunk`, Typst 0.15.1 or
later, `just` and `python3`.

## Release

Add a section to `CHANGELOG.md`. Set the version in `Cargo.toml`. Then:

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
