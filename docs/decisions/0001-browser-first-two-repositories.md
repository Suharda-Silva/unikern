# ADR 0001: Browser first and two repositories

Date: 30 December 2026
Status: accepted

## Decision

UnicornOS starts with a browser-hosted WASM kernel profile, split into two
repositories: `unikern` for the kernel and `unicornos` for the system layer.

The portable kernel core is separated from platform adapters. Browser is the
first adapter, followed by a simulator, x86-64 in a virtual machine, RISC-V
and later ARM.

## Reasons

- Browser WASM gives a fast iteration loop and a real worker isolation
  boundary for early module and Task Manager work.
- Kernel and system layers have different release cycles, security boundaries
  and test environments.
- The Task Manager must inspect a kernel it did not build. Keeping it outside
  the kernel repository reinforces that separation.
- A portable core prevents browser assumptions from becoming the architecture.

## Consequences

- UnicornOS consumes pinned UniKern releases and verifies hashes and
  provenance before trusting them.
- Browser limits are documented honestly. Browser health checks cannot prove
  the host is uncompromised, and browser timing is not realtime.
- Native work reuses core semantics through adapters instead of forking policy
  logic.
