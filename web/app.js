const terminal = document.querySelector("#terminal");
const form = document.querySelector("#prompt");
const input = document.querySelector("#command");
const status = document.querySelector("#status");
const hashLabel = document.querySelector("#hash");

// Canonical artifact name. The two fallbacks are a temporary migration aid
// for downloads from v0.3.0 and earlier and will be removed in v0.4.0.
const KERNEL_NAMES = ["unikern.wasm", "UniKern.wasm", "kernel.wasm"];
const EXPECTED_ABI = 4;
const MODULES = new Map([[1, "clock"]]);
const CAPABILITY_BITS = new Map([
  ["log", 1],
  ["clock", 2],
  ["console", 4],
  ["memory", 8],
  ["ipc", 16],
  ["module", 32],
]);

let kernel = null;
const workers = new Map();
const decoder = new TextDecoder();
const encoder = new TextEncoder();

function append(text) {
  terminal.textContent += text;
  terminal.scrollTop = terminal.scrollHeight;
}

async function loadKernelBytes() {
  for (const path of KERNEL_NAMES) {
    const response = await fetch(path, { cache: "no-store" });
    if (response.ok) {
      if (path !== KERNEL_NAMES[0]) {
        console.warn(`Deprecated kernel filename ${path}; rename it to unikern.wasm`);
      }
      return response.arrayBuffer();
    }
  }
  throw new Error(`Kernel WASM not found. Expected ${KERNEL_NAMES[0]}`);
}

function readOutput() {
  const ptr = kernel.exports.unikern_output_ptr();
  const len = kernel.exports.unikern_output_len();
  return decoder.decode(new Uint8Array(kernel.exports.memory.buffer, ptr, len));
}

function moduleEvent(id, state) {
  if (kernel) kernel.exports.unikern_module_event(id, state);
}

function validateManifest(id, manifest) {
  const expectedName = MODULES.get(id);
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

async function startModule(id) {
  const name = MODULES.get(id);
  if (!name) throw new Error(`module ${id} has no browser worker`);
  if (workers.has(id)) return;

  const record = { worker: null, cancelled: false };
  workers.set(id, record);

  const response = await fetch(`modules/${name}.manifest.json`, { cache: "no-store" });
  if (!response.ok) throw new Error(`manifest missing for module ${id}`);
  const manifest = await response.json();
  validateManifest(id, manifest);

  if (record.cancelled) return;

  const worker = new Worker(manifest.entry);
  record.worker = worker;
  worker.onmessage = event => {
    if (workers.get(id) !== record || record.cancelled) return;
    const data = event.data || {};
    if (data.type === "ready") {
      moduleEvent(id, 1);
      append(`\n[module ${id}] ready\n> `);
    }
    if (data.type === "log" && typeof data.message === "string") {
      append(`\n[module ${id}] ${data.message.slice(0, 200)}\n> `);
    }
  };
  worker.onerror = error => {
    if (workers.get(id) !== record || record.cancelled) return;
    workers.delete(id);
    moduleEvent(id, 2);
    append(`\n[module ${id}] crashed: ${error.message}\n> `);
  };
  worker.postMessage({ type: "start", id });
}

function stopModule(id) {
  const record = workers.get(id);
  if (record) {
    record.cancelled = true;
    if (record.worker) {
      record.worker.postMessage({ type: "stop" });
      record.worker.terminate();
    }
    workers.delete(id);
  }
  moduleEvent(id, 0);
}

function handlePendingActions() {
  if (!kernel) return;
  // Drain the whole bounded queue. The previous single-slot protocol could
  // lose a start action when two lifecycle requests arrived together.
  for (let guard = 0; guard < 64; guard += 1) {
    const action = kernel.exports.unikern_pending_action();
    if (!action) return;
    const id = kernel.exports.unikern_pending_module();
    kernel.exports.unikern_clear_action();
    if (action === 1) {
      startModule(id).catch(error => {
        const record = workers.get(id);
        if (record && !record.cancelled) {
          workers.delete(id);
          moduleEvent(id, 2);
          append(`\n[module ${id}] start failed: ${error.message}\n> `);
        }
      });
    }
    if (action === 2) stopModule(id);
  }
  append("\n[host] pending action queue did not drain\n> ");
}

function sendCommand(line) {
  const bytes = encoder.encode(line);
  const capacity = kernel.exports.unikern_input_capacity();
  if (bytes.length > capacity) {
    append(`command too long: ${bytes.length} bytes, limit is ${capacity}\n> `);
    return;
  }
  const ptr = kernel.exports.unikern_input_ptr();
  new Uint8Array(kernel.exports.memory.buffer, ptr, bytes.length).set(bytes);
  kernel.exports.unikern_command(bytes.length);
  append(readOutput());
  handlePendingActions();
}

async function boot() {
  try {
    const bytes = await loadKernelBytes();
    const digest = await crypto.subtle.digest("SHA-256", bytes);
    const hash = [...new Uint8Array(digest)].map(b => b.toString(16).padStart(2, "0")).join("");
    hashLabel.textContent = `sha256: ${hash}`;
    const module = await WebAssembly.compile(bytes);
    const imports = WebAssembly.Module.imports(module);
    if (imports.length !== 0) throw new Error("kernel must have no host imports");
    const instance = await WebAssembly.instantiate(module, {});
    kernel = instance;
    const abi = kernel.exports.unikern_abi_version();
    if (abi !== EXPECTED_ABI) throw new Error(`ABI mismatch: expected ${EXPECTED_ABI}, received ${abi}`);
    const magic = kernel.exports.unikern_init();
    if (magic !== 0x554e494b) throw new Error(`bad boot magic: 0x${magic.toString(16)}`);
    append(readOutput());
    status.textContent = "running";
    setInterval(() => kernel.exports.unikern_tick(), 1000);
  } catch (error) {
    status.textContent = "failed";
    append(`\nBoot failed: ${error.message}\n`);
    append("Place unikern.wasm in this folder, then reload.\n");
  }
}

form.addEventListener("submit", event => {
  event.preventDefault();
  if (!kernel) return;
  const line = input.value;
  input.value = "";
  if (line.trim() === "clear") {
    terminal.textContent = "> ";
    return;
  }
  append(`${line}\n`);
  try {
    sendCommand(line);
  } catch (error) {
    status.textContent = "halted";
    try {
      append(readOutput());
    } catch {
      // The kernel trapped; the generic halt message below is the fallback.
    }
    append(`\n${error.message}\nReload the page to reboot.\n`);
  }
});

boot();
