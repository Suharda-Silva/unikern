# UnicornOS Kernel (UniKern)

UniKern is the minimal, capability-secured kernel for **UnicornOS**, a product
and open source operating system project. The current profile is
browser-hosted: a Rust core compiled to WebAssembly, a terminal, isolated
module workers and a read-only observability ABI. The long-term direction is
a portable core with x86-64 in a virtual machine first, then RISC-V and later
ARM, as a credible alternative to Linux and Windows/NT.

That ambition is stated plainly, and so is the current state. This is a
working browser kernel slice with tests, not yet a general-purpose operating
system, not yet native, and not yet a defensible security boundary against a
compromised browser or host.

## Development transparency

This project is **AI-assisted**. A large portion of the code, documentation,
tests and design work is generated with AI tools under human direction and
review. We do not claim that the code is entirely hand-written.

AI-assisted does not mean unreviewed. Changes must pass formatting, clippy,
core tests, ABI contract tests and a browser end-to-end test. Security
sensitive code requires explicit review, and known limitations are documented
rather than presented as production-ready.

See [CONTRIBUTING.md](CONTRIBUTING.md) for the review and branch policy and
[SECURITY.md](SECURITY.md) for vulnerability reporting.

## Status: v0.3.2, ABI 4

UniKern 0.3.2, ABI 4:

- Portable `unikern-core` crate for capabilities, module lifecycle and IPC,
  separated from the browser adapter.
- Bootable `no_std` Rust kernel compiled to WebAssembly.
- Bump allocator, bounded console buffers and explicit input limits.
- Capability masks with least-privilege module rights. No module holds
  module-control authority.
- Module registry with validated lifecycle transitions, cancellation,
  crash counters and a sequenced event ring.
- Bounded host action queue, so lifecycle requests are not overwritten.
- Web Worker isolation for the clock module, with manifest validation.
- Host-mediated IPC with sender, recipient, capability and kind validation,
  per-recipient delivery and explicit queue-full behaviour.
- Read-only observability exports with unambiguous invalid-value behaviour.
- Versioned release manifests recording the source commit, ABI, artifact and
  module manifest hashes, web bundle contents and build workflow identity.
- GitHub build provenance attestations for the kernel artifact, web bundle and
  release manifest. The manifest checks file consistency, while provenance
  verification remains necessary to authenticate its metadata.
- The release manifest is not signed with a project key, and missing or
  unattested artifacts are not verified.

The read-only Task Manager lives in the separate
[UnicornOS repository](https://github.com/Suharda-Silva/unicornos). It
currently inspects a private kernel copy. Live observation of the terminal
kernel arrives with the single kernel host worker milestone.

## Known limitations

- The browser host is trusted to mediate lifecycle and IPC sender identity.
  Per-module channels will bind identity to the channel.
- Workers cannot read kernel memory, but a worker still has ordinary web
  platform powers. Manifest resource limits are validated, not yet enforced
  as quotas.
- The scheduler is a browser-profile task table, not a native scheduler.
  Browser timing is soft and best effort, not realtime.
- The `vfs` registry entry is reserved and not startable. There is no file
  system yet.
- There are no native x86-64, RISC-V or ARM ports yet, no drivers, no desktop
  and no Windows or Linux application compatibility yet.

## Build and test

Prerequisites: Rust with the pinned toolchain in `rust-toolchain.toml`, and
Node.js for ABI and browser tests.

```bash
./scripts/build.sh
python3 -m http.server 8080 --directory web
```

Open <http://localhost:8080>. The canonical artifact name is
`unikern.wasm`. The loader temporarily accepts `UniKern.wasm` and
`kernel.wasm` from older downloads and warns in the browser console. That
fallback will be removed in v0.4.0.

Run the verification suite:

```bash
cargo fmt --all -- --check
cargo test -p unikern-core --locked
cargo clippy -p unikern-core --all-targets --locked -- -D warnings
cargo clippy -p unikern --target wasm32-unknown-unknown --lib --locked -- -D warnings
cargo build -p unikern --target wasm32-unknown-unknown --release --locked
node --test tests/abi-contract.test.mjs
node --test tests/release-manifest.test.mjs
cp target/wasm32-unknown-unknown/release/unikern.wasm web/unikern.wasm
node tests/browser-e2e.mjs
```

The browser test uses Chrome or Chromium from `CHROME_BIN` or the system
path. In CI it is required and fails if no browser is available.

## Terminal commands

| Command | Purpose |
|---|---|
| `help` | List available commands |
| `version` | Show kernel and ABI versions |
| `uptime` | Show seconds since boot |
| `mem` | Show heap usage |
| `caps` | Show the host and terminal capability mask |
| `ps` | Show scheduler task table |
| `modules` | List module registry, states, masks and startable flags |
| `start clock` | Start the isolated clock worker |
| `stop clock` | Stop or cancel the clock worker |
| `logs` | Show recent sequenced module events |
| `mq` | Show IPC counters and queue depth |
| `about` | Show project information |
| `clear` | Clear the terminal |
| `panic` | Deliberately trap the kernel for testing |

## Layout

```text
core/         Portable kernel core: capabilities, lifecycle, IPC
kernel/       Browser WASM adapter, console, allocator, shell
web/          Browser loader, terminal, workers and manifests
docs/         ABI, architecture, threat model and decisions
tests/        ABI contract and browser end-to-end tests
```

## Documentation

- [Browser ABI v4](docs/ABI.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Threat model](docs/THREAT_MODEL.md)
- [Verification strategy](docs/VERIFICATION.md)
- [Architecture decisions](docs/decisions/README.md)

## License

MIT. See [LICENSE](LICENSE).
