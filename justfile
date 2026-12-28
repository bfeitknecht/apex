set shell := ["sh", "-cu"]

export CARGO_TARGET_DIR := env("CARGO_TARGET_DIR", justfile_directory() / "target")

# List the recipes
default:
    @just --list

# Format sources. Use --check to report differences.
[positional-arguments]
fmt *flags:
    @if [ "$#" -eq 1 ] && [ "$1" = "--check" ]; then treefmt --ci; else treefmt "$@"; fi

# Refresh the Polyring neighbours in content/polyring.toml from the ring's embed script.
polyring:
    #!/usr/bin/env python3
    import re, urllib.request, pathlib
    js = urllib.request.urlopen("https://polyring.ch/embed.js").read().decode()
    urls = re.findall(r'url:"([^"]+)"', js)
    me = next(i for i, u in enumerate(urls) if u.rstrip("/") == "https://0xbf.ch")
    path = pathlib.Path("content/polyring.toml")
    text = path.read_text()
    text = re.sub(r'^previous = ".*"$', f'previous = "{urls[me - 1]}"', text, flags=re.M)
    text = re.sub(r'^next = ".*"$', f'next = "{urls[(me + 1) % len(urls)]}"', text, flags=re.M)
    path.write_text(text)
    print(f"previous {urls[me - 1]}, next {urls[(me + 1) % len(urls)]} ({len(urls)} members)")

# Run all checks, including the document root served to visitors.
check: (fmt "--check") lint test build verify

lint:
    ruff check brand checks
    cargo clippy --locked --all-targets --features ssh -- -D warnings
    cargo clippy --locked --target wasm32-unknown-unknown -- -D warnings

test:
    cargo test --locked
    cargo test --locked --features ssh

# Check the assembled site. Run after build.
verify:
    python3 checks/site.py

# The dynamic version in this terminal (native frontend).
native *args:
    cargo run --release -- {{ args }}

# The dynamic version over SSH on 0.0.0.0:2222. It needs APEX_SSH_HOST_KEY (see README.md).
ssh:
    cargo run --release --features ssh --bin ssh

# Build the static version and its plain files into ./public, the document root.
static:
    mkdir -p public
    typst compile --features html,bundle --format bundle --root . static/site.typ public

# Build the browser frontend of the dynamic version into ./dist (`--release` for production).
browser *args:
    trunk build {{ args }}

# Build the document root: the static version, then the browser frontend over it.
build: static _assets

