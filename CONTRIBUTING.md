# Contributing to UniKern

## Branches

- `main` is always buildable.
- Use short-lived branches named `feat/<topic>`, `fix/<topic>`, or `docs/<topic>`.
- Open a pull request for every change that affects the kernel ABI, scheduler, memory, capabilities, or security model.
- Direct commits to `main` are acceptable only for trivial documentation or repository maintenance.

## Issues

Use issues for:

- Bugs with reproduction steps
- Phase tasks with a clear acceptance criterion
- Security-sensitive design questions that do not disclose an active exploit
- Compatibility reports with the browser version and command used

Do not publish exploit details in a public issue. Report security concerns privately to the maintainer first.

## Pull requests

Every pull request should state:

- What changed
- Why it changed
- How it was tested
- Whether the browser ABI changed
- Whether AI tools materially contributed to the change

AI-assisted contributions are allowed. The contributor remains responsible for reviewing and testing the result.

## Releases

Releases are created from tags matching `v*`, such as `v0.1.0`. A release must pass the WASM build before publication.


## Verification

Before opening a pull request, run the verification suite in the README.
Kernel, ABI, capability, lifecycle and security changes need regression tests
for the fault or invariant they touch. Do not weaken a test, specification or
security check to make CI pass.

Documentation claims must match the mechanism that exists. If a feature is a
stub, a registry entry or a future milestone, say so plainly.
