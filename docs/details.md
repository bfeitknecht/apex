# Details

## Polyring

The footer carries the Polyring webring (`<< o >>`: previous, hub, next; `<o>` when narrow) in the
dynamic version (every frontend) and the static one. The ring has no redirect service, so
`content/polyring.toml` holds the two neighbours. Refresh them with
`just generate --polyring` (it reads the ring's own `embed.js`) and release.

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
with-env {APEX_SSH_HOST_KEY: ($nu.home-path | path join .config apex ssh_host_ed25519_key)} { just serve --ssh }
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

## Lichen

Focus the logo with Tab. Press Enter three times. See [keys](architecture.md#keys).
`src/visuals/lichen.rs` updates the colony. Terminals draw two pixels per
cell with half blocks. The browser draws a separate canvas. Both use the
brightest cell in each block so a single spore stays visible when zoomed out.
