// Worker script for running optimizer in a dedicated Web Worker
// This needs to be a module worker

import init, { optimize_json } from './pkg/optimizer_worker.js';

let ready = false;
let startupError = null;

const initialized = init()
  .then(() => {
    ready = true;
    self.postMessage({ type: "ready" });
  })
  .catch((error) => {
    startupError = String(error);
    self.postMessage({ type: "startup_error", error: startupError });
  });

self.onmessage = async (event) => {
  const request = event.data;

  if (request?.type !== "optimize") {
    return;
  }

  await initialized;

  if (!ready) {
    self.postMessage({
      type: "error",
      request_id: request.request_id,
      error: startupError ?? "Le moteur WASM n'a pas demarre."
    });
    return;
  }

  try {
    const responseJson = optimize_json(JSON.stringify(request));
    self.postMessage(JSON.parse(responseJson));
  } catch (error) {
    self.postMessage({
      type: "error",
      request_id: request.request_id,
      error: String(error)
    });
  }
};
