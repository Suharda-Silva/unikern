# UniKern architecture

## Purpose

UniKern is the kernel for UnicornOS, a product and open source operating
system. The browser profile proves the core semantics with a fast iteration
loop. The portable core is designed to move to a simulator, then x86-64 in a
virtual machine, then RISC-V and later ARM without rewriting policy logic.

## Repository boundary

`unikern` owns the portable kernel core, capability and IPC semantics, module
lifecycle, ABI specifications, platform adapters, native ports and kernel
artifacts.

`unicornos` owns the Task Manager observer, recovery experience, shell,
desktop, system services, host bridge policy, compatibility layers, installer
and integrated releases. It consumes pinned UniKern releases and does not copy
kernel source.

## Layers

```text
Applications and compatibility runtimes
System services, desktop, MCP service, Task Manager observer
Host bridge: display, input, storage, network, audio, devices
Module runtime: workers, processes or address spaces
UniKern core: identity, capabilities, lifecycle, IPC, audit primitives
Platform adapter: browser WASM, simulator, x86-64, RISC-V, ARM
Hardware or browser host
```

Current code maps to that direction as follows:

- `core/` is `unikern-core`, the portable policy and state-machine crate.
- `kernel/` is the browser WASM adapter: exports, console, allocator,
  scheduler display table and shell formatting.
- `web/kernel-host.js` is the browser kernel host worker. In SharedWorker
  browsers it owns the one WASM instance, boot, tick loop, host-action queue
  and module lifecycle for its origin and worker name. Because browsers do
  not expose `Worker` construction in the SharedWorker global scope, the
  initiating control client creates each dedicated module worker and transfers
  its private `MessagePort` to the host. The host owns module communication
  and lifecycle state, while the creating page retains the Worker handle.
  `web/app.js` is a protocol v1 control client, and observer clients receive
  snapshots and subscribed events through `web/kernel-protocol.mjs`.
- Where SharedWorker is unavailable, the terminal uses a dedicated-worker
  fallback. That fallback has one kernel per tab and does not claim shared
  live observation across tabs.
- A module worker's browser lifetime is tied to the page that created it. If
  that control page disconnects, the host reports the module as crashed.

## Principles

1. Small trusted core. Everything that can be a service is a service.
2. Capabilities, not ambient authority. Rights are explicit, attenuable and
   revocable. Modules never receive module-control authority by default.
3. Isolation by construction. Modules and drivers run in separate workers,
   processes or address spaces with narrow message interfaces.
4. Pure core, thin adapters. Policy logic is deterministic and
   host-independent. Effects arrive through typed platform interfaces.
5. Explicit effects. Clock, randomness, logging, storage, network and device
   access are capabilities passed to the code that needs them.
6. Specifications before features. ABI, lifecycle, capability, IPC, manifest
   and recovery behaviour are written with invariants and error cases first.
7. Evidence over claims. A feature is done when tests, measurements or proofs
   in CI demonstrate it.
8. One canonical artifact name: `unikern.wasm`.
9. Observation and recovery are separate principals. The v1 host worker
   enforces the observer role by rejecting mutating messages. It does not
   authenticate clients or cryptographically protect roles; same-origin code
   is trusted and can request control. Repair requires a signed recovery
   authority and user confirmation.
10. Compatibility is a matrix with versions and test results, not a slogan.

## Implementation languages

Rust, Zig and Go do the actual kernel and OS implementation work. Rust owns
the kernel core. Zig is suited to small native and freestanding components. Go
is suited to system services, tooling and WASM components, not in-kernel code.

Guest and module languages include Rust, C, C++, Go and Zig through WIT and
Component Model interfaces for WASM guests and a stable C ABI for native
modules. JavaScript, Python, Lua and Java run as sandboxed runtimes.

Blood and similar agent-first languages are studied for ideas, especially
explicit effects, property testing and model checking. They are not project
implementation languages while pre-alpha.

## Roadmap shape

- v0.3.1: correctness, tests and trust baseline.
- v0.3.2: versioned release manifest and GitHub build provenance. An offline
  project signing key and consumer-side provenance verification remain future
  work.
- v0.4.0: single live kernel host worker with terminal and observer channels.
  The separate UnicornOS Task Manager client is not part of this repository
  change.
- v0.5.0: portable core adapters and deterministic simulator.
- Later: real modules and VFS, host bridge and MCP service, desktop, native
  x86-64 boot, RISC-V, ARM, and a defined application compatibility subset.

Windows and Xbox game support is not promised as a blanket feature. Selected
Win32 and DirectX titles may run through a compatibility layer with a public
per-title matrix. Xbox is a separate legal and technical investigation.
