const terminal = document.querySelector("#terminal");
const form = document.querySelector("#prompt");
const input = document.querySelector("#command");
const status = document.querySelector("#status");
const hashLabel = document.querySelector("#hash");

const KERNEL_NAMES = ["UniKern.wasm", "unikern.wasm", "kernel.wasm"];
let kernel = null;
const workers = new Map();
const decoder = new TextDecoder();
const encoder = new TextEncoder();

function append(text) { terminal.textContent += text; terminal.scrollTop = terminal.scrollHeight; }

async function loadKernelBytes() {
  for (const path of KERNEL_NAMES) {
    const response = await fetch(path);
    if (response.ok) return response.arrayBuffer();
  }
  throw new Error(`Kernel WASM not found. Expected one of: ${KERNEL_NAMES.join(", ")}`);
}

function readOutput() {
  const ptr = kernel.exports.unikern_output_ptr();
  const len = kernel.exports.unikern_output_len();
  return decoder.decode(new Uint8Array(kernel.exports.memory.buffer, ptr, len));
}

function moduleEvent(id, state) {
  if (kernel) kernel.exports.unikern_module_event(id, state);
}

async function startModule(id) {
  if (workers.has(id)) return;
  const manifest = await fetch(`modules/${id === 1 ? "clock" : "unknown"}.manifest.json`);
  if (!manifest.ok) throw new Error(`manifest missing for module ${id}`);
  const worker = new Worker("module-host.js");
  workers.set(id, worker);
  worker.onmessage = event => {
    const data = event.data || {};
    if (data.type === "ready") {
      moduleEvent(id, 1);
      append(`\n[module ${id}] ready\n> `);
    }
    if (data.type === "log") append(`\n[module ${id}] ${data.message}\n> `);
  };
  worker.onerror = error => {
    moduleEvent(id, 2);
    append(`\n[module ${id}] crashed: ${error.message}\n> `);
    workers.delete(id);
  };
  worker.postMessage({ type: "start", id });
}

function stopModule(id) {
  const worker = workers.get(id);
  if (worker) {
    worker.postMessage({ type: "stop" });
    worker.terminate();
    workers.delete(id);
  }
  moduleEvent(id, 0);
}

function handlePendingAction() {
  if (!kernel) return;
  const action = kernel.exports.unikern_pending_action();
  if (!action) return;
  const id = kernel.exports.unikern_pending_module();
  kernel.exports.unikern_clear_action();
  if (action === 1) {
    startModule(id).catch(error => {
      moduleEvent(id, 2);
      append(`\n[module ${id}] start failed: ${error.message}\n> `);
    });
  }
  if (action === 2) stopModule(id);
}

function sendCommand(line) {
  const bytes = encoder.encode(line);
  const ptr = kernel.exports.unikern_input_ptr();
  new Uint8Array(kernel.exports.memory.buffer, ptr, bytes.length).set(bytes);
  kernel.exports.unikern_command(bytes.length);
  append(readOutput());
  handlePendingAction();
}

async function boot() {
  try {
    const bytes = await loadKernelBytes();
    const digest = await crypto.subtle.digest("SHA-256", bytes);
    const hash = [...new Uint8Array(digest)].map(b => b.toString(16).padStart(2, "0")).join("");
    hashLabel.textContent = `sha256: ${hash}`;
    const { instance } = await WebAssembly.instantiate(bytes, {});
    kernel = instance;
    const magic = kernel.exports.unikern_init();
    if (magic !== 0x554e494b) throw new Error(`bad boot magic: 0x${magic.toString(16)}`);
    append(readOutput());
    status.textContent = "running";
    setInterval(() => kernel.exports.unikern_tick(), 1000);
  } catch (error) {
    status.textContent = "failed";
    append(`\nBoot failed: ${error.message}\n`);
    append("Place UniKern.wasm in this folder, then reload.\n");
  }
}

form.addEventListener("submit", event => {
  event.preventDefault();
  if (!kernel) return;
  const line = input.value;
  input.value = "";
  append(`${line}\n`);
  if (line.trim() === "clear") {
    terminal.textContent = "";
    sendCommand("");
    append("> ");
    return;
  }
  try { sendCommand(line); }
  catch (error) {
    status.textContent = "halted";
    append(`\n${error.message}\nReload the page to reboot.\n`);
  }
});

boot();
