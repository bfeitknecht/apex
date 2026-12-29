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
just serve                 # both versions with live reload, http://127.0.0.1:8080
just serve --native        # dynamic version in this terminal
just serve --ssh           # dynamic version over SSH (needs APEX_SSH_HOST_KEY)
just build                 # the document root in public/ (--image: the container image)
just generate --brand      # brand/ and the favicon (--polyring: the webring neighbours)
just fmt                   # format every file
just check                 # everything CI runs
```

Run `just` for all commands. `just serve --static` or `--dynamic` serves only one version.

## Release

Write the changes below `Unreleased` in `CHANGELOG.md`. Then:

```sh
just bump --patch      # write the version, date the changelog; or --minor, --major
# review the diff, commit, push
just release --check   # validate only
just release           # tag and push
```

The tag starts the image build and the GitHub release. Keel deploys the image.
`just bump --minor --pre rc` makes a pre-release. It does not move `latest`, so
Keel does not deploy it.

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

## License

[MIT](LICENSE).
