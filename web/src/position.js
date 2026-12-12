// This eval owns a private draft. Keep pointer motion in screen space until
// converting to image coordinates; neither the pipeline nor the DOM behind the
// modal changes during a gesture.
const [url, pipeline, step] = await dioxus.recv();
const dialog = document.querySelector('.position-editor');
const find = selector => dialog.querySelector(selector);
const frame = find('.position-frame');
const apply = find('#apply-position');
const crop = step.op === 'crop';
const choice = find('#box-choice');
const ratio = find('#crop-ratio');
const fields = Array.from(dialog.querySelectorAll('.position-field'), field => ({
    input: field.querySelector('input'), unit: field.querySelector('select'),
}));
const clamp = (v, min, max) => Math.max(min, Math.min(v, max));
const round = v => Math.round(v * 1e5) / 1e5;
const closed = new Promise(resolve => {
    dialog.addEventListener('close', () => resolve({ Ok: dialog.returnValue === 'apply' ? step : null }), { once: true });
});
dialog.showModal();
find('#cancel-position').onclick = () => dialog.close();
clearTimeout(window.imgpipeIdle);
const worker = window.imgpipeWorker ??= new Worker('/worker.js', { type: 'module' });
let pending = 0;
function request(message) {
    return new Promise((resolve, reject) => {
        const { port1, port2 } = new MessageChannel();
        pending++;
        port1.onmessage = ({ data }) => {
            port1.close();
            pending--;
            if (data.error) reject(data.error);
            else resolve(data);
        };
        worker.postMessage(message, [port2]);
    });
}

function paint(canvas, width, height, pixels) {
    canvas.width = width;
    canvas.height = height;
    const data = new ImageData(new Uint8ClampedArray(pixels.buffer), width, height);
    canvas.getContext('2d').putImageData(data, 0, 0);
}

