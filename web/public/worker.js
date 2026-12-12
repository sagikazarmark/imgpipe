import init, { render } from './engine/engine.js';

self.onmessage = async ({ data: { image, pipeline, format } }) => {
    try {
        // dx can inline the JS module into worker.js, changing import.meta.url.
        await init({ module_or_path: '/engine/engine_bg.wasm' });
        const bytes = new Uint8Array(await image.arrayBuffer());
        const result = render(bytes, pipeline, format);
        self.postMessage({ output: new Blob([result], { type: `image/${format}` }) });
    } catch (error) {
        self.postMessage({ error: String(error) });
    }
};
