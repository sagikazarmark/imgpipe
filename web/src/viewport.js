const stage = document.querySelector('.stage');
const view = stage.querySelector('.viewport');
const frame = view.querySelector('.frame');

// Files are protected until drop. Inspect types so dragging a pipeline step
// across the preview never activates the upload target.
let dropTimeout;
function hideDropTarget() {
    clearTimeout(dropTimeout);
    stage.removeAttribute('data-dropping');
}
stage.ondragenter = stage.ondragover = event => {
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = 'copy';
    stage.toggleAttribute('data-dropping', true);
    // Cancelled external drags can stop sending dragover without a dragleave.
    clearTimeout(dropTimeout);
    dropTimeout = setTimeout(hideDropTarget, 1000);
};
stage.ondragleave = event => {
    if (!stage.contains(event.relatedTarget)) hideDropTarget();
};
stage.addEventListener('drop', hideDropTarget);

// Remember the image point at the center, not a scroll offset in CSS pixels.
// Ignore scroll events caused by the browser clamping offsets during layout.
let x = .5, y = .5, width, height;
view.onscroll = () => {
    if (frame.offsetWidth !== width || frame.offsetHeight !== height) return;
    x = width > view.clientWidth ? (view.scrollLeft + view.clientWidth / 2) / width : .5;
    y = height > view.clientHeight ? (view.scrollTop + view.clientHeight / 2) / height : .5;
};
const resize = new ResizeObserver(() => {
    width = frame.offsetWidth;
    height = frame.offsetHeight;
    if (width <= view.clientWidth) x = .5;
    if (height <= view.clientHeight) y = .5;
    view.scrollTo(width * x - view.clientWidth / 2, height * y - view.clientHeight / 2);
    view.toggleAttribute('data-pannable', view.scrollWidth > view.clientWidth || view.scrollHeight > view.clientHeight);
});
resize.observe(frame);
resize.observe(view);

// Native scrolling handles touch, keyboard and trackpads. Add grab-to-pan for mice.
let drag;
view.onpointerdown = event => {
    if (event.pointerType === 'touch' || event.button !== 0 || !view.hasAttribute('data-pannable')) return;
    view.setPointerCapture(event.pointerId);
    drag = { id: event.pointerId, left: view.scrollLeft + event.clientX, top: view.scrollTop + event.clientY };
};
view.onpointermove = event => {
    if (drag?.id === event.pointerId) view.scrollTo(drag.left - event.clientX, drag.top - event.clientY);
};
view.onlostpointercapture = () => { drag = null; };
