# The commands for this repository.

version := `sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1`

# kubectl uses the cluster kubeconfig in the infra repo root, next to this repo.
export KUBECONFIG := justfile_directory() / ".." / "infra" / "kubeconfig"
export CARGO_TARGET_DIR := env("CARGO_TARGET_DIR", justfile_directory() / "target")

# List the commands
default:
    @just --list

# Serve the page and the app with live reload on http://127.0.0.1:8080. --static or --dynamic: only one of them. --native: the app in this terminal. --ssh: the app over SSH on :2222 (README.md).
[arg("dynamic", long, value="yes")]
[arg("native", long, value="yes")]
[arg("port", long)]
[arg("ssh", long, value="yes")]
[arg("static", long, value="yes")]
serve port="8080" static="" dynamic="" native="" ssh="":
    #!/usr/bin/env sh
    set -eu
    if [ -n "{{ native }}" ]; then exec cargo run --release; fi
    if [ -n "{{ ssh }}" ]; then exec cargo run --release --features ssh --bin ssh; fi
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
        just _browser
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

# Build the document root in public/: the page, then the app over it. --image: build the container image. --run: also start it on http://127.0.0.1:8080.
[arg("image", long, value="yes")]
[arg("run", long, value="yes")]
build image="" run="":
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ -z "{{ image + run }}" ]]; then
        mkdir -p public
        typst compile --features html,bundle --format bundle --root . static/site.typ public
        just _browser
        # Keep the Typst index. Trunk's HTML is only a build input.
        for file in dist/*; do case "$file" in *.html) continue ;; esac; cp "$file" public/; done
        exit
    fi
    docker buildx build --load -t apex:dev .
    if [[ -n "{{ run }}" ]]; then
        docker run --rm -p 127.0.0.1:8080:8080 -p 127.0.0.1:2222:2222 \
            -e APEX_SSH_HOST_KEY=/run/secrets/apex_ssh_host_key \
            -v "${PWD}/.private/ssh_host_ed25519_key:/run/secrets/apex_ssh_host_key:ro" \
            apex:dev
    fi

# Remake files that git keeps: --brand (brand/ and the favicon), --polyring (the neighbours in content/polyring.toml)
[arg("brand", long, value="yes")]
[arg("polyring", long, value="yes")]
generate brand="" polyring="":
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ -z "{{ brand + polyring }}" ]]; then echo "generate: choose --brand --polyring"; fi
    if [[ -n "{{ brand }}" ]]; then
        uv run brand/build.py
    fi
    if [[ -n "{{ polyring }}" ]]; then
        just _polyring
    fi

# Format every file (treefmt.toml). --check only reports.
[arg("check", long, value="--ci")]
fmt check="":
    treefmt {{ check }}

# Run the tests
test:
    cargo test --locked
    cargo test --locked --features ssh

# Everything CI runs: format, lint, tests, build, checks of the built site
check: (fmt "--ci") _lint test build _verify

# Remove build output
clean:
    rm -rf dist public target

# Write the next version and date CHANGELOG.md. Review and commit it. Pre-release: --pre rc
[arg("major", long, value="major")]
[arg("minor", long, value="minor")]
[arg("patch", long, value="patch")]
[arg("pre", long)]
bump major="" minor="" patch="" pre="":
    #!/usr/bin/env bash
    set -euo pipefail
    old="{{ version }}"
    new="$(just _next "${old}" "{{ major + minor + patch }}" {{ quote(pre) }})"
    [[ -z "$(git status --porcelain)" ]] || { echo "bump: the working tree is not clean; commit first" >&2; exit 1; }
    sed -i.bak "s/^version = \"${old}\"/version = \"${new}\"/" Cargo.toml
    rm Cargo.toml.bak
    cargo update --workspace --offline --quiet
    awk -v new="${new}" -v date="$(date +%Y-%m-%d)" '{ print } /^## \[Unreleased\]$/ { print ""; print "## [" new "] - " date }' CHANGELOG.md > CHANGELOG.md.new
    mv CHANGELOG.md.new CHANGELOG.md
    echo "bump: ${old} -> ${new}. Review the diff, commit, push, then run just release."

# Tag the version in Cargo.toml and push. CI publishes the image and the GitHub release. --check only validates.
[arg("check", long, value="yes")]
[group("on request")]
release check="":
    #!/usr/bin/env bash
    set -euo pipefail
    version="{{ version }}"
    tag="v${version}"
    stop() { echo "release: $1" >&2; exit 1; }
    if git ls-remote --exit-code --tags origin "refs/tags/${tag}" >/dev/null; then stop "tag ${tag} exists; run just bump"; fi
    grep -Eq "^## \[${version}\] - [0-9]{4}-[0-9]{2}-[0-9]{2}$" CHANGELOG.md || stop "CHANGELOG.md has no dated section ${version}; run just bump"
    notes="$(awk -v v="${version}" '/^## \[/ { if (found) exit; found = (index($0, "## [" v "]") == 1); next } found' CHANGELOG.md)"
    [[ -n "${notes//[[:space:]]/}" ]] || stop "the CHANGELOG.md section ${version} is empty"
    git fetch -q origin
    head="$(git rev-parse HEAD)"
    [[ -z "$(git status --porcelain)" ]] || stop "the working tree is not clean; commit first"
    [[ "${head}" == "$(git rev-parse origin/main)" ]] || stop "HEAD differs from origin/main; push or pull first"
    just check
    [[ -z "$(git status --porcelain)" && "${head}" == "$(git rev-parse HEAD)" ]] || stop "the checkout changed during the checks"
    if [[ -n "{{ check }}" ]]; then echo "release: ${tag} is ready"; exit; fi
    git tag -a --cleanup=whitespace "${tag}" "${head}" -m "Release ${version}" -m "${notes}"
    git push origin "refs/tags/${tag}"
    echo "release: pushed ${tag}; CI publishes the image and the GitHub release"

# Manage the live site: logs
[group("on request")]
[positional-arguments]
admin *command:
    #!/usr/bin/env bash
    set -euo pipefail
    case "${1:-}" in
        logs) exec kubectl -n apex logs deploy/apex -f ;;
        *) echo "admin: logs" ;;
    esac

_browser:
    trunk build --release

_polyring:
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

_lint:
    ruff check brand checks
    cargo clippy --locked --all-targets --features ssh -- -D warnings
    cargo clippy --locked --target wasm32-unknown-unknown -- -D warnings

# Check the assembled site. Run after build.
_verify:
    python3 checks/site.py

# Print the version after `current`. A level ends a pre-release: 0.3.0-rc.1, minor, gives 0.3.0.
[positional-arguments]
_next current level pre="":
    #!/usr/bin/env bash
    set -euo pipefail
    [[ "$1" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)(-([a-z]+)\.([0-9]+))?$ ]] || { echo "version '$1' is not X.Y.Z or X.Y.Z-name.N" >&2; exit 1; }
    major="${BASH_REMATCH[1]}" minor="${BASH_REMATCH[2]}" patch="${BASH_REMATCH[3]}" name="${BASH_REMATCH[5]}" number="${BASH_REMATCH[6]}"
    [[ "$3" =~ ^[a-z]*$ ]] || { echo "--pre takes a name such as rc, alpha or preview" >&2; exit 1; }
    end=""
    if [[ -n "$name" && -z "$3" ]]; then end=yes; fi
    case "$2" in
        major) if [[ -z "$end" || "$minor.$patch" != 0.0 ]]; then major=$((major + 1)); fi; minor=0 patch=0 ;;
        minor) if [[ -z "$end" || "$patch" != 0 ]]; then minor=$((minor + 1)); fi; patch=0 ;;
        patch) if [[ -z "$end" ]]; then patch=$((patch + 1)); fi ;;
        "") [[ -n "$name" && -n "$3" ]] || { echo "choose one: --major, --minor or --patch" >&2; exit 1; } ;;
        *) echo "choose only one: --major, --minor or --patch" >&2; exit 1 ;;
    esac
    if [[ -z "$3" ]]; then echo "$major.$minor.$patch"
    elif [[ -z "$2" && "$name" == "$3" ]]; then echo "$major.$minor.$patch-$3.$((number + 1))"
    else echo "$major.$minor.$patch-$3.1"; fi
