const terminal = document.querySelector("#terminal");
const form = document.querySelector("#prompt");
const input = document.querySelector("#command");
const status = document.querySelector("#status");
const hashLabel = document.querySelector("#hash");

let port;
let nextRequestId = 1;
let hostMode = "shared";
let halted = false;
const moduleWorkers = new Map();

function append(text) {
  terminal.textContent += text;
  terminal.scrollTop = terminal.scrollHeight;
}

function connectHost() {
  let worker;
  try {
    if (typeof SharedWorker !== "function") throw new Error("SharedWorker is unavailable");
    worker = new SharedWorker(new URL("kernel-host.js", import.meta.url), {
      type: "module",
      name: "unikern-kernel-host",
    });
    port = worker.port;
  } catch (error) {
    console.warn(`SharedWorker unavailable; using per-tab kernel worker: ${error.message}`);
    hostMode = "dedicated-fallback";
    worker = new Worker(new URL("kernel-host.js", import.meta.url), { type: "module" });
    port = worker;
  }

  worker.addEventListener("error", event => {
    status.textContent = "failed";
    append(`\nKernel host worker failed: ${event.message || event.type} (${event.filename || "unknown file"}:${event.lineno || 0})\n`);
  });
  port.addEventListener("message", event => receive(event.data));
  port.addEventListener("messageerror", () => {
    status.textContent = "failed";
    append("\nKernel host sent an unreadable message.\n");
  });
  port.start?.();
  port.postMessage({ type: "connect", protocol: 1, role: "control" });
  window.addEventListener("pagehide", () => {
    port.postMessage({ type: "disconnect" });
    port.close?.();
    worker.terminate?.();
  }, { once: true });
}

function receive(message) {
  if (message.type === "connected") {
    hostMode = hostMode === "dedicated-fallback" ? hostMode : "shared";
    status.textContent = hostMode === "shared" ? "running" : "local only";
    port.postMessage({ type: "subscribe", requestId: nextRequestId++ });
    return;
  }
  if (message.type === "boot") {
    append(message.output);
    hashLabel.textContent = `sha256: ${message.sha256}`;
    hostMode = message.hostMode;
    status.textContent = hostMode === "shared" ? "running" : "local only";
    return;
  }
  if (message.type === "boot-failed") {
    status.textContent = "failed";
    append(`\nBoot failed: ${message.message}\n`);
    append("Place unikern.wasm in this folder, then reload.\n");
    return;
  }
  if (message.type === "response") {
    if (message.output) append(message.output);
    if (message.error) {
      if (message.error.includes("halted")) {
        halted = true;
        status.textContent = "halted";
      }
      append(`\n${message.error}\n`);
    }
    return;
  }
  if (message.type === "create-module-worker") {
    try {
      if (moduleWorkers.has(message.moduleId)) throw new Error("module worker already exists");
      const worker = new Worker(new URL(message.entry, import.meta.url));
      const channel = new MessageChannel();
      moduleWorkers.set(message.moduleId, worker);
      worker.addEventListener("error", error => {
        moduleWorkers.delete(message.moduleId);
        port.postMessage({
          type: "module-worker-error",
          requestId: message.requestId,
          moduleId: message.moduleId,
          message: error.message,
        });
      });
      worker.postMessage({ type: "start", id: message.moduleId, port: channel.port2 }, [channel.port2]);
      port.postMessage({
        type: "module-worker",
        requestId: message.requestId,
        moduleId: message.moduleId,
        port: channel.port1,
      }, [channel.port1]);
    } catch (error) {
      port.postMessage({
        type: "module-worker-error",
        requestId: message.requestId,
        moduleId: message.moduleId,
        message: error instanceof Error ? error.message : String(error),
      });
    }
    return;
  }
  if (message.type === "terminate-module-worker") {
    moduleWorkers.get(message.moduleId)?.terminate();
    moduleWorkers.delete(message.moduleId);
    return;
  }
  if (message.type === "event") {
    const event = message.event;
    if (event.kind === "module-log") {
      append(`\n[module ${event.moduleId}] ${event.message}\n> `);
    }
    if (event.kind === "host-error") append(`\n[host] ${event.message}\n> `);
    return;
  }
  if (message.type === "error" || message.type === "rejected") {
    append(`\n[host] ${message.message}\n> `);
  }
}

function sendCommand(line) {
  port.postMessage({ type: "command", requestId: nextRequestId++, command: line });
}

form.addEventListener("submit", event => {
  event.preventDefault();
  if (!port || halted) return;
  const line = input.value;
  input.value = "";
  if (line.trim() === "clear") {
    terminal.textContent = "> ";
    return;
  }
  append(`${line}\n`);
  sendCommand(line);
});

connectHost();
