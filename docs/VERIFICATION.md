# Verification strategy

UniKern is written in Rust in a style designed for AI agents and mathematical
checking: small pure functions, explicit state machines, typed identifiers,
capability objects and no hidden effects in the portable core.

## Current evidence

- Unit tests for capabilities, lifecycle, IPC and event sequencing.
- Deterministic property-style tests that drive thousands of lifecycle and
  IPC operations from fixed seeds and assert invariants after every step.
- ABI contract tests over the built WASM artifact, including imports,
  exports, boot behaviour, invalid calls and reproduced audit faults.
- Browser end-to-end test covering boot, modules, unsupported module start,
  clock start and stop, logs and overlong command rejection.
- Formatting and clippy with warnings denied in CI.
- Pinned Rust toolchain and lockfile for reproducible builds.

## Next layers

1. Fuzz every byte boundary: command input, manifests, IPC envelopes, WASM ABI
   calls and Task Manager snapshot parsing.
2. Kani bounded model checking for panic freedom, overflow and selected
   invariants in arithmetic and unsafe adapter code.
3. A protocol model for lifecycle, host channels and recovery concurrency,
   where lost actions and authority escalation bugs live.
4. Verus or Creusot for unbounded proof of a small number of high-value
   properties once specifications are stable, such as no capability gain
   without a grant and no IPC from a module without the IPC right.
5. Deterministic simulation with virtual clock and seeded randomness across
   browser and simulator adapters.

## Rules

- A proof proves agreement with a specification. The specification and threat
  model are reviewed first.
- Unsafe code stays in small audited adapters with safety comments and tests.
- No test, specification or security check is weakened to make CI pass.
- Every security claim in documentation points to a mechanism and evidence.
- Blood and similar agent-first languages are studied for explicit effects,
  property testing and model checking ideas. They do not replace Rust, Zig or
  Go implementation code while pre-alpha.
