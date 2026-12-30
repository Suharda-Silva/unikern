import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const wasmPath = process.env.UNIKERN_WASM || "target/wasm32-unknown-unknown/release/unikern.wasm";
const bytes = await readFile(wasmPath);
const module = await WebAssembly.compile(bytes);

async function boot() {
  const instance = await WebAssembly.instantiate(module, {});
  const kernel = instance.exports;
  const decoder = new TextDecoder();
  const encoder = new TextEncoder();
  const output = () =>
    decoder.decode(
      new Uint8Array(kernel.memory.buffer, kernel.unikern_output_ptr(), kernel.unikern_output_len()),
    );
  const command = line => {
    const encoded = encoder.encode(line);
    assert.ok(encoded.length <= kernel.unikern_input_capacity());
    new Uint8Array(kernel.memory.buffer, kernel.unikern_input_ptr(), encoded.length).set(encoded);
    const status = kernel.unikern_command(encoded.length);
    return { status, output: output() };
  };
  return { kernel, output, command };
}

test("artifact has no imports and exposes ABI 4", async () => {
  assert.deepEqual(WebAssembly.Module.imports(module), []);
  const exports = new Set(WebAssembly.Module.exports(module).map(entry => entry.name));
  for (const name of [
    "memory",
    "unikern_init",
    "unikern_is_booted",
    "unikern_abi_version",
    "unikern_input_capacity",
    "unikern_module_id",
    "unikern_module_startable",
    "unikern_event_sequence",
    "unikern_ipc_receive",
    "unikern_pending_action_count",
  ]) {
    assert.ok(exports.has(name), `missing export ${name}`);
  }
  const { kernel, output } = await boot();
  assert.equal(kernel.unikern_is_booted(), 0);
  assert.equal(kernel.unikern_security_mode(), 0);
  assert.equal(kernel.unikern_init(), 0x554e494b);
  assert.equal(kernel.unikern_abi_version(), 4);
  assert.match(output(), /UniKern 0\.3\.2/);
  assert.match(output(), /abi: 4/);
});

test("module capabilities are least privilege", async () => {
  const { kernel, command } = await boot();
  kernel.unikern_init();
  assert.equal(kernel.unikern_module_count(), 2);
  assert.equal(kernel.unikern_module_id(0), 1);
  assert.equal(kernel.unikern_module_caps(0), 0b010011);
  assert.equal(kernel.unikern_module_caps(0) & 32, 0);
  assert.equal(kernel.unikern_module_startable(0), 1);
  assert.equal(kernel.unikern_module_caps(1), 0);
  assert.equal(kernel.unikern_module_startable(1), 0);
  assert.equal(kernel.unikern_module_state(99) >>> 0, 0xffffffff);
  assert.match(command("start vfs").output, /not startable yet/);
  assert.equal(kernel.unikern_module_crashes(1), 0);
});

test("lifecycle actions queue and starting can be cancelled", async () => {
  const { kernel, command } = await boot();
  kernel.unikern_init();
  assert.equal(command("start clock").status, 0);
  assert.equal(kernel.unikern_module_state(0), 3);
  assert.equal(command("stop clock").status, 0);
  assert.equal(kernel.unikern_module_state(0), 4);
  assert.equal(kernel.unikern_pending_action_count(), 2);
  assert.equal(kernel.unikern_pending_action(), 1);
  kernel.unikern_clear_action();
  assert.equal(kernel.unikern_pending_action(), 2);
  kernel.unikern_clear_action();
  assert.equal(kernel.unikern_module_event(1, 0), 0);
  assert.equal(kernel.unikern_module_state(0), 0);
  assert.equal(kernel.unikern_module_event(1, 1), 4);
});

test("IPC validates sender and delivers per recipient", async () => {
  const { kernel } = await boot();
  kernel.unikern_init();
  assert.equal(kernel.unikern_ipc_send(999, 2, 1, 123), 2);
  assert.equal(kernel.unikern_ipc_send(2, 1, 1, 123), 4);
  assert.equal(kernel.unikern_ipc_send(1, 999, 1, 123), 3);
  assert.equal(kernel.unikern_ipc_send(1, 2, 0, 123), 5);
  assert.equal(kernel.unikern_ipc_send(1, 2, 1, 42), 0);
  assert.equal(kernel.unikern_ipc_depth(), 1);
  assert.equal(kernel.unikern_ipc_receive(2), 0);
  assert.equal(kernel.unikern_ipc_received_from(), 1);
  assert.equal(kernel.unikern_ipc_received_kind(), 1);
  assert.equal(kernel.unikern_ipc_received_payload(), 42);
  assert.equal(kernel.unikern_ipc_receive(2), 7);
});

test("invalid command input is rejected by the kernel", async () => {
  const { kernel, output } = await boot();
  kernel.unikern_init();
  assert.equal(kernel.unikern_input_capacity(), 512);
  assert.equal(kernel.unikern_command(513), 2);
  assert.match(output(), /invalid command input/);
  new Uint8Array(kernel.memory.buffer, kernel.unikern_input_ptr(), 2).set([0xff, 0xfe]);
  assert.equal(kernel.unikern_command(2), 2);
});
