import { buildKernelSnapshot, ClientHub } from "./kernel-protocol.mjs";

const ABI_VERSION = 4;
const CAPABILITY_BITS = new Map([
  ["log", 1],
  ["clock", 2],
  ["console", 4],
  ["memory", 8],
  ["ipc", 16],
  ["module", 32],
]);
const MODULE_NAMES = new Map([[1, "clock"]]);
const decoder = new TextDecoder();
const encoder = new TextEncoder();
const moduleWorkers = new Map();
let kernel;
let bootOutput = "";
let kernelVersion = "unknown";
let artifactHash = "";
let uptimeTicks = 0;
let halted = false;
let sharedHost = false;
let hub;
let nextWorkerRequestId = 1;

function readOutput() {
  const pointer = kernel.exports.unikern_output_ptr();
  const length = kernel.exports.unikern_output_len();
  return decoder.decode(new Uint8Array(kernel.exports.memory.buffer, pointer, length));
}

function currentSnapshot() {
  return buildKernelSnapshot(kernel, {
    version: kernelVersion,
    principals: hub.principals(),
    uptimeTicks,
  });
}

function publishModuleState(id) {
  const index = [...MODULE_NAMES.keys()].indexOf(id);
  if (index < 0) return;
  hub.publish({
    kind: "module-state",
    module: currentSnapshot().modules[index],
  });
}

function reportModuleEvent(id, state) {
  if (kernel.exports.unikern_module_event(id, state) === 0) publishModuleState(id);
}

function validateManifest(id, manifest) {
  const expectedName = MODULE_NAMES.get(id);
  if (!expectedName) throw new Error(`unknown module ${id}`);
  if (!manifest || typeof manifest !== "object") throw new Error("manifest is not an object");
  if (manifest.name !== expectedName) throw new Error(`manifest name mismatch for module ${id}`);
  if (manifest.entry !== "module-host.js") throw new Error(`unsupported entry for module ${id}`);
  if (manifest.isolation !== "web-worker") throw new Error(`unsupported isolation for module ${id}`);
  if (!Array.isArray(manifest.capabilities)) throw new Error("manifest capabilities must be an array");
  let mask = 0;
  for (const capability of manifest.capabilities) {
    const bit = CAPABILITY_BITS.get(capability);
    if (!bit) throw new Error(`unknown capability ${capability}`);
    mask |= bit;
  }
  const kernelMask = kernel.exports.unikern_module_caps(id - 1);
  if (mask !== kernelMask) {
    throw new Error(`manifest capability mask 0x${mask.toString(16)} does not match kernel mask 0x${kernelMask.toString(16)}`);
  }
  const resources = manifest.resources || {};
  if (!(resources.memory_mb > 0) || !(resources.message_rate_per_second > 0)) {
    throw new Error("manifest resource limits must be positive");
  }
}

async function startModule(id, client) {
  const name = MODULE_NAMES.get(id);
  if (!name) throw new Error(`module ${id} has no browser worker`);
  if (moduleWorkers.has(id)) return;

  const record = { port: null, client, requestId: nextWorkerRequestId++, cancelled: false, timeout: null };
  moduleWorkers.set(id, record);
  publishModuleState(id);

  const response = await fetch(new URL(`modules/${name}.manifest.json`, self.location.href), {
    cache: "no-store",
  });
  if (!response.ok) throw new Error(`manifest missing for module ${id}`);
  const manifest = await response.json();
  validateManifest(id, manifest);
  if (record.cancelled) return;

  record.timeout = setTimeout(() => failModuleWorker(id, record, "module worker creation timed out"), 10000);
  client.port.postMessage({
    type: "create-module-worker",
    requestId: record.requestId,
    moduleId: id,
    entry: manifest.entry,
  });
}

function failModuleWorker(id, record, message) {
  if (moduleWorkers.get(id) !== record || record.cancelled) return;
  record.cancelled = true;
  clearTimeout(record.timeout);
  if (hub.clients.has(record.client.id)) {
    record.client.port.postMessage({
      type: "terminate-module-worker",
      moduleId: id,
      requestId: record.requestId,
    });
  }
  record.port?.close();
  moduleWorkers.delete(id);
  reportModuleEvent(id, 2);
  hub.publish({ kind: "module-log", moduleId: id, message });
}

function acceptModuleWorker(client, message) {
  const record = moduleWorkers.get(message.moduleId);
  if (
    !record ||
    record.client !== client ||
    record.requestId !== message.requestId ||
    !message.port ||
    typeof message.port.postMessage !== "function"
  ) {
    throw new Error("unexpected module worker response");
  }
  clearTimeout(record.timeout);
  record.port = message.port;
  record.port.onmessage = event => {
    if (moduleWorkers.get(message.moduleId) !== record || record.cancelled) return;
    const data = event.data || {};
    if (data.type === "ready") {
      reportModuleEvent(message.moduleId, 1);
      hub.publish({ kind: "module-log", moduleId: message.moduleId, message: "ready" });
    }
    if (data.type === "log" && typeof data.message === "string") {
      hub.publish({ kind: "module-log", moduleId: message.moduleId, message: data.message.slice(0, 200) });
    }
  };
  record.port.onmessageerror = () => failModuleWorker(message.moduleId, record, "module worker sent an unreadable message");
  record.port.start?.();
}

