const panel = document.querySelector('.preview');
// Files are protected until drop. Inspect types so dragging a pipeline step
// across the preview never activates the upload target.
let dropTimeout;
function hideDropTarget() {
    clearTimeout(dropTimeout);
    panel.removeAttribute('data-dropping');
}
panel.ondragenter = panel.ondragover = event => {
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = 'copy';
    panel.toggleAttribute('data-dropping', true);
    // Cancelled external drags can stop sending dragover without a dragleave.
    clearTimeout(dropTimeout);
    dropTimeout = setTimeout(hideDropTarget, 1000);
};
panel.ondragleave = event => {
    if (!panel.contains(event.relatedTarget)) hideDropTarget();
};
panel.addEventListener('drop', hideDropTarget);
