/// <reference lib="webworker" />
// Fetches, unpacks and parses mesh bundles off the main thread, so a busy page never stalls the download and builds
// only what arrives. A bundle may arrive gzipped (as the bake stores it) or already unzipped by a server that sent it
// with a content encoding.
import {CELL_KINDS, type BundleCells, type BundleRequest} from "./bundleLoader";
import {cellBuffers, parseCell} from "./cellParse";

const BUNDLE_MAGIC = 0x52534342;
const BUNDLE_FORMAT = 1;
const GZIP_MAGIC = 0x1f8b;

declare const self: DedicatedWorkerGlobalScope;

/** `head`, then the rest of what `rest` reads, as one stream. */
function prefixed(head: Uint8Array, rest: ReadableStreamDefaultReader<Uint8Array>): ReadableStream<Uint8Array> {
    let pending: Uint8Array | null = head;
    return new ReadableStream<Uint8Array>({
        async pull(c) {
            if (pending) {
                c.enqueue(pending);
                pending = null;
                return;
            }
            const r = await rest.read();
            if (r.done) c.close();
            else c.enqueue(r.value);
        },
        cancel(why) {
            return rest.cancel(why);
        },
    });
}

const aborts = new Map<string, AbortController>();

self.onmessage = (e: MessageEvent<BundleRequest>) => {
    const {url, rawBytes, worldWidthUnits = 0, corners = [], cancel} = e.data;
    if (cancel) {
        aborts.get(url)?.abort();
        return;
    }
    const abort = new AbortController();
    aborts.set(url, abort);
    const at = new Map(corners.map(([a, b, x, z]) => [a * 256 + b, [x, z] as const]));
    load(url, rawBytes, worldWidthUnits, at, abort.signal)
        .catch((err: unknown) => {
            const msg: BundleCells = {
                url,
                cells: [],
                done: true,
                error: err instanceof Error ? err.message : String(err),
            };
            self.postMessage(msg);
        })
        .finally(() => aborts.delete(url));
};

async function load(
    url: string,
    rawBytes: number,
    worldWidthUnits: number,
    corners: Map<number, readonly [number, number]>,
    signal: AbortSignal,
): Promise<void> {
    const res = await fetch(url, {signal});
    if (!res.ok || !res.body) throw new Error(`${res.status}`);
    const body = res.body.getReader();
    const first = await body.read();
    if (first.done) throw new Error("empty bundle");
    const head = first.value;
    const whole = prefixed(head, body);
    const gzipped = head.length >= 2 && ((head[0] << 8) | head[1]) === GZIP_MAGIC;
    const reader = (
        gzipped ? whole.pipeThrough(new DecompressionStream("gzip") as TransformStream<Uint8Array, Uint8Array>) : whole
    ).getReader();

    let buf = new Uint8Array(Math.max(rawBytes, 1 << 16));
    let have = 0;
    let entries: {a: number; b: number; kind: number; off: number; len: number}[] | null = null;
    let next = 0;
    for (;;) {
        const r = await reader.read();
        if (!r.done) {
            if (have + r.value.length > buf.length) {
                const grown = new Uint8Array(Math.max(buf.length * 2, have + r.value.length));
                grown.set(buf.subarray(0, have));
                buf = grown;
            }
            buf.set(r.value, have);
            have += r.value.length;
        }
        const dv = new DataView(buf.buffer, 0, have);
        if (!entries && have >= 8) {
            if (dv.getUint32(0) !== BUNDLE_MAGIC) throw new Error("bad bundle magic");
            if (dv.getUint16(4) !== BUNDLE_FORMAT) throw new Error(`bundle format ${dv.getUint16(4)}`);
            const count = dv.getUint16(6);
            if (have >= 8 + count * 7) {
                entries = [];
                let off = 8 + count * 7;
                for (let i = 0; i < count; i++) {
                    const at = 8 + i * 7;
                    const len = dv.getUint32(at + 3);
                    entries.push({a: dv.getUint8(at), b: dv.getUint8(at + 1), kind: dv.getUint8(at + 2), off, len});
                    off += len;
                }
            }
        }
        if (entries) {
            const out: BundleCells["cells"] = [];
            const transfer: ArrayBuffer[] = [];
            while (next < entries.length && entries[next].off + entries[next].len <= have) {
                const en = entries[next++];
                const corner = corners.get(en.a * 256 + en.b);
                if (!corner) continue;
                const terrain = CELL_KINDS[en.kind] === "terrain";
                let cell;
                try {
                    cell = parseCell(
                        buf.subarray(en.off, en.off + en.len),
                        worldWidthUnits,
                        corner[0],
                        corner[1],
                        terrain,
                    );
                } catch (err) {
                    // Fetching the bundle again would only fail on it again: the rest of the bundle still builds.
                    console.warn(`[world3d] cell ${en.a},${en.b} kind ${en.kind} of ${url} unreadable:`, err);
                    continue;
                }
                out.push({a: en.a, b: en.b, kind: en.kind, cell});
                transfer.push(...cellBuffers(cell));
            }
            const done = next === entries.length;
            if (out.length > 0 || done) {
                const msg: BundleCells = {url, cells: out, done};
                self.postMessage(msg, transfer);
            }
            if (done) return;
        }
        if (r.done) throw new Error(`bundle cut short at ${have} bytes`);
    }
}
