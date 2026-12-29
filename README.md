# UnicornOS Kernel (UniKern)

UniKern is the minimal, secure, browser-hosted kernel for **UnicornOS**.

This repository implements the first browser milestone: a Rust/WebAssembly kernel that boots in a tab, exposes a small syscall-oriented core, and provides a terminal for inspecting kernel state.

## Status

Phase 1: **Browser boot and kernel core**

- Bootable `no_std` Rust kernel compiled to WebAssembly
- Bump allocator and structured console output
- Cooperative scheduler stub with task table
- Capability table
- Fixed-size inter-process message queue
- Browser terminal with built-in commands
- SHA-256 kernel hash displayed at boot
- GitHub Actions build for `wasm32-unknown-unknown`

The read-only Task Manager, module isolation, and full shell live in the separate UnicornOS repository and arrive in later phases.

## Build

Prerequisites: Rust, `cargo`, and the `wasm32-unknown-unknown` target.

```bash
rustup target add wasm32-unknown-unknown
./scripts/build.sh
```

Then serve the `web` directory:

```bash
python3 -m http.server 8080 --directory web
```

Open <http://localhost:8080>.

## Terminal commands

| Command | Purpose |
|---|---|
| `help` | List available commands |
| `version` | Show kernel and ABI versions |
| `uptime` | Show seconds since boot |
| `mem` | Show heap usage |
| `caps` | Show capability mask |
| `ps` | Show scheduler task table |
| `mq` | Show message queue counters |
| `about` | Show project information |
| `clear` | Clear the terminal |
| `panic` | Deliberately trap the kernel for testing |

## Layout

```text
kernel/       Rust kernel (no_std)
web/          Browser loader and terminal
scripts/      Build helpers
docs/         ABI and design notes
```

## Design principles

- Keep the trusted core small.
- Isolate modules and communicate through explicit messages.
- Deny by default; grant capabilities explicitly.
- Make health and boot state observable.
- Keep browser-specific code behind a host abstraction layer.

## License

MIT. See [LICENSE](LICENSE).
