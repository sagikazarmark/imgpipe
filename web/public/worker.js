import init, { Engine } from './engine/engine.js';

const ready = init({ module_or_path: '/engine/engine_bg.wasm' }).then(() => new Engine());
self.onmessage = async ({ data, ports: [reply] }) => {
    try {
        (await ready).handle(data, reply);
    } catch (error) {
        reply.postMessage({ Error: String(error) });
    }
};
