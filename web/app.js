const terminal = document.querySelector("#terminal");
const form = document.querySelector("#prompt");
const input = document.querySelector("#command");
const status = document.querySelector("#status");
const hashLabel = document.querySelector("#hash");

let kernel = null;
const decoder = new TextDecoder();
const encoder = new TextEncoder();

function append(text) { terminal.textContent += text; terminal.scrollTop = terminal.scrollHeight; }

function readOutput() {
  const ptr = kernel.exports.unikern_output_ptr();
  const len = kernel.exports.unikern_output_len();
  return decoder.decode(new Uint8Array(kernel.exports.memory.buffer, ptr, len));
}

function sendCommand(line) {
  const bytes = encoder.encode(line);
  const ptr = kernel.exports.unikern_input_ptr();
  new Uint8Array(kernel.exports.memory.buffer, ptr, bytes.length).set(bytes);
  kernel.exports.unikern_command(bytes.length);
  append(readOutput());
}

async function boot() {
  try {
    const response = await fetch("kernel.wasm");
    if (!response.ok) throw new Error(`kernel.wasm not found (${response.status})`);
    const bytes = await response.arrayBuffer();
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
    append("Run ./scripts/build.sh, then reload this page.\n");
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
