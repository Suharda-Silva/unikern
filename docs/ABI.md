# UniKern Browser ABI v2

The browser ABI is intentionally small. The JavaScript loader owns the page; the kernel owns command execution, module state, and output formatting.

## Core exports

| Export | Signature | Purpose |
|---|---|---|
| `unikern_init` | `() -> u32` | Boot the kernel. Returns `0x554E494B`. |
| `unikern_tick` | `() -> u64` | Advance the clock by one second. |
| `unikern_input_ptr` | `() -> *mut u8` | Pointer to the command input buffer. |
| `unikern_command` | `(len: usize) -> u32` | Execute the UTF-8 command in the input buffer. |
| `unikern_output_ptr` | `() -> *const u8` | Pointer to the output buffer. |
| `unikern_output_len` | `() -> usize` | Length of valid output bytes. |
| `memory` | `WebAssembly.Memory` | Kernel linear memory. |

## Module exports

| Export | Signature | Purpose |
|---|---|---|
| `unikern_module_event` | `(id, state) -> u32` | Report module state: 0 stopped, 1 running, 2 crashed, 3 starting. |
| `unikern_pending_action` | `() -> u32` | Return a pending host action: 0 none, 1 start, 2 stop. |
| `unikern_pending_module` | `() -> u32` | Return the module ID for the pending action. |
| `unikern_clear_action` | `()` | Acknowledge and clear the pending action. |
| `unikern_ipc_send` | `(from, to, kind, payload) -> u32` | Send an authorized IPC message. |

## Boot contract

The loader must instantiate the module, call `unikern_init`, and verify that the returned value is `0x554E494B`. The loader should display the SHA-256 digest of the WASM file before execution.

## Command contract

1. The loader writes UTF-8 bytes into the input buffer.
2. The loader calls `unikern_command` with the byte length.
3. The kernel clears the output buffer, executes the command, and appends a prompt.
4. The loader reads `unikern_output_len` bytes from the output pointer.
5. The loader checks `unikern_pending_action` and starts or stops the requested worker.

## Module contract

Each module runs in a dedicated Web Worker. The kernel never shares mutable memory with a module. The host maps worker lifecycle events back into `unikern_module_event` and routes messages through capability-checked IPC.

A module manifest declares its name, version, entry point, isolation type, capabilities, and resource limits. Phase 2 enforces capability presence for IPC routing; per-module capability masks and rate limiting are completed in the next hardening pass.

## Versioning

Breaking changes to this ABI increment `ABI_VERSION` in `kernel/src/lib.rs` and require a matching update to this document.
