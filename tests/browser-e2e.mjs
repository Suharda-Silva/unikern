import { spawn, spawnSync } from "node:child_process";
import { createServer } from "node:http";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";

const root = new URL("../web/", import.meta.url).pathname;
const mime = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".wasm": "application/wasm",
};

function findChrome() {
  const candidates = [
    process.env.CHROME_BIN,
    "google-chrome",
    "google-chrome-stable",
    "chromium",
    "chromium-browser",
  ].filter(Boolean);
  for (const candidate of candidates) {
    const result = spawnSync(candidate, ["--version"], { encoding: "utf8" });
    if (result.status === 0) return candidate;
  }
  return null;
}

const chrome = findChrome();
if (!chrome) {
  const message = "No Chrome or Chromium binary found for browser end-to-end test";
  if (process.env.REQUIRE_BROWSER === "1") throw new Error(message);
  console.log(`SKIP: ${message}`);
  process.exit(0);
}

const server = createServer(async (request, response) => {
  try {
    const pathname = new URL(request.url, "http://127.0.0.1").pathname;
    const relative = pathname === "/" ? "index.html" : pathname.slice(1);
    if (relative.includes("..")) throw new Error("bad path");
    const body = await readFile(join(root, relative));
    response.writeHead(200, { "content-type": mime[extname(relative)] || "application/octet-stream" });
    response.end(body);
  } catch {
    response.writeHead(404);
    response.end("not found");
  }
});

await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
const { port } = server.address();
const profile = await mkdtemp(join(tmpdir(), "unikern-chrome-"));
const browser = spawn(
  chrome,
  [
    "--headless=new",
    "--disable-gpu",
    "--no-sandbox",
    "--remote-debugging-port=0",
    `--user-data-dir=${profile}`,
    "about:blank",
  ],
  { stdio: ["ignore", "pipe", "pipe"] },
);

let stderr = "";
browser.stderr.on("data", chunk => {
  stderr += chunk;
});

async function waitForDevToolsPort() {
  for (let attempt = 0; attempt < 100; attempt += 1) {
    try {
      const text = await readFile(join(profile, "DevToolsActivePort"), "utf8");
      return Number(text.split("\n")[0]);
    } catch {
      await new Promise(resolve => setTimeout(resolve, 100));
    }
  }
  throw new Error(`Chrome DevTools port did not appear: ${stderr}`);
}

const devToolsPort = await waitForDevToolsPort();
const targets = await (await fetch(`http://127.0.0.1:${devToolsPort}/json/list`)).json();
const target = targets.find(entry => entry.type === "page");
if (!target?.webSocketDebuggerUrl) throw new Error("No debuggable page target");

const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  socket.addEventListener("open", resolve, { once: true });
  socket.addEventListener("error", reject, { once: true });
});

let nextId = 1;
const pending = new Map();
socket.addEventListener("message", event => {
  const message = JSON.parse(event.data);
  if (!message.id || !pending.has(message.id)) return;
  const { resolve, reject } = pending.get(message.id);
  pending.delete(message.id);
  if (message.error) reject(new Error(JSON.stringify(message.error)));
  else resolve(message.result);
});

function send(method, params = {}) {
  const id = nextId++;
  socket.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
}

async function evaluate(expression) {
  const result = await send("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
  });
  if (result.exceptionDetails) {
    throw new Error(result.exceptionDetails.text || "Runtime.evaluate failed");
  }
  return result.result.value;
}

async function waitForText(text) {
  for (let attempt = 0; attempt < 100; attempt += 1) {
    const terminal = await evaluate("document.querySelector('#terminal').textContent");
    if (terminal.includes(text)) return terminal;
    await new Promise(resolve => setTimeout(resolve, 100));
  }
  const terminal = await evaluate("document.querySelector('#terminal').textContent");
  throw new Error(`Timed out waiting for ${JSON.stringify(text)}. Terminal was:\n${terminal}`);
}

async function runCommand(command) {
  await evaluate(`(() => {
    const input = document.querySelector('#command');
    input.value = ${JSON.stringify(command)};
    document.querySelector('#prompt').requestSubmit();
  })()`);
}

try {
  await send("Page.enable");
  await send("Runtime.enable");
  await send("Page.navigate", { url: `http://127.0.0.1:${port}/` });
  await waitForText("UniKern 0.3.2");
  await waitForText("abi: 4");

  await runCommand("modules");
  await waitForText("clock");
  await runCommand("start vfs");
  await waitForText("not startable yet");
  await runCommand("start clock");
  await waitForText("[module 1] ready");
  await runCommand("modules");
  await waitForText("running");
  await runCommand("stop clock");
  await waitForText("stop requested for module 1");
  await runCommand("logs");
  await waitForText("event 0");
  await runCommand("x".repeat(600));
  await waitForText("command too long");
  console.log("Browser end-to-end test passed");
} finally {
  socket.close();
  browser.kill("SIGTERM");
  await Promise.race([
    new Promise(resolve => browser.once("exit", resolve)),
    new Promise(resolve => setTimeout(resolve, 5000)),
  ]);
  server.close();
  await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
