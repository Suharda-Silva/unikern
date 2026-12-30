let timer = null;
let hostPort = null;

function send(message) {
  (hostPort || self).postMessage(message);
}

self.onmessage = event => {
  const data = event.data || {};

  if (data.type === "start") {
    if (data.id !== 1) {
      throw new Error(`module-host only implements clock module 1, received ${data.id}`);
    }
    hostPort = data.port || null;
    hostPort?.start();
    send({ type: "ready", id: data.id });
    send({ type: "log", message: "clock service online" });
    timer = setInterval(() => {
      send({ type: "log", message: `tick ${new Date().toISOString()}` });
    }, 15000);
  }

  if (data.type === "stop") {
    if (timer) clearInterval(timer);
    timer = null;
    hostPort?.close();
    self.close();
  }
};
