# UniKern Copilot instructions

UniKern is the kernel for UnicornOS, a product and open source operating
system by Suharda (Su) Silva. This repository owns the portable kernel core,
capability and IPC semantics, module lifecycle, ABI specifications, platform
adapters, native ports and kernel artifacts. The Task Manager, shell and
system services live in the separate `unicornos` repository, which consumes
pinned UniKern releases and never copies kernel source.

## Read before changing code

`README.md`, `docs/ABI.md`, `docs/ARCHITECTURE.md`, `docs/THREAT_MODEL.md`,
`docs/VERIFICATION.md`, `docs/decisions/`, `SECURITY.md`, `CONTRIBUTING.md`.

## Rules

- Rust owns the kernel core. Zig is for small native and freestanding
  components. Go is not used in-kernel. Blood and similar agent-first
  languages are studied for ideas only.
- One pull-request-sized task at a time on a short-lived branch. No direct
  commits to `main` for kernel, ABI, capability, lifecycle or security
  changes.
- Specifications and invariants before features. Breaking ABI changes bump
  the ABI version, update `docs/ABI.md` and add contract tests in the same
  pull request.
- Least privilege by default. No module holds module-control capability.
  Every security claim points to a mechanism and evidence.
- Never weaken a test, specification or security check to make CI pass.
  Report the conflict instead.
- Documentation claims must match the mechanism that exists. Label stubs
  plainly. British English, no em dashes or double dashes.
- Preserve the MIT licence and AI-assisted disclosure. Disclose AI
  contribution in every pull request.
- Resource budgets: native ISO under 2 GB without emulation layers, under
  3 GB with them; system RAM at most 2 GB, averaging 1 GB or less. Kernel
  work must state its size and memory cost.
- Canonical artifact name: `unikern.wasm`. Current baseline: v0.3.1, ABI 4.

## Evidence expected in every pull request

Files changed, tests run with results, CI status, artifact hashes where
relevant, known limitations, and anything needing a human decision.
