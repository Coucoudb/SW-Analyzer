// Worker script for running optimizer in a dedicated Web Worker
// This needs to be a module worker

import init, { optimize_json } from './pkg/optimizer_worker.js';

let ready = false;
let initializedPromise = null;

function postReady() {
  self.postMessage({
    type: "ready",
    version: 1,
  });
}

function postError(requestId, error) {
  self.postMessage({
    type: "error",
    version: 1,
    request_id: requestId ?? null,
    error: String(error),
  });
}

initializedPromise = init()
  .then(() => {
    ready = true;
    postReady();
  })
  .catch((error) => {
    postError(null, `Initialisation WASM impossible : ${error}`);
  });

self.onmessage = async (event) => {
  const request = event.data;

  if (request?.type !== "optimize") {
    postError(request?.request_id, "Type de message non pris en charge");
    return;
  }

  await initializedPromise;

  if (!ready) {
    postError(request.request_id, "Le moteur WASM n'a pas démarré.");
    return;
  }

  try {
    const responseJson = optimize_json(JSON.stringify(request.params));
    const response = JSON.parse(responseJson);
    response.type = "result";
    response.request_id = request.request_id;
    self.postMessage(response);
  } catch (error) {
    postError(request.request_id, error);
  }
};
