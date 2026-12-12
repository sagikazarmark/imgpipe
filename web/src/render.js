// document::eval channel: only URLs and metadata cross the Dioxus boundary.
const [url, pipeline, format] = await dioxus.recv();
let worker;
try {
    let image = await (await fetch(url)).blob();
    if (pipeline !== null) {
        // A fresh worker releases the entire wasm heap after each large render.
        worker = new Worker('/worker.js', { type: 'module' });
        image = await new Promise((resolve, reject) => {
            worker.onerror = () => reject('Image worker failed. Try a smaller image or reload.');
            worker.onmessage = ({ data }) => data.error ? reject(data.error) : resolve(data.output);
            worker.postMessage({ image, pipeline, format });
        });
    }
    const bitmap = await createImageBitmap(image);
    const { width, height } = bitmap;
    bitmap.close();
    return { Ok: { url: pipeline === null ? url : URL.createObjectURL(image), width, height, size: image.size } };
} catch (error) {
    return { Err: String(error) };
} finally {
    worker?.terminate();
}
