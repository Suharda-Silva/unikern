# UnicornOS Kernel (UniKern)

UniKern is the minimal, secure, browser-hosted kernel for **UnicornOS**.

This repository implements the browser kernel: a Rust/WebAssembly core that boots in a tab, exposes a capability-oriented core, and provides isolated module workers and a terminal for inspecting kernel state.

## Development transparency

This project is **AI-assisted**. A large portion of the code, documentation, tests, and design work is generated with AI tools under human direction and review. We do not claim that the code is entirely hand-written.

AI-assisted does not mean unreviewed. Changes are expected to pass CI, and security-sensitive code requires explicit review before release. The project will document known limitations rather than present generated code as production-ready.

See [CONTRIBUTING.md](CONTRIBUTING.md) for the review and branch policy.

## Status

Phase 2: **Isolated modules and IPC**

- Bootable `no_std` Rust kernel compiled to WebAssembly
- Bump allocator and structured console output
- Cooperative scheduler stub with task table
- Capability table with IPC and module-control rights
- Fixed-size inter-process message queue with deny counters
- Module registry with lifecycle states and crash counts
- Web Worker isolation for the clock module
- Module manifests with declared capabilities and resource limits
- Browser terminal controls for starting and stopping modules
- SHA-256 kernel hash displayed at boot
- GitHub Actions build and tagged release packaging

The read-only Task Manager and full shell live in the separate [UnicornOS repository](https://github.com/Suharda-Silva/unicornos) and arrive in later phases.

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
| `modules` | List module registry and states |
| `start clock` | Start the isolated clock worker |
| `stop clock` | Stop the clock worker |
| `logs` | Show recent module events |
| `mq` | Show IPC counters |
| `about` | Show project information |
| `clear` | Clear the terminal |
| `panic` | Deliberately trap the kernel for testing |

## Module isolation

The clock module runs in its own Web Worker. It cannot read kernel memory or call kernel exports directly. The browser host maps its lifecycle into kernel events and routes control through a pending-action protocol.

This is a real isolation boundary, but Phase 2 is not yet a complete security sandbox. Per-module capability masks, message-rate enforcement, and worker resource quotas are the next hardening pass.

## Layout

```text
kernel/       Rust kernel (no_std)
web/          Browser loader, terminal, workers, and manifests
docs/         ABI and design notes
```

## License

MIT. See [LICENSE](LICENSE).
