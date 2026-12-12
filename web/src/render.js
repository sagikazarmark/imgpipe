// document::eval channel: only URLs and metadata cross the Dioxus boundary.
const [url, pipeline, format] = await dioxus.recv();
// Studio serializes jobs. Keep the module warm across edits but release its
// high-water-mark wasm heap on source replacement, errors and inactivity.
// Inspect the candidate without touching the displayed image or its worker.
if (pipeline === null) {
    try {
        const image = await (await fetch(url)).blob();
        const bitmap = await createImageBitmap(image);
        const { width, height } = bitmap;
        bitmap.close();
        if (width * height > 32_000_000) throw 'Choose an image up to 32 megapixels.';
        dioxus.send({ Done: { url, width, height, size: image.size } });
    } catch (error) {
        dioxus.send({ Error: String(error) });
    }
    return;
}
const reset = () => {
    window.imgpipeWorker?.terminate();
    window.imgpipeWorker = null;
};
clearTimeout(window.imgpipeIdle);
try {
    const worker = window.imgpipeWorker ??= new Worker('/worker.js', { type: 'module' });
    let painted = false;
    let painting;
    const { output, width, height } = await new Promise((resolve, reject) => {
        worker.onerror = () => reject('Image worker failed. Try a smaller image or reload.');
        worker.onmessage = ({ data }) => {
            if (data.error) return reject(data.error);
            if (!data.pixels) return resolve(data);
            const canvas = document.querySelector('#lossless-preview');
            const context = canvas?.getContext('2d');
            if (!context) return;
            dioxus.send({ Preview: [data.width, data.height] });
            painting = dioxus.recv().then(accept => {
                if (!accept) return;
                canvas.width = data.width;
                canvas.height = data.height;
                const pixels = new Uint8ClampedArray(data.pixels.buffer);
                context.putImageData(new ImageData(pixels, data.width, data.height), 0, 0);
                painted = true;
            });
        };
        worker.postMessage({ url, pipeline, format });
    });
    await painting;
    worker.onmessage = worker.onerror = null;
    window.imgpipeIdle = setTimeout(reset, 60_000);
    dioxus.send({ Done: { url: URL.createObjectURL(output), width, height, size: output.size, painted } });
} catch (error) {
    reset();
    dioxus.send({ Error: String(error) });
}
