# UniKern threat model

## Assets

- Kernel integrity and availability.
- Module isolation and capability boundaries.
- User data held by system services and compatibility runtimes.
- Release artifacts, manifests, signing and provenance records.
- Audit events that explain security-relevant decisions.
- Agent authority granted through the future MCP service.

## Principals

- Kernel core: trusted computing base for policy decisions.
- Browser or native host adapter: trusted to load the kernel, mediate workers
  and enforce channel identity. This trust is reduced over time, never hidden.
- Control client: may submit terminal commands, request module lifecycle
  changes and subscribe to logs.
- Modules: untrusted until manifest, hash and capability ceiling are
  verified. No module signing mechanism is implemented yet.
- Observer client: may request snapshots and subscribe to events. Protocol v1
  makes its connection read-only by rejecting other messages in the host
  worker. This is not cryptographic authority separation.
- Recovery authority: separate from the observer, signed, and user-confirmed.
- MCP agents: untrusted input sources with per-session capability ceilings.
  Tool output is data, never authority.

## Attackers and failure modes

- A malicious or compromised module trying to read kernel memory, spoof
  another module, exhaust queues, or gain capabilities it was not granted.
- A corrupted or substituted kernel artifact, manifest or module.
- A compromised web server serving altered pages, scripts or WASM.
- A compromised browser or host operating system altering the page that
  performs health checks.
- Malformed commands, manifests, IPC envelopes and observability data.
- Lifecycle races: duplicate reports, cancellation during start, worker
  crashes, queue exhaustion and event-log truncation.
- Prompt injection through MCP tools, files, web content or module output.
- Supply-chain compromise in dependencies, GitHub Actions or release tooling.

## Current controls

- Kernel artifact has no host imports.
- Module capability masks are least privilege and validated against manifests
  by the browser host.
- Lifecycle transitions are validated, duplicate reports are idempotent, and
  host actions are queued in order.
- IPC validates sender registration, recipient, sender capability, kind and
  queue capacity, with denied and dropped counters.
- Command input length is enforced by host and kernel.
- In SharedWorker-capable browsers, `web/kernel-host.js` is the only code
  instantiating WASM. It owns boot, ticking, the kernel action queue, module
  lifecycle and module communication; terminal and observer clients
  communicate through protocol v1.
- The initiating control page creates a dedicated module worker because the
  SharedWorker global scope does not expose the `Worker` constructor. It
  transfers a private `MessagePort` to the host, which mediates all module
  traffic and lifecycle state. The page retains the browser Worker handle.
- The host binds the role supplied in a protocol v1 connect handshake to that
  connection. Observer messages outside snapshot and event subscription are
  rejected, reported to the host console and published to subscribed clients.
- Snapshot data is read from the same WASM instance that receives control
  commands, including module lifecycle state, IPC counters and the sequenced
  event ring.
- Observability invalid values are distinguishable from valid zero values.
- Event sequences expose truncation gaps.
- CI runs formatting, clippy, core unit and property-style tests, ABI contract
  tests, release manifest fixture tests and a browser end-to-end test.
- Releases include a versioned manifest with the source commit, ABI version,
  SHA-256 of the exact `unikern.wasm` bytes, module manifest hashes, web bundle
  contents and build workflow identity.
- GitHub build provenance attests `unikern.wasm`, the web bundle and the
  release manifest. The local manifest verifier detects missing manifests and
  content mismatches; consumers must also verify GitHub provenance to
  authenticate manifest metadata.

## Known gaps

- Same-origin scripts are trusted and there is no client authentication. A
  same-origin script can request the control role; the observer restriction
  prevents mutations only when the client remains connected as observer.
- The observer restriction is protocol enforcement in a mutable web worker,
  not cryptographic separation. A compromised host script or browser can
  bypass it.
- The SharedWorker instance is shared by origin and worker name. If
  SharedWorker is unavailable, the dedicated-worker fallback is per-tab and
  cannot provide cross-tab live state.
- A module worker is tied to the lifetime of its creating control page. A
  disconnect is handled as a module crash; the worker is not independently
  persisted by the SharedWorker.
- The Task Manager in the separate UnicornOS repository has not yet been
  changed to use this protocol, so its existing private-copy behavior may
  remain until that consumer work lands.
- The browser host still mediates IPC sender identity. A compromised host
  page can spoof a module until per-module channels bind identity to the
  channel.
- Release manifests are not signed with an offline Ed25519 project key.
  GitHub provenance depends on GitHub and the configured workflow, and an
  unsigned or unattested artifact must not be treated as verified.
- Worker resource limits are declared and validated, not enforced as quotas.
- Workers retain ordinary web platform powers. Isolation from kernel memory
  is real; a complete sandbox claim is not yet justified.
- No native secure boot, measured boot or TPM attestation exists yet.
- The scheduler is a browser-profile task table. No realtime claim is made.

## Honest security claim

In a SharedWorker-capable browser, the host worker provides one live WASM
instance for connected same-origin clients, mediates module lifecycle and
messages, and enforces observer message restrictions at its protocol
boundary. It does not authenticate clients,
protect the role with cryptography, or prove that the browser, web server or
host operating system is uncompromised. Independently verified GitHub
provenance can establish that the manifest and artifacts were produced by
the attested workflow; it does not provide offline project-key verification.
The dedicated-worker fallback does not provide one cross-tab instance.
