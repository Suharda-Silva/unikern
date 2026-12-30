let timer = null;

self.onmessage = event => {
  const data = event.data || {};

  if (data.type === "start") {
    if (data.id !== 1) {
      throw new Error(`module-host only implements clock module 1, received ${data.id}`);
    }
    self.postMessage({ type: "ready", id: data.id });
    self.postMessage({ type: "log", message: "clock service online" });
    timer = setInterval(() => {
      self.postMessage({ type: "log", message: `tick ${new Date().toISOString()}` });
    }, 15000);
  }

  if (data.type === "stop") {
    if (timer) clearInterval(timer);
    timer = null;
    self.close();
  }
};