function failModuleFromClient(client, message) {
  const record = moduleWorkers.get(message.moduleId);
  if (!record || record.client !== client || record.requestId !== message.requestId) {
    throw new Error("unexpected module worker failure report");
  }
  failModuleWorker(message.moduleId, record, `crashed: ${message.message}`);
}

function stopModule(id) {
  const record = moduleWorkers.get(id);
  if (record) {
    record.cancelled = true;
    clearTimeout(record.timeout);
    if (record.port) {
      record.port.postMessage({ type: "stop" });
      record.port.close();
    }
    record.client.port.postMessage({ type: "terminate-module-worker", moduleId: id });
    moduleWorkers.delete(id);
  }
  reportModuleEvent(id, 0);
}

function drainActions(client) {
  for (let guard = 0; guard < 64; guard += 1) {
    const action = kernel.exports.unikern_pending_action();
    if (!action) return;
    const id = kernel.exports.unikern_pending_module();
    kernel.exports.unikern_clear_action();
    if (action === 1) {
      const pendingStart = startModule(id, client);
      const record = moduleWorkers.get(id);
      pendingStart.catch(error => {
        if (!record || moduleWorkers.get(id) !== record || record.cancelled) return;
        clearTimeout(record.timeout);
        moduleWorkers.delete(id);
        reportModuleEvent(id, 2);
        hub.publish({ kind: "module-log", moduleId: id, message: `start failed: ${error.message}` });
      });
    }
    if (action === 2) stopModule(id);
  }
  hub.publish({ kind: "host-error", message: "pending action queue did not drain" });
}

function executeCommand(line, client) {
  if (halted) throw new Error("kernel is halted; reload to reboot");
  if (typeof line !== "string") throw new Error("command must be a string");
  const bytes = encoder.encode(line);
  const capacity = kernel.exports.unikern_input_capacity();
  if (bytes.length > capacity) {
    return { output: `command too long: ${bytes.length} bytes, limit is ${capacity}\n> ` };
  }
  const pointer = kernel.exports.unikern_input_ptr();
  new Uint8Array(kernel.exports.memory.buffer, pointer, bytes.length).set(bytes);
  kernel.exports.unikern_command(bytes.length);
  const output = readOutput();
  drainActions(client);
  return { output };
}

function moduleCommand(type, message, client) {
  const module = message.module;
  if (typeof module !== "string" && !Number.isInteger(module)) {
    throw new Error("module must be a name or numeric id");
  }
  return executeCommand(`${type} ${module}`, client);
}

function handleRequest(client, message) {
  try {
    if (message.type === "command") return executeCommand(message.command, client);
    if (message.type === "start" || message.type === "stop") return moduleCommand(message.type, message, client);
    if (message.type === "module-worker") return acceptModuleWorker(client, message);
    if (message.type === "module-worker-error") return failModuleFromClient(client, message);
    throw new Error("unsupported control request");
  } catch (error) {
    if (error instanceof WebAssembly.RuntimeError) halted = true;
    throw error;
  }
}

function setupHub() {
  hub = new ClientHub({
    snapshot: currentSnapshot,
    handleRequest,
    onSecurityEvent: event => {
      console.warn("[unikern host] rejected client message", event);
      hub.publish({ kind: "security-rejection", ...event });
    },
    onDisconnect: client => {
      for (const [id, record] of moduleWorkers) {
        if (record.client === client) failModuleWorker(id, record, "control client disconnected");
      }
    },
    onConnect: client => {
      if (client.role === "control") {
        client.port.postMessage({
          type: "boot",
          output: bootOutput,
          sha256: artifactHash,
          hostMode: sharedHost ? "shared" : "dedicated-fallback",
        });
      }
    },
  });
}

async function boot() {
  const response = await fetch(new URL("unikern.wasm", self.location.href), { cache: "no-store" });
  if (!response.ok) throw new Error("canonical artifact unikern.wasm not found");
  const bytes = await response.arrayBuffer();
  const digest = await crypto.subtle.digest("SHA-256", bytes);
  artifactHash = [...new Uint8Array(digest)].map(byte => byte.toString(16).padStart(2, "0")).join("");
  const module = await WebAssembly.compile(bytes);
  if (WebAssembly.Module.imports(module).length !== 0) throw new Error("kernel must have no host imports");
  const instance = await WebAssembly.instantiate(module, {});
  kernel = instance;
  const abi = kernel.exports.unikern_abi_version();
  if (abi !== ABI_VERSION) throw new Error(`ABI mismatch: expected ${ABI_VERSION}, received ${abi}`);
  if (kernel.exports.unikern_init() !== 0x554e494b) throw new Error("bad kernel boot magic");
  bootOutput = readOutput();
  kernelVersion = bootOutput.match(/^UniKern ([^\r\n]+)/m)?.[1] || "unknown";
  setupHub();
  setInterval(() => {
    if (!halted) {
      kernel.exports.unikern_tick();
      uptimeTicks += 1;
    }
  }, 1000);
}

const bootPromise = boot().catch(error => {
  console.error("[unikern host] boot failed", error);
  return error;
});

async function connect(port, initialMessage, hasInitialMessage = false) {
  const error = await bootPromise;
  if (error instanceof Error) {
    port.postMessage({ type: "boot-failed", message: error.message });
    return;
  }
  hub.connect(port, initialMessage, hasInitialMessage);
}

if ("onconnect" in self) {
  sharedHost = true;
  self.onconnect = event => connect(event.ports[0]);
} else {
  self.onmessage = event => {
    self.onmessage = null;
    connect(self, event.data, true);
  };
}