# Keep the Typst index. Trunk's HTML is only a build input.
_assets: (browser "--release")
    for file in dist/*; do case "$file" in *.html) continue ;; esac; cp "$file" public/; done

# Render brand/ (mark SVGs and PNGs, favicon.ico, palette.css) and copy the favicon into static/assets.
brand:
    uv run brand/build.py

# Serve the site with live reload and the shipped sws.toml on http://127.0.0.1:8080: the page and the app. `--static`: only the page. `--dynamic`: the app, over a page that stays as it is.
[arg("dynamic", long, value="yes")]
[arg("port", long)]
[arg("static", long, value="yes")]
serve port="8080" static="" dynamic="":
    #!/usr/bin/env sh
    set -eu
    if [ -n "{{ static }}" ] && [ -n "{{ dynamic }}" ]; then echo "Use --static or --dynamic. Without a flag you get both." >&2; exit 1; fi
    root=target/preview
    rm -rf "$root"
    mkdir -p "$root"
    typst compile --features html,bundle --format bundle --input reload=yes --root . static/site.typ "$root"
    pids=
    # sh runs the watchers with SIGINT ignored: stop them on the way out.
    trap 'kill $pids 2>/dev/null' EXIT
    trap 'exit 130' INT TERM
    if [ -z "{{ dynamic }}" ]; then
        typst watch --features html,bundle --format bundle --no-serve --input reload=yes \
            --root . static/site.typ "$root" &
        pids="$!"
    fi
    if [ -z "{{ static }}" ]; then
        just browser --release
        copy() { for file in dist/*; do case "$file" in *.html) ;; *) cp "$file" "$root/" ;; esac; done; }
        copy
        trunk watch --release -w src -w browser -w content -w assets -w build.rs -w Cargo.toml &
        pids="$pids $!"
        # Trunk writes to dist: copy each new build over the page.
        while sleep 1; do
            if [ dist/apex_bg.wasm -nt "$root/apex_bg.wasm" ]; then copy; fi
        done &
        pids="$pids $!"
    fi
    echo "serving on http://127.0.0.1:{{ port }}/"
    SERVER_HOST=127.0.0.1 SERVER_PORT={{ quote(port) }} SERVER_ROOT="$root" \
        SERVER_ERROR_PAGE_404="$root/404.html" SERVER_CONFIG_FILE=sws.toml \
        SERVER_CACHE_CONTROL_HEADERS=false SERVER_LOG_LEVEL=warn \
        static-web-server

# Build the container image. `--run` also starts it on :8080 and :2222.
image *args:
    #!/usr/bin/env sh
    set -eu
    docker build -t ghcr.io/bfeitknecht/apex:dev .
    case " {{ args }} " in
        *" --run "*)
            docker run --rm -p 127.0.0.1:8080:8080 -p 127.0.0.1:2222:2222 \
                -e APEX_SSH_HOST_KEY=/run/secrets/apex_ssh_host_key \
                -v "${PWD}/.private/ssh_host_ed25519_key:/run/secrets/apex_ssh_host_key:ro" \
                ghcr.io/bfeitknecht/apex:dev
            ;;
    esac

# Cut a release: `just release v0.1.0`, `just release v0.1.0 --check`, `just release --notes`
release *args:
    #!/usr/bin/env python3
    import pathlib, re, subprocess, sys, tomllib

    version = tomllib.loads(pathlib.Path("Cargo.toml").read_text())["package"]["version"]
    changelog = pathlib.Path("CHANGELOG.md").read_text()

    flags = [a for a in "{{ args }}".split() if a.startswith("--")]
    positional = [a for a in "{{ args }}".split() if not a.startswith("--")]
    unknown = [f for f in flags if f not in ("--check", "--notes")]
    if unknown:
        sys.exit(f"release: unknown flag {unknown[0]} (expected --check or --notes)")
    if len(flags) > 1:
        sys.exit(f"release: --check and --notes are mutually exclusive (got {flags})")
    if len(positional) > 1:
        sys.exit(f"release: expected at most one argument (the tag), got {positional}")
    # The tag comes from Cargo.toml. An explicit tag is optional and must match.
    tag = positional[0] if positional else f"v{version}"

    # The release notes are this section of CHANGELOG.md. `--notes` prints them
    # for the GitHub release, and the tag carries them.
    match = re.search(
        rf"^## \[{re.escape(version)}\][^\n]*\n(.*?)(?=^## \[|^\[[^\]]+\]:|\Z)",
        changelog,
        re.M | re.S,
    )
    notes = match.group(1).strip() if match else ""

    if "--notes" in flags:
        if not notes:
            sys.exit(f"CHANGELOG.md has no '## [{version}]' section to publish")
        print(notes)
        sys.exit(0)

    problems = []
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        problems.append(f"Cargo.toml version {version!r} is not plain X.Y.Z")
    if tag != f"v{version}":
        problems.append(
            f"tag {tag!r} does not match the Cargo.toml version (want 'v{version}')"
        )
    if not re.search(rf"^## \[{re.escape(version)}\] - \d\d\d\d-\d\d-\d\d", changelog, re.M):
        problems.append(f"CHANGELOG.md needs a dated '## [{version}] - YYYY-MM-DD' section")
    elif not notes:
        problems.append(f"'## [{version}]' in CHANGELOG.md is empty")
    if "--check" not in flags:
        if subprocess.run(["git", "check-ref-format", f"refs/tags/{tag}"], capture_output=True).returncode:
            problems.append(f"{tag!r} is not a valid git tag")
        elif not subprocess.run(["git", "rev-parse", "-q", "--verify", f"refs/tags/{tag}"], capture_output=True).returncode:
            problems.append(f"tag {tag} already exists")
        if subprocess.run(["git", "remote", "get-url", "origin"], capture_output=True).returncode:
            problems.append("no 'origin' remote configured")
        if subprocess.run(["git", "status", "--porcelain"], capture_output=True, text=True).stdout.strip():
            problems.append("the working tree is not clean; commit first")

        branch = subprocess.run(
            ["git", "rev-parse", "--abbrev-ref", "HEAD"], capture_output=True, text=True,
        ).stdout.strip()
        head = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
        remote = subprocess.run(
            ["git", "rev-parse", f"origin/{branch}"], capture_output=True, text=True,
        )
        if remote.returncode:
            problems.append(f"origin has no branch {branch!r}; push it first")
        elif remote.stdout.strip() != head:
            problems.append(f"HEAD is not what origin has for {branch!r}; push or pull first")

    for problem in problems:
        print(f"error: {problem}", file=sys.stderr)
    if problems:
        sys.exit(1)
    if "--check" in flags:
        print(f"{tag} is ready: Cargo.toml, CHANGELOG.md and the tree agree")
        sys.exit(0)

    subprocess.run(["just", "check"], check=True)

    subprocess.run(["git", "tag", "-a", tag, "-m", notes or tag], check=True)
    subprocess.run(["git", "push", "origin", tag], check=True)
    print(f"pushed {tag}; the workflows build the image and publish the release")
