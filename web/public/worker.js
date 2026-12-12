import init, { Engine } from './engine/engine.js';

const ready = init({ module_or_path: '/engine/engine_bg.wasm' }).then(() => new Engine());
self.onmessage = async ({ data, ports: [reply] }) => {
    let engine;
    try {
        engine = await ready;
        engine.handle(data, reply);
    } catch (error) {
        // Startup failures and WASM traps invalidate the entire worker.
        if (!engine || error instanceof WebAssembly.RuntimeError) {
            self.reportError(error);
        } else {
            reply.postMessage({ Error: String(error) });
        }
    }
};
