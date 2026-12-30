# UniKern Browser ABI v4

UniKern 0.4.0 exposes ABI 4. The JavaScript host worker owns the WASM instance.
The kernel owns command execution, module lifecycle state, capability policy,
IPC queue state and output formatting. The canonical artifact name is
`unikern.wasm`.

All integer exports are WebAssembly `i32` values unless stated otherwise.
JavaScript therefore sees values above `0x7fffffff` as negative numbers.
Hosts must normalise unsigned fields with `value >>> 0`. The invalid-value
sentinel is `0xffffffff`, seen in JavaScript as `-1` before normalisation.

## Status codes

| Code | Meaning |
|---:|---|
| 0 | Success |
| 1 | Kernel is not booted |
| 2 | Invalid input, or unknown module or IPC sender where stated |
| 3 | Unsupported module, or unknown IPC recipient where stated |
| 4 | Invalid lifecycle transition, or IPC capability denied where stated |
| 5 | Host action queue full, or invalid IPC kind where stated |
| 6 | IPC queue full |
| 7 | IPC queue has no message for the recipient |

Each function below states which meanings apply.

## Boot and console exports

| Export | Signature | Purpose |
|---|---|---|
| `unikern_init` | `() -> u32` | Boot once. Returns boot magic `0x554e494b`. Later calls return the magic without resetting state. |
| `unikern_is_booted` | `() -> u32` | `1` after boot, otherwise `0`. |
| `unikern_abi_version` | `() -> u32` | Returns `4`. |
| `unikern_tick` | `() -> u64` | Advance uptime by one second after boot. Returns `0` before boot. JavaScript receives a `BigInt`. |
| `unikern_input_ptr` | `() -> *mut u8` | Command input buffer address. |
| `unikern_input_capacity` | `() -> usize` | Maximum command bytes the host may write. Currently 512. |
| `unikern_command` | `(len: usize) -> u32` | Execute a UTF-8 command. Returns shell status, `1` before boot, or `2` for overlong or invalid UTF-8 input. |
| `unikern_output_ptr` | `() -> *const u8` | Output buffer address. |
| `unikern_output_len` | `() -> usize` | Valid output byte count. |
| `unikern_output_truncated` | `() -> u32` | `1` if the last output was truncated. |
| `memory` | `WebAssembly.Memory` | Kernel linear memory. |

The host must check `unikern_input_capacity()` before writing command bytes.
The kernel rejects an overlong length, but it cannot undo a host write that
has already passed the buffer.

## Capability bits

| Bit | Name | Meaning |
|---:|---|---|
| 0 | `log` | Emit module log messages through the host |
| 1 | `clock` | Read clock or timer services |
| 2 | `console` | Use the terminal console |
| 3 | `memory` | Use memory reporting services |
| 4 | `ipc` | Send IPC messages |
| 5 | `module` | Request module lifecycle changes |

`unikern_capability_mask()` returns the trusted host and terminal principal
mask. It is not a module mask. Module masks are returned by
`unikern_module_caps(index)` and must match the module manifest. No current
module holds the `module` capability.

## Module lifecycle

State codes:

| Code | State |
|---:|---|
| 0 | stopped |
| 1 | running |
| 2 | crashed |
| 3 | starting |
| 4 | stopping |
| 5 | suspended |

Valid host-reported transitions are starting to running, stopped or crashed;
running to stopped or crashed; stopping to stopped or crashed; crashed to
stopped; and suspended to stopped. Duplicate reports are idempotent. Invalid
transitions return `4` and change nothing. Crash counters increment only on
entry to crashed.

Terminal `start` accepts stopped or crashed startable modules. Terminal
`stop` accepts starting or running modules, so a start can be cancelled.
Unsupported registry entries cannot start and are not recorded as crashes.

Host actions are queued in order, capacity 8:

| Export | Purpose |
|---|---|
| `unikern_pending_action` | `0` none, `1` start, `2` stop |
| `unikern_pending_module` | Module ID for the head action, or `0` |
| `unikern_pending_action_count` | Number of queued actions |
| `unikern_clear_action` | Acknowledge and remove the head action |
| `unikern_module_event(id, state)` | Report a lifecycle transition. Returns status codes above. |

The host must drain the queue until `unikern_pending_action()` returns `0`.

## Observability exports

These exports read state only. Invalid indexes return `0xffffffff`, except
the name pointer, which returns null, and name length, which returns
`usize::MAX`.

