export const HOST_PROTOCOL_VERSION = 1;

const CAPABILITIES = [
  ["log", 1],
  ["clock", 2],
  ["console", 4],
  ["memory", 8],
  ["ipc", 16],
  ["module", 32],
];

const MODULE_STATES = ["stopped", "running", "crashed", "starting", "stopping", "suspended"];

export function buildKernelSnapshot(kernel, { version, principals, uptimeTicks }) {
  const { exports } = kernel;
  const decoder = new TextDecoder();
  const readName = index => {
    const pointer = exports.unikern_module_name_ptr(index) >>> 0;
    const length = exports.unikern_module_name_len(index) >>> 0;
    return decoder.decode(new Uint8Array(exports.memory.buffer, pointer, length));
  };
  const moduleCount = exports.unikern_module_count() >>> 0;
  const retained = exports.unikern_event_count() >>> 0;

  return {
    protocol: HOST_PROTOCOL_VERSION,
    kernel: {
      version,
      abi: exports.unikern_abi_version() >>> 0,
      bootState: exports.unikern_is_booted() ? "running" : "stopped",
      uptimeTicks,
      uptimeSeconds: uptimeTicks,
    },
    modules: Array.from({ length: moduleCount }, (_, index) => {
      const mask = exports.unikern_module_caps(index) >>> 0;
      const stateCode = exports.unikern_module_state(index) >>> 0;
      return {
        id: exports.unikern_module_id(index) >>> 0,
        name: readName(index),
        state: MODULE_STATES[stateCode] ?? "unknown",
        crashes: exports.unikern_module_crashes(index) >>> 0,
        capabilities: CAPABILITIES.filter(([, bit]) => mask & bit).map(([name]) => name),
        startable: exports.unikern_module_startable(index) === 1,
      };
    }),
    ipc: {
      sent: exports.unikern_ipc_sent() >>> 0,
      received: exports.unikern_ipc_received() >>> 0,
      dropped: exports.unikern_ipc_dropped() >>> 0,
      denied: exports.unikern_ipc_denied() >>> 0,
      depth: exports.unikern_ipc_depth() >>> 0,
    },
    events: {
      retained,
      total: exports.unikern_event_total() >>> 0,
      oldestSequence: exports.unikern_event_oldest_sequence() >>> 0,
      entries: Array.from({ length: retained }, (_, index) => ({
        sequence: exports.unikern_event_sequence(index) >>> 0,
        moduleId: exports.unikern_event_module(index) >>> 0,
        state: MODULE_STATES[exports.unikern_event_code(index) >>> 0] ?? "unknown",
      })),
    },
    securityMode: exports.unikern_security_mode() >>> 0,
    principals,
  };
}

export class ClientHub {
  constructor({
    snapshot,
    handleRequest,
    onSecurityEvent = () => {},
    onConnect = () => {},
    onDisconnect = () => {},
  }) {
    this.snapshot = snapshot;
    this.handleRequest = handleRequest;
    this.onSecurityEvent = onSecurityEvent;
    this.onConnect = onConnect;
    this.onDisconnect = onDisconnect;
    this.clients = new Map();
    this.nextClientId = 1;
  }

  connect(port, initialMessage, hasInitialMessage = false) {
    const pending = { port, client: null };
    const receive = event => {
      const message = event.data;
      if (!pending.client) {
        this.accept(pending, message);
        return;
      }
      this.receive(pending.client, message);
    };
    port.addEventListener("message", receive);
    port.start?.();
    if (hasInitialMessage) queueMicrotask(() => receive({ data: initialMessage }));
  }

  accept(pending, message) {
    if (
      !message ||
      message.type !== "connect" ||
      message.protocol !== HOST_PROTOCOL_VERSION ||
      !["control", "observer"].includes(message.role)
    ) {
      pending.port.postMessage({
        type: "error",
        protocol: HOST_PROTOCOL_VERSION,
        message: "expected protocol 1 connect with control or observer role",
      });
      pending.port.close?.();
      return;
    }

    const client = {
      id: `client-${this.nextClientId++}`,
      role: message.role,
      connectedAt: new Date().toISOString(),
      subscribed: false,
      port: pending.port,
    };
    pending.client = client;
    this.clients.set(client.id, client);
    pending.port.postMessage({
      type: "connected",
      protocol: HOST_PROTOCOL_VERSION,
      clientId: client.id,
      role: client.role,
      connectedAt: client.connectedAt,
    });
    this.onConnect(client);
  }

  async receive(client, message) {
    if (!message || typeof message.type !== "string") {
      this.reject(client, "invalid message", message?.requestId);
      return;
    }

    if (message.type === "disconnect") {
      this.onDisconnect(client);
      this.clients.delete(client.id);
      client.port.close?.();
      return;
    }
    if (message.type === "snapshot") {
      client.port.postMessage({
        type: "response",
        requestId: message.requestId,
        snapshot: this.snapshot(),
      });
      return;
    }
    if (message.type === "subscribe") {
      client.subscribed = true;
      client.port.postMessage({ type: "response", requestId: message.requestId, subscribed: true });
      return;
    }
    if (message.type === "unsubscribe") {
      client.subscribed = false;
      client.port.postMessage({ type: "response", requestId: message.requestId, subscribed: false });
      return;
    }

    if (client.role !== "control") {
      this.reject(client, "observer role is read-only", message.requestId);
      return;
    }
    if (!["command", "start", "stop", "module-worker", "module-worker-error"].includes(message.type)) {
      this.reject(client, "unsupported message type", message.requestId);
      return;
    }

    try {
      const result = await this.handleRequest(client, message);
      client.port.postMessage({ type: "response", requestId: message.requestId, ...result });
    } catch (error) {
      client.port.postMessage({
        type: "response",
        requestId: message.requestId,
        error: error instanceof Error ? error.message : String(error),
      });
    }
  }

  reject(client, reason, requestId) {
    const rejection = {
      clientId: client.id,
      role: client.role,
      message: reason,
      at: new Date().toISOString(),
    };
    this.onSecurityEvent(rejection);
    client.port.postMessage({ type: "rejected", requestId, ...rejection });
  }

  principals() {
    return [...this.clients.values()].map(({ id, role, connectedAt }) => ({
      id,
      role,
      connectedAt,
    }));
  }

  publish(event) {
    for (const client of this.clients.values()) {
      if (client.subscribed) client.port.postMessage({ type: "event", event });
    }
  }
}
