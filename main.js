"use strict";
const get = (id) => document.getElementById(id);
const play = get('play'), reset = get('reset');
const file = get('rom'), test = get('test');
const mute = get('mute'), info = get('info');
const canvas = get('screen'), ctx = canvas.getContext('2d');
const worker = new Worker('./worker.js', { type: 'module' });
const touches = new Map();
let keys = 0, epoch = 0, job = 0, running = false, pending = false;
let rom, candidate;
let audio, node;
let queued = 0, deadline = 0, latest;
const pad = get('pad');
function mask() {
    const bits = [...touches.values()].reduce((a, b) => a | b, keys);
    for (const el of Array.from(pad.querySelectorAll('button')))
        el.classList.toggle('down', !!(Number(el.dataset.bit) & bits));
    return bits;
}
function move(e) {
    if (!running || !pad.hasPointerCapture(e.pointerId))
        return;
    touches.set(e.pointerId, Number(document.elementFromPoint(e.clientX, e.clientY)?.dataset.bit) || 0);
    mask();
}
pad.onpointerdown = e => { pad.setPointerCapture(e.pointerId); move(e); };
pad.onpointermove = move;
pad.onpointerup = pad.onpointercancel = pad.onlostpointercapture = e => { touches.delete(e.pointerId); mask(); };
window.onkeydown = window.onkeyup = e => {
    const i = ['KeyX', 'KeyZ', 'ShiftRight', 'Enter', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].indexOf(e.code);
    if (!running || i < 0)
        return;
    e.preventDefault();
    keys = e.type === 'keydown' ? keys | 1 << i : keys & ~(1 << i);
    mask();
};
window.onblur = () => { touches.clear(); keys = 0; mask(); };
function controls(busy = false) {
    file.disabled = busy;
    reset.disabled = test.disabled = busy || !rom;
    play.disabled = busy || !rom;
    mute.disabled = busy || running;
    play.textContent = running ? '一時停止' : '開始 / 再開';
}
function pause(reason = '停止中') {
    epoch++;
    running = pending = false;
    touches.clear();
    keys = queued = 0;
    mask();
    latest = undefined;
    node?.port.postMessage(null);
    node?.disconnect();
    node = undefined;
    void audio?.close();
    audio = undefined;
    info.textContent = reason;
    controls(!!job);
}
document.onvisibilitychange = () => { if (document.hidden)
    pause(); };
window.onpagehide = () => pause();
function pump() {
    if (!running || pending || (node ? queued >= 1920 : performance.now() < deadline))
        return;
    pending = true;
    worker.postMessage({ id: epoch, pad: mask() });
}
function paint() {
    if (latest) {
        ctx.putImageData(latest, 0, 0);
        latest = undefined;
    }
    if (!node)
        pump();
    requestAnimationFrame(paint);
}
paint();
play.onclick = async () => {
    if (running)
        return pause();
    const id = ++epoch;
    controls(true);
    try {
        if (!mute.checked) {
            const ac = audio = new AudioContext();
            await ac.resume();
            if (epoch !== id)
                return;
            await ac.audioWorklet.addModule('./sound.js');
            if (epoch !== id)
                return;
            if (ac.state !== 'running')
                throw Error('音声中断');
            ac.onstatechange = () => { if (epoch === id && ac.state !== 'running')
                pause('音声中断'); };
            node = new AudioWorkletNode(ac, 'pcm', { numberOfInputs: 0, outputChannelCount: [1] });
            node.onprocessorerror = () => { if (epoch === id)
                pause('音声エラー'); };
            node.port.onmessage = ({ data }) => {
                if (epoch !== id)
                    return;
                queued -= data.used;
                get('misses').textContent = String(data.misses);
                pump();
            };
            node.connect(ac.destination);
        }
        running = true;
        deadline = performance.now();
        info.textContent = '再生中';
        controls();
        pump();
    }
    catch (e) {
        if (epoch === id)
            pause(String(e) + '（無音でも再生できます）');
    }
};
reset.onclick = () => { pause(); worker.postMessage({ reset: true }); ctx.clearRect(0, 0, 256, 240); };
file.onchange = test.onchange = async (e) => {
    const input = e.target, f = input.files?.[0];
    if (!f)
        return;
    input.value = '';
    pause('処理中…');
    job = -epoch;
    controls(true);
    try {
        if (input === file) {
            if (f.size > 40976)
                throw Error('長さ不一致');
            candidate = new Uint8Array(await f.arrayBuffer());
            worker.postMessage({ id: job, rom: candidate });
        }
        else {
            if (f.size > 150000)
                throw Error('CSV サイズ超過');
            worker.postMessage({ id: job, rom, csv: await f.text() });
        }
    }
    catch (e) {
        job = 0;
        pause(String(e));
    }
};
worker.onerror = () => { job = 0; rom = undefined; pause('Worker エラー。再読み込みしてください'); };
worker.onmessage = ({ data: m }) => {
    if (job && m.id === job) {
        job = 0;
        if (m.loaded) {
            rom = candidate;
            ctx.clearRect(0, 0, 256, 240);
            get('download').hidden = true;
        }
        candidate = undefined;
        if (m.csv) {
            const link = get('download');
            URL.revokeObjectURL(link.href);
            link.href = URL.createObjectURL(new Blob([m.csv], { type: 'text/csv' }));
            link.hidden = false;
            link.title = m.sha;
        }
        pause(m.error || (m.loaded ? '準備完了' : '不一致 ' + m.mismatch + ' / 600'));
        return;
    }
    if (m.id !== epoch || !running)
        return;
    if (m.error)
        return pause(m.error);
    pending = false;
    latest = new ImageData(new Uint8ClampedArray(m.rgba.buffer), 256, 240);
    if (node) {
        queued += m.pcm.length;
        node.port.postMessage(m.pcm, [m.pcm.buffer]);
    }
    else
        deadline += m.pcm.length / 48;
    pump();
};
controls();

async function demo() {
    controls(true);
    try {
        const res = await fetch('./scale.nes');
        if (!res.ok) throw Error();
        const files = new DataTransfer();
        files.items.add(new File([await res.blob()], 'scale.nes'));
        file.files = files.files;
        file.dispatchEvent(new Event('change'));
    } catch {
        pause('ROM を選択してください');
    }
}
demo();