| Export | Purpose |
|---|---|
| `unikern_module_count` | Registered module count, `0` before boot |
| `unikern_module_id(index)` | Stable module ID |
| `unikern_module_state(index)` | State code |
| `unikern_module_crashes(index)` | Crash count |
| `unikern_module_caps(index)` | Capability mask |
| `unikern_module_startable(index)` | `1` if a worker implementation exists |
| `unikern_module_name_ptr(index)` | Name address in linear memory |
| `unikern_module_name_len(index)` | Name byte length |
| `unikern_event_count` | Retained event count, maximum 32 |
| `unikern_event_total` | Total events recorded, saturating at `0xffffffff` |
| `unikern_event_oldest_sequence` | Oldest retained sequence |
| `unikern_event_sequence(index)` | Sequence for a retained event, oldest first |
| `unikern_event_module(index)` | Module ID for a retained event |
| `unikern_event_code(index)` | State code for a retained event |
| `unikern_security_mode` | `0` before boot, `1` capability mode after boot |
| `unikern_capability_mask` | Host and terminal principal mask |

Event sequences start at 0 and increase by one. If the oldest retained
sequence is greater than 0, earlier events have been truncated and consumers
must report the gap.

## IPC

| Export | Purpose |
|---|---|
| `unikern_ipc_send(from, to, kind, payload)` | Validate and queue a message |
| `unikern_ipc_receive(to)` | Remove the oldest message for a recipient |
| `unikern_ipc_received_from` | Sender of the last received message |
| `unikern_ipc_received_kind` | Kind of the last received message |
| `unikern_ipc_received_payload` | Payload of the last received message |
| `unikern_ipc_depth` | Queued message count |
| `unikern_ipc_sent` | Accepted message count |
| `unikern_ipc_dropped` | Queue-full rejection count |
| `unikern_ipc_denied` | Authorization or validation rejection count |
| `unikern_ipc_received` | Delivered message count |

Message kind must be from 1 to 255. Sender and recipient must be registered
modules. The sender module must hold the `ipc` capability. Queue capacity is
32. Delivery is oldest first per recipient.

Current trust limit: the browser host mediates IPC and supplies the sender
ID, so the host must not let a worker choose another module identity.
Per-module channels remain future work to bind sender identity to the channel
instead of a caller-supplied field.

## Module contract

Each startable module runs in a dedicated Web Worker and has a manifest with
name, version, entry, isolation, capabilities and positive resource limits.
The host validates the manifest capability mask against the kernel registry
before starting the worker. The kernel never shares mutable memory with a
module.

## Browser host client protocol v1

`web/kernel-host.js` owns the sole WASM instance in SharedWorker-capable
browsers. It boots and ticks the kernel, drains host actions and owns module
lifecycle state and communication. Clients send structured-clone messages
over a `MessagePort`; they never receive the WASM instance or its memory.

The browser does not expose the `Worker` constructor inside a SharedWorker.
For a start action, the host asks the initiating control client to create the
dedicated module worker and transfer a private `MessagePort` back to the host.
The host mediates all module messages and lifecycle reports; the creating page
holds the browser Worker handle and can terminate it. A control-client
disconnect therefore stops its module workers and is reported as a crash.

The first message on a new connection must be
`{ type: "connect", protocol: 1, role: "control" | "observer" }`. The worker
binds that role to the connection. Sending another `connect` message cannot
change it. A control client may send:

| Message | Fields | Effect |
|---|---|---|
| `command` | `requestId`, `command` string | Execute one bounded terminal command |
| `start` / `stop` | `requestId`, `module` name or numeric ID | Request a module lifecycle change |
| `snapshot` | `requestId` | Read structured state |
| `subscribe` / `unsubscribe` | `requestId` | Enable or disable live events |
| `disconnect` | none | Close the connection |

An observer may send only `snapshot`, `subscribe`, `unsubscribe` and
`disconnect`. Any other message is rejected, logged to the host worker console
and published as a `security-rejection` event. `snapshot` responses contain
`protocol`, `kernel` (`version`, `abi`, `bootState`, `uptimeTicks`,
`uptimeSeconds`), `modules` (`id`, `name`, `state`, `crashes`,
`capabilities`, `startable`), `ipc` counters, and `events` (`retained`,
`total`, `oldestSequence`, sequenced `entries`), plus `securityMode` and a
`principals` array. That first principal list contains connected client
`id`, `role` and `connectedAt` values.

The control client also relays `module-worker` and `module-worker-error`
messages for host-issued worker requests. The host accepts these only for a
pending request from the same control connection.

Subscribed clients receive `module-state`, `module-log`, `host-error` and
`security-rejection` events. A connection's role is fixed after handshake;
clients use a new connection to select another role. There is no
authentication: same-origin code can request control. Observer read-only
behavior is enforced by the host protocol, not cryptography. Where
SharedWorker is unavailable, the terminal uses a dedicated-worker fallback
that is isolated to one tab and does not provide cross-tab live observation.

## Versioning

Breaking ABI changes increment `ABI_VERSION`, update this document in the
same pull request, and add ABI contract tests. Hosts must refuse an ABI they
do not implement.
