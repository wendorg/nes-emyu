import init, { Console } from './nes_web.js';
const ready = init();
let machine;
const header = 'frame,pad0,pad1,rgba_sha256,pcm_sha256';
async function hash(bytes) {
    const digest = await crypto.subtle.digest('SHA-256', new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength).slice());
    return Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, '0')).join('');
}
async function replay(rom, csv) {
    const lines = csv.trim().split(/\r?\n/);
    if (lines.shift() !== header || lines.length !== 600)
        throw Error('T7 CSV 形式エラー');
    const test = new Console(rom);
    const output = [header];
    let mismatch = 0;
    try {
        for (const [i, line] of lines.entries()) {
            const [n, a, b] = line.split(',').map(Number);
            if (n !== i + 1 || ![a, b].every(x => Number.isInteger(x) && x >= 0 && x <= 255))
                throw Error('入力エラー frame ' + (i + 1));
            test.frame(a, b);
            const row = [n, a, b, await hash(test.rgba()), await hash(test.pcm())].join(',');
            if (line !== row)
                mismatch++;
            output.push(row);
        }
        return { csv: output.join('\n') + '\n', mismatch, sha: await hash(rom) };
    }
    finally {
        test.free();
    }
}
self.onmessage = async ({ data: m }) => {
    const send = (result, transfer = []) => self.postMessage({ ...result, id: m.id }, { transfer });
    try {
        await ready;
        if (m.csv !== undefined)
            return send(await replay(m.rom, m.csv));
        if (m.rom) {
            const next = new Console(m.rom);
            machine?.free();
            machine = next;
            return send({ loaded: true });
        }
        if (m.reset)
            return machine?.reset();
        if (!machine)
            throw Error('ROM 未選択');
        machine.frame(m.pad, 0);
        const rgba = machine.rgba(), pcm = machine.pcm();
        send({ rgba, pcm }, [rgba.buffer, pcm.buffer]);
    }
    catch (e) {
        send({ error: String(e) });
    }
};
