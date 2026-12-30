import assert from "node:assert/strict";
import test from "node:test";
import { buildKernelSnapshot, ClientHub } from "../web/kernel-protocol.mjs";

class TestPort {
  messages = [];
  listener;
  closed = false;

  addEventListener(type, listener) {
    assert.equal(type, "message");
    this.listener = listener;
  }

  start() {}

  postMessage(message) {
    this.messages.push(message);
  }

  send(data) {
    this.listener({ data });
  }

  close() {
    this.closed = true;
  }
}

test("observer role is fixed at connect and rejects mutation", async () => {
  const securityEvents = [];
  const requests = [];
  const hub = new ClientHub({
    snapshot: () => ({ bootState: "running" }),
    handleRequest: (_client, message) => {
      requests.push(message);
      return { output: "command ran" };
    },
    onSecurityEvent: event => securityEvents.push(event),
  });
  const observerPort = new TestPort();
  hub.connect(observerPort);
  observerPort.send({ type: "connect", protocol: 1, role: "observer" });
  assert.equal(observerPort.messages[0].role, "observer");
  observerPort.send({ type: "snapshot", requestId: 1 });
  assert.deepEqual(observerPort.messages[1].snapshot, { bootState: "running" });
  observerPort.send({ type: "connect", protocol: 1, role: "control" });
  observerPort.send({ type: "command", requestId: 2, command: "version" });
  observerPort.send({ type: "start", requestId: 3, module: "clock" });
  observerPort.send({ type: "stop", requestId: 4, module: "clock" });
  observerPort.send({ type: "module-worker", requestId: 5, moduleId: 1, port: {} });
  await new Promise(resolve => setImmediate(resolve));

  assert.equal(requests.length, 0);
  assert.equal(securityEvents.length, 5);
  assert.equal(observerPort.messages.at(-1).type, "rejected");
  assert.match(observerPort.messages.at(-1).message, /read-only/);
  assert.equal(hub.principals()[0].role, "observer");
});

test("dedicated-worker fallback preserves its first connect message", async () => {
  const hub = new ClientHub({
    snapshot: () => ({}),
    handleRequest: () => ({}),
  });
  const port = new TestPort();
  hub.connect(port, { type: "connect", protocol: 1, role: "control" }, true);
  await new Promise(resolve => setImmediate(resolve));

  assert.equal(port.messages[0].type, "connected");
  assert.equal(port.messages[0].role, "control");
});

test("protocol v1 snapshot exposes kernel, module, IPC, event and principal state", () => {
  const memory = new Uint8Array(64);
  memory.set(new TextEncoder().encode("clock"), 8);
  const exports = {
    memory: { buffer: memory.buffer },
    unikern_abi_version: () => 4,
    unikern_is_booted: () => 1,
    unikern_module_count: () => 1,
    unikern_module_id: () => 1,
    unikern_module_name_ptr: () => 8,
    unikern_module_name_len: () => 5,
    unikern_module_state: () => 1,
    unikern_module_crashes: () => 2,
    unikern_module_caps: () => 3,
    unikern_module_startable: () => 1,
    unikern_ipc_sent: () => 5,
    unikern_ipc_received: () => 4,
    unikern_ipc_dropped: () => 2,
    unikern_ipc_denied: () => 1,
    unikern_ipc_depth: () => 3,
    unikern_event_count: () => 1,
    unikern_event_total: () => 7,
    unikern_event_oldest_sequence: () => 6,
    unikern_event_sequence: () => 6,
    unikern_event_module: () => 1,
    unikern_event_code: () => 1,
    unikern_security_mode: () => 1,
  };
  const principals = [{ id: "client-1", role: "control", connectedAt: "2026-12-30T00:00:00.000Z" }];
  const snapshot = buildKernelSnapshot({ exports }, {
    version: "0.4.0",
    principals,
    uptimeTicks: 12,
  });

  assert.equal(snapshot.protocol, 1);
  assert.deepEqual(snapshot.kernel, {
    version: "0.4.0",
    abi: 4,
    bootState: "running",
    uptimeTicks: 12,
    uptimeSeconds: 12,
  });
  assert.deepEqual(snapshot.modules, [{
    id: 1,
    name: "clock",
    state: "running",
    crashes: 2,
    capabilities: ["log", "clock"],
    startable: true,
  }]);
  assert.deepEqual(snapshot.ipc, { sent: 5, received: 4, dropped: 2, denied: 1, depth: 3 });
  assert.deepEqual(snapshot.events, {
    retained: 1,
    total: 7,
    oldestSequence: 6,
    entries: [{ sequence: 6, moduleId: 1, state: "running" }],
  });
  assert.equal(snapshot.securityMode, 1);
  assert.deepEqual(snapshot.principals, principals);
});
