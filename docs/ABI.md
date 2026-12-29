# UniKern Browser ABI v1

The browser ABI is intentionally small. The JavaScript loader owns the page; the kernel owns all command execution and output formatting.

## Exports

| Export | Signature | Purpose |
|---|---|---|
| `unikern_init` | `() -> u32` | Boot the kernel. Returns `0x554E494B`. |
| `unikern_tick` | `() -> u64` | Advance the clock by one second. |
| `unikern_input_ptr` | `() -> *mut u8` | Pointer to the command input buffer. |
| `unikern_command` | `(len: usize) -> u32` | Execute the UTF-8 command in the input buffer. |
| `unikern_output_ptr` | `() -> *const u8` | Pointer to the output buffer. |
| `unikern_output_len` | `() -> usize` | Length of valid output bytes. |
| `memory` | `WebAssembly.Memory` | Kernel linear memory. |

## Boot contract

The loader must instantiate the module, call `unikern_init`, and verify that the returned value is `0x554E494B`. The loader should display the SHA-256 digest of the WASM file before execution.

## Command contract

1. The loader writes UTF-8 bytes into the input buffer.
2. The loader calls `unikern_command` with the byte length.
3. The kernel clears the output buffer, executes the command, and appends a prompt.
4. The loader reads `unikern_output_len` bytes from the output pointer.

Invalid UTF-8 is treated as an empty command. Commands longer than 512 bytes are truncated.

## Versioning

Breaking changes to this ABI increment `ABI_VERSION` in `kernel/src/lib.rs` and require a matching update to this document.
