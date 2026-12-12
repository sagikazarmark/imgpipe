import init, { Renderer } from './engine/engine.js';

let source, renderer, lastPipeline, frame;

self.onmessage = async ({ data: { url, pipeline, format, textBox }, ports }) => {
    // Interactive requests use a private reply channel. Closing the dialog
    // cannot deliver a late layer to the regular preview handler.
    const reply = ports[0] ?? self;
    try {
        // dx can inline the JS module into worker.js, changing import.meta.url.
        await init({ module_or_path: '/engine/engine_bg.wasm' });
        if (textBox) {
            const layer = renderer.text_layer(frame, JSON.stringify(textBox));
            if (!layer) return reply.postMessage({ empty: true });
            const bounds = layer.bounds();
            const pixels = layer.pixels();
            return reply.postMessage({ bounds, pixels }, [pixels.buffer]);
        }
        if (url !== source || pipeline !== lastPipeline || !frame) {
            frame?.free();
            frame = null;
            if (source !== url) {
                const response = await fetch(url);
                if (!response.ok) throw new Error('Cannot read source image');
                renderer?.free();
                renderer = new Renderer(new Uint8Array(await response.arrayBuffer()));
                source = url;
            }
            frame = renderer.render(pipeline);
            lastPipeline = pipeline;
        }
        const width = frame.width(), height = frame.height();
        if (format === 'canvas') {
            const pixels = frame.pixels();
            return reply.postMessage({ width, height, pixels }, [pixels.buffer]);
        }
        // Lossless pixels can be displayed before compression finishes. Bound the
        // extra canvas memory; JPEG must show the actual compressed result.
        if (format !== 'jpeg' && width * height <= 8_000_000) {
            const pixels = frame.pixels();
            self.postMessage({ width, height, pixels }, [pixels.buffer]);
        }
        const output = new Blob([renderer.encode(frame, format)], { type: `image/${format}` });
        self.postMessage({ output, width, height });
    } catch (error) {
        reply.postMessage({ error: String(error) });
    }
};