async function setup() {
    const { width, height, pixels } = await request({ url, pipeline, format: 'canvas' });
    if (!dialog.open) return;
    const dimensions = [width, height, width, height];
    paint(find('.position-base'), width, height, pixels);
    frame.style.setProperty('--ratio', `${width}/${height}`);
    find('.position-source').textContent = `Step input · ${width} × ${height} px`;

    // Work in source pixels, keeping the original unit of each crop field.
    const boxes = Array.from(dialog.querySelectorAll('.selection'), (element, i) => {
        const item = crop ? step : step.boxes[i];
        const units = item.rect.map(v => crop && typeof v === 'string' ? '%' : 'px');
        const rect = item.rect.map((v, k) => Math.round(!crop ? v * dimensions[k]
            : units[k] === '%' ? parseFloat(v) * dimensions[k] / 100 : v));
        rect[0] = clamp(rect[0], 0, width - 1);
        rect[1] = clamp(rect[1], 0, height - 1);
        rect[2] = clamp(rect[2], 1, width - rect[0]);
        rect[3] = clamp(rect[3], 1, height - rect[1]);
        const canvas = document.createElement('canvas');
        if (!crop) find('.position-layers').append(canvas);
        return { element, item, units, rect, canvas, version: 0 };
    });
    let active = boxes[0];
    let aspect = 0;
    let drag;

    function syncFields() {
        fields.forEach(({ input, unit }, i) => {
            unit.value = active.units[i];
            const percent = unit.value === '%';
            input.value = percent ? round(100 * active.rect[i] / dimensions[i]) : active.rect[i];
            input.min = i < 2 ? 0 : percent ? 0.00001 : 1;
            input.max = percent ? 100 : dimensions[i];
        });
    }

    function place(element, [x, y, w, h]) {
        Object.assign(element.style, {
            left: `${x / width * 100}%`, top: `${y / height * 100}%`,
            width: `${w / width * 100}%`, height: `${h / height * 100}%`,
        });
    }

    function display(box, sync = true) {
        place(box.element, box.rect);
        if (box.layer) {
            const [x, y, w, h] = box.rect;
            const [dx, dy, dw, dh] = box.layer;
            place(box.canvas, [x + dx * w, y + dy * h, dw * w, dh * h]);
        }
        if (sync && box === active) syncFields();
    }

    // The tight glyph layer follows the box via CSS. Ask imgpipe to lay out
    // again after resizing, or on release to refresh any clipped glyphs.
    async function rasterize(box) {
        const version = ++box.version;
        const [x, y, w, h] = box.rect;
        const data = await request({ textBox: box.item });
        if (!dialog.open || version !== box.version) return;
        box.canvas.hidden = !!data.empty;
        if (data.empty) return;
        const [left, top, cw, ch] = data.bounds;
        paint(box.canvas, cw, ch, data.pixels);
        box.layer = [(left - x) / w, (top - y) / h, cw / w, ch / h];
        display(box, false);
    }

    function refresh(box, delay = 0) {
        if (crop) return;
        clearTimeout(box.timer);
        box.timer = setTimeout(() => rasterize(box).catch(fail), delay);
    }

    function update(rect) {
        const previous = active.rect;
        active.rect = rect;
        active.item.rect = rect.map((v, i) => {
            // Preserve untouched fractional coordinates when moving a box.
            const old = active.item.rect[i];
            if (v === previous[i] && (!crop || (typeof old === 'string') === (active.units[i] === '%'))) return old;
            if (!crop) return v / dimensions[i];
            return active.units[i] === '%' ? `${round(100 * v / dimensions[i])}%` : v;
        });
        display(active);
    }

    function select(box) {
        active = box;
        for (const other of boxes) other.element.classList.toggle('selected', other === box);
        if (choice) choice.value = boxes.indexOf(box);
        syncFields();
    }

    function fit(w, h, byHeight = false, maxW = width, maxH = height, constraint = aspect) {
        if (constraint) {
            w = Math.min(maxW, maxH * constraint, byHeight ? h * constraint : w);
            h = w / constraint;
        }
        return [clamp(Math.round(w), 1, maxW), clamp(Math.round(h), 1, maxH)];
    }

    function move(x, y, w, h, snap = false) {
        const point = [x, y];
        for (const [i, guide] of [find('.vertical'), find('.horizontal')].entries()) {
            const max = dimensions[i] - [w, h][i];
            let v = clamp(Math.round(point[i]), 0, max);
            guide.hidden = true;
            if (snap) {
                const tolerance = 6 * dimensions[i] / [frame.clientWidth, frame.clientHeight][i];
                const nearest = [max / 2, 0, max].sort((a,b) => Math.abs(a-v) - Math.abs(b-v))[0];
                if (Math.abs(nearest - v) <= tolerance) {
                    v = Math.round(nearest);
                    guide.style[i ? 'top' : 'left'] = nearest === max / 2 ? '50%' : nearest === 0 ? '0%' : '100%';
                    guide.hidden = false;
                }
            }
            point[i] = v;
        }
        update([...point, w, h]);
    }

    function resize([x,y,w,h], edge, dx, dy, shift) {
        // Use the pointer-down rectangle, never the rounded result of a previous move.
        const constraint = aspect || (crop && shift ? w / h : 0);
        const west = edge.includes('w'), north = edge.includes('n');
        const across = west || edge.includes('e'), down = north || edge.includes('s');
        const anchorX = west ? x+w : x, anchorY = north ? y+h : y;
        const byHeight = !across || (down && Math.abs(dy) * constraint > Math.abs(dx));
        const [nw, nh] = fit(w + (across ? west ? -dx : dx : 0), h + (down ? north ? -dy : dy : 0),
            byHeight, west ? anchorX : width - x, north ? anchorY : height - y, constraint);
        update([west ? anchorX - nw : x, north ? anchorY - nh : y, nw, nh]);
        refresh(active, 100);
    }

    for (const box of boxes) {
        const el = box.element;
        display(box);
        el.onfocus = () => select(box);
        el.onpointerdown = event => {
            if (drag || event.button !== 0) return;
            event.preventDefault();
            el.focus({ preventScroll: true });
            select(box);
            el.setPointerCapture(event.pointerId);
            drag = { id: event.pointerId, rect: box.rect, edge: event.target.dataset.edge,
                x: event.clientX, y: event.clientY, bounds: frame.getBoundingClientRect() };
        };
        el.onpointermove = event => {
            if (drag?.id !== event.pointerId) return;
            const dx = (event.clientX - drag.x) * width / drag.bounds.width;
            const dy = (event.clientY - drag.y) * height / drag.bounds.height;
            const [x,y,w,h] = drag.rect;
            if (drag.edge) {
                drag.dx = dx;
                drag.dy = dy;
                resize(drag.rect, drag.edge, dx, dy, event.shiftKey);
            } else move(x + dx, y + dy, w, h, !event.altKey);
        };
        el.onlostpointercapture = event => {
            if (drag?.id !== event.pointerId) return;
            drag = null;
            find('.vertical').hidden = find('.horizontal').hidden = true;
            refresh(box);
        };
        el.onkeydown = event => {
            const delta = {ArrowLeft:[-1,0], ArrowRight:[1,0], ArrowUp:[0,-1], ArrowDown:[0,1]}[event.key];
            if (!delta) return;
            event.preventDefault();
            const [x,y,w,h] = box.rect;
            const n = event.shiftKey ? 10 : 1;
            move(x + delta[0]*n, y + delta[1]*n, w, h);
            refresh(box, 80);
        };
    }

    if (choice) choice.onchange = () => select(boxes[choice.value]);
    if (ratio) ratio.onchange = () => {
        const fixed = ratio.value === 'Fixed size';
        frame.classList.toggle('fixed-size', fixed);
        const [a,b] = ratio.value.split(':').map(Number);
        aspect = ratio.value === 'Original' ? width / height : (a / b || 0);
        for (const field of fields.slice(2)) field.unit.disabled = fixed;
        if (fixed) active.units[2] = active.units[3] = 'px';
        const [x,y,w,h] = active.rect;
        const [nw, nh] = fit(Math.min(w, h * aspect || w), h);
        move(x + (w - nw)/2, y + (h - nh)/2, nw, nh);
    };
    fields.forEach(({input,unit}, i) => {
        unit.onchange = () => {
            active.units[i] = unit.value;
            update(active.rect);
        };
        input.onchange = () => {
            if (!Number.isFinite(input.valueAsNumber)) return syncFields();
            const rect = active.rect.slice();
            rect[i] = input.valueAsNumber * (unit.value === '%' ? dimensions[i]/100 : 1);
            move(rect[0], rect[1], ...fit(rect[2], rect[3], i === 3));
            refresh(active);
        };
    });

    if (!crop) {
        for (const box of boxes) {
            if (!dialog.open) return;
            await rasterize(box);
        }
    }
    select(active);
    frame.hidden = false;
    find('.loading').hidden = true;
    find('fieldset').disabled = false;
    apply.disabled = false;
    apply.onclick = () => dialog.close('apply');
    active.element.focus();
    dialog.onkeydown = dialog.onkeyup = event => {
        if (event.key === 'Shift' && !event.repeat && crop && !aspect && drag?.edge && drag.dx !== undefined) {
            resize(drag.rect, drag.edge, drag.dx, drag.dy, event.shiftKey);
        }
        if (event.type !== 'keydown') return;
        if (event.key === 'Enter' && !event.target.matches('button,select')) {
            event.preventDefault();
            event.target.blur();
            apply.click();
        }
    };
    return () => boxes.forEach(box => clearTimeout(box.timer));
}

let failure;
function fail(error) {
    failure = String(error);
    dialog.close();
}
worker.onerror = () => fail('Could not load the step input.');
let cleanup;
setup().then(fn => cleanup = fn).catch(fail);
const result = await closed;
cleanup?.();
worker.onerror = null;
if (pending || failure) {
    worker.terminate();
    window.imgpipeWorker = null;
} else {
    window.imgpipeIdle = setTimeout(() => {
        worker.terminate();
        window.imgpipeWorker = null;
    }, 60_000);
}
return failure ? { Err: failure } : result;
