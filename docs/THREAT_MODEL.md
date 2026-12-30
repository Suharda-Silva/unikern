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
- Terminal principal: may request lifecycle changes and diagnostics.
- Modules: untrusted until manifest, hash, signature and capability ceiling
  are verified. Each module receives least-privilege rights.
- Task Manager observer: read-only. It must not hold lifecycle, command or
  memory-write authority.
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
- Observability invalid values are distinguishable from valid zero values.
- Event sequences expose truncation gaps.
- CI runs formatting, clippy, core unit and property-style tests, ABI contract
  tests and a browser end-to-end test.
- Releases include SHA-256 checksums and GitHub build provenance attestation.

## Known gaps

- The browser host mediates IPC sender identity. A compromised host page can
  spoof a module until per-module channels bind identity to the channel.
- The Task Manager currently inspects a private kernel copy, not the live
  terminal kernel.
- Release manifests are not yet signed by a project key. GitHub provenance
  is the first step, not the final trust story.
- Worker resource limits are declared and validated, not enforced as quotas.
- Workers retain ordinary web platform powers. Isolation from kernel memory
  is real; a complete sandbox claim is not yet justified.
- No native secure boot, measured boot or TPM attestation exists yet.
- The scheduler is a browser-profile task table. No realtime claim is made.

## Honest security claim

Today UniKern can detect corrupted or unexpected artifacts, enforce the
documented capability and lifecycle rules inside its own state machine, and
report policy violations with sequenced events. It cannot prove that the
browser, web server or host operating system is uncompromised. Any stronger
claim requires signed releases, live observation, per-module channels and, on
native hardware, secure and measured boot.
