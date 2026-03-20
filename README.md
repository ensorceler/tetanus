# tetanus

A fast, lightweight DNS ad-blocker written in Rust. Runs as a local DNS server that intercepts queries, blocks known ad/tracker domains, and forwards everything else to an upstream resolver.

## Features

- Blocks domains using a blocklist (supports hosts file format and plain domain-per-line)
- Forwards non-blocked queries to a configurable upstream DNS (Cloudflare, Google, etc.)
- Live terminal dashboard (`tetanus status`) showing query stats, recent queries, top queried/blocked domains
- Structured logging to a rolling log file via `tracing`
- IPC between server and TUI over a Unix domain socket
- Zero-copy UDP forwarding with per-query async tasks

## Architecture

```
Client (e.g. your OS resolver)
        │  UDP query
        ▼
  tetanus serve          ← listens on LOCAL_HOST:LOCAL_PORT
        │
        ├─ blocked? ──► send NXDOMAIN back to client
        │
        └─ not blocked? ──► forward to REMOTE_ADDRESS ──► send response back
        │
        └─ IPC server (Unix socket) ──► tetanus status (TUI)
```

## Getting Started

### Prerequisites

- Rust (stable) — install via [rustup](https://rustup.rs)
- A blocklist file (see below)

### Build

```bash
cargo build --release
```

The binary will be at `target/release/tetanus`.

### Configuration

Copy `.env.example` to `.env` and edit as needed:

```bash
cp .env.example .env
```

```env
LOCAL_HOST="0.0.0.0"   # interface to listen on
LOCAL_PORT=5300         # port (use 5300+ to avoid needing root; or 53 with sudo)
REMOTE_ADDRESS="1.1.1.1:53"  # upstream resolver
UDS_PATH="/tmp/tetanus.sock" # IPC socket path
```

> To use port 53 (standard DNS), run with `sudo` or grant the binary the `CAP_NET_BIND_SERVICE` capability on Linux.

### Blocklist

Place a `blocklist.txt` in the working directory. Two formats are supported:

**Hosts file format** (e.g. from [StevenBlack/hosts](https://github.com/StevenBlack/hosts)):
```
0.0.0.0 ads.example.com
0.0.0.0 tracker.example.com
```

**Plain domain list**:
```
ads.example.com
tracker.example.com
```

Comments (`#`) and empty lines are ignored.

A good starting blocklist: https://github.com/StevenBlack/hosts

### Run

Start the DNS server:
```bash
./target/release/tetanus serve
```

In another terminal, open the live dashboard:
```bash
./target/release/tetanus status
```

### Point your system at tetanus

Set your system's DNS resolver to `127.0.0.1` (port 5300 if not using 53). On macOS:

```
System Settings → Network → DNS → add 127.0.0.1
```

If using a custom port (e.g. 5300), you can test with:
```bash
dig @127.0.0.1 -p 5300 example.com
```

## TUI Controls

| Key       | Action |
|-----------|--------|
| `q`       | Quit   |
| `Ctrl+C`  | Quit   |

## Logs

Logs are written to `logs/tetanus.log.<date>`. Set the `RUST_LOG` environment variable to control log level:

```bash
RUST_LOG=debug ./target/release/tetanus serve
```

---

## Roadmap / TODO

- [ ] Make blocklist path configurable via `.env`
- [ ] Support multiple upstream resolvers with fallback
- [ ] DNS-over-HTTPS (DoH) upstream support
- [ ] DNS-over-TLS (DoT) upstream support
- [ ] Graceful shutdown (`Ctrl+C` removes socket file cleanly)
- [ ] Wildcard/subdomain blocking (e.g. block `*.ads.example.com`)
- [ ] Blocklist auto-reload without restart (via `SIGHUP` or inotify)
- [ ] Configurable blocklist URL — download and refresh on startup
- [ ] Allow-list support (whitelist domains that bypass the blocklist)
- [ ] Per-client stats (track which IP is making which queries)
- [ ] TTL-based in-memory response cache to reduce upstream load
- [ ] Prometheus metrics endpoint
- [ ] Systemd service unit file for running as a daemon

## License

MIT
