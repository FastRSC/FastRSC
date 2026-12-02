// A baked cell file's geometry as plain arrays, which the bundle worker parses and hands over whole.

/** One texture's indexed triangles of a cell, x mirrored and y up, in world units. */
export interface CellGroup {
    /** The texture array's layer; -1 for untextured faces. */
    tex: number;
    position: Float32Array;
    /** A byte a vertex, the shader's 0 to 255. */
    shade: Uint8Array;
    /** Three bytes a vertex, the untextured colour; null for textured faces, which have none. */
    base: Uint8Array | null;
    /** Two a vertex, u and v in 512ths; null for untextured faces. */
    uv: Int16Array | null;
    index: Uint16Array;
}

/**
 * A parsed cell. A terrain cell's `heights` are its corner heights as `x, z, y` triples in corner coordinates, from
 * the unflattened grid where it has one (so things stand on a bridge deck rather than the water the mesh levels under
 * it), to be applied in order, a later one over an earlier; its `splits`, `x, z, main` triples per ground tile it
 * draws, 1 where the tile's top triangles share the main diagonal; its `tops`, `x, z, h00, h10, h11, h01, main` per
 * tile whose top, as drawn, leaves those corner heights. All three are null for any other kind.
 */
export interface ParsedCell {
    groups: CellGroup[];
    heights: Float32Array | null;
    splits: Int32Array | null;
    tops: Float32Array | null;
}

// A column of a cell file: n 16-bit values stored as zigzagged differences, n high bytes then n low bytes, into
// `out`, which reads them as i16 or u16.
function readColumn(bytes: Uint8Array, off: number, n: number, out: Int16Array | Uint16Array): void {
    let prev = 0;
    for (let i = 0; i < n; i++) {
        const z = (bytes[off + i] << 8) | bytes[off + n + i];
        prev = (prev + ((z >>> 1) ^ -(z & 1))) & 0xffff;
        out[i] = prev;
    }
}

/** A growable list of numbers, kept as one typed array. */
class Triples<T extends Float32Array | Int32Array> {
    private n = 0;
    private buf: T;
    private readonly make: (n: number) => T;

    constructor(buf: T, make: (n: number) => T) {
        this.buf = buf;
        this.make = make;
    }

    push(a: number, b: number, c: number): void {
        if (this.n + 3 > this.buf.length) {
            const grown = this.make(Math.max(this.buf.length * 2, 48));
            grown.set(this.buf);
            this.buf = grown;
        }
        this.buf[this.n++] = a;
        this.buf[this.n++] = b;
        this.buf[this.n++] = c;
    }

    done(): T {
        return this.buf.slice(0, this.n) as T;
    }
}

/**
 * One baked cell file, its corner `botX0`, `botZ0` in the bot's tiles, as indexed geometries per texture; `terrain`
 * collects its heights, splits and tops. Throws on a file of another format.
 */
export function parseCell(
    buf: ArrayBuffer | Uint8Array,
    worldWidthUnits: number,
    botX0: number,
    botZ0: number,
    terrain: boolean,
): ParsedCell {
    const bytes = buf instanceof Uint8Array ? buf : new Uint8Array(buf);
    const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    if (dv.getUint32(0) !== 0x52534333) throw new Error("bad cell magic");
    const version = dv.getUint16(4);
    if (version !== 4) throw new Error(`cell format ${version}`);
    const kind = dv.getUint8(7);
    const originX = botX0 * 128;
    const originZ = botZ0 * 128;
    const heights = terrain ? new Triples(new Float32Array(0), (n) => new Float32Array(n)) : null;
    const tiles = terrain && kind === 0 ? new Map<number, TileTriangle[]>() : null;
    const groupCount = dv.getUint16(16);
    let off = 18;
    const groups: CellGroup[] = [];
    for (let g = 0; g < groupCount; g++) {
        const tex = dv.getInt16(off);
        const n = dv.getInt32(off + 2);
        const m = dv.getInt32(off + 6);
        off += 10;
        const xs = new Int16Array(n);
        const ys = new Int16Array(n);
        const zs = new Int16Array(n);
        readColumn(bytes, off, n, xs);
        readColumn(bytes, off + 2 * n, n, ys);
        readColumn(bytes, off + 4 * n, n, zs);
        off += 6 * n;
        const position = new Float32Array(n * 3);
        for (let i = 0; i < n; i++) {
            const rawX = xs[i];
            const rawZ = zs[i];
            if (heights && rawX % 128 === 0 && rawZ % 128 === 0) {
                heights.push(botX0 + rawX / 128, botZ0 + rawZ / 128, -ys[i]);
            }
            position[i * 3] = worldWidthUnits - (rawX + originX);
            position[i * 3 + 1] = -ys[i];
            position[i * 3 + 2] = rawZ + originZ;
        }
        const shade = bytes.slice(off, off + n);
        off += n;
        const base = tex >= 0 ? null : bytes.slice(off, off + n * 3);
        off += n * 3;
        let uv: Int16Array | null = null;
        if (tex >= 0) {
            const us = new Int16Array(n);
            const vs = new Int16Array(n);
            readColumn(bytes, off, n, us);
            readColumn(bytes, off + 2 * n, n, vs);
            off += 4 * n;
            uv = new Int16Array(n * 2);
            for (let i = 0; i < n; i++) {
                uv[i * 2] = us[i];
                uv[i * 2 + 1] = vs[i];
            }
        }
        const index = new Uint16Array(m);
        readColumn(bytes, off, m, index);
        off += 2 * m;
        if (tiles) collectTiles(xs, ys, zs, index, botX0, botZ0, tiles);
        groups.push({tex, position, shade, base, uv, index});
    }
    if (heights && kind === 0) {
        const dim = dv.getUint16(off);
        off += 2;
        for (let i = 0; i < dim; i++) {
            for (let j = 0; j < dim; j++) {
                heights.push(botX0 + i, botZ0 + j, dv.getUint8(off++) * 3);
            }
        }
    }
    const heightsDone = heights?.done() ?? null;
    if (!heightsDone || !tiles) return {groups, heights: heightsDone, splits: null, tops: null};
    const {splits, tops} = tileSurfaces(tiles, heightsDone);
    return {groups, heights: heightsDone, splits, tops};
}

/** The buffers a parsed cell holds, to transfer it whole. */
export function cellBuffers(c: ParsedCell): ArrayBuffer[] {
    const out: ArrayBufferLike[] = [];
    for (const g of c.groups) {
        out.push(g.position.buffer, g.shade.buffer, g.index.buffer);
        if (g.base) out.push(g.base.buffer);
        if (g.uv) out.push(g.uv.buffer);
    }
    if (c.heights) out.push(c.heights.buffer);
    if (c.splits) out.push(c.splits.buffer);
    if (c.tops) out.push(c.tops.buffer);
    return out as ArrayBuffer[];
}

// One triangle of a ground tile: whether it lies along the main diagonal, and its height at each corner of the tile
// in the order 00, 10, 11, 01, NaN at the corner it leaves out.
interface TileTriangle {
    main: boolean;
    h: [number, number, number, number];
}

// Keys a tile or corner by its bot coordinates, which run from a little below 0 to the world's width.
const key = (x: number, z: number): number => (x + 4096) * 16384 + (z + 4096);

// The triangles spanning exactly one ground tile, by tile: what the client draws for the ground. The client splits a
// tile along the anti-diagonal unless a decoration's border runs the other way, and lays a second quad over a tile by
// a bridge, so a tile may have two layers.
function collectTiles(
    xs: Int16Array,
    ys: Int16Array,
    zs: Int16Array,
    index: Uint16Array,
    botX0: number,
    botZ0: number,
    sink: Map<number, TileTriangle[]>,
): void {
    for (let t = 0; t + 2 < index.length; t += 3) {
        let minX = Infinity;
        let minZ = Infinity;
        let maxX = -Infinity;
        let maxZ = -Infinity;
        let onCorners = true;
        for (let k = 0; k < 3; k++) {
            const rx = xs[index[t + k]];
            const rz = zs[index[t + k]];
            if (rx % 128 !== 0 || rz % 128 !== 0) {
                onCorners = false;
                break;
            }
            minX = Math.min(minX, rx);
            maxX = Math.max(maxX, rx);
            minZ = Math.min(minZ, rz);
            maxZ = Math.max(maxZ, rz);
        }
        if (!onCorners || maxX - minX !== 128 || maxZ - minZ !== 128) continue;
        const h: [number, number, number, number] = [NaN, NaN, NaN, NaN];
        for (let k = 0; k < 3; k++) {
            const v = index[t + k];
            const hx = xs[v] !== minX;
            const hz = zs[v] !== minZ;
            h[hx ? (hz ? 2 : 1) : hz ? 3 : 0] = -ys[v];
        }
        const k = key(botX0 + minX / 128, botZ0 + minZ / 128);
        let list = sink.get(k);
        if (!list) sink.set(k, (list = []));
        list.push({main: !Number.isNaN(h[0]) && !Number.isNaN(h[2]), h});
    }
}

const CORNER_DX = [0, 1, 1, 0];
const CORNER_DZ = [0, 0, 1, 1];

// Each tile's top as drawn: per corner the highest triangle there (a deck over the water levelled under it), split
// along the diagonal of the triangles that reach those heights; a corner no triangle reaches keeps the grid's height.
function tileSurfaces(
    tiles: Map<number, TileTriangle[]>,
    heights: Float32Array,
): {splits: Int32Array; tops: Float32Array} {
    const grid = new Map<number, number>();
    for (let i = 0; i < heights.length; i += 3) grid.set(key(heights[i], heights[i + 1]), heights[i + 2]);
    const splits = new Int32Array(tiles.size * 3);
    const tops: number[] = [];
    const top = [0, 0, 0, 0];
    let s = 0;
    for (const [k, list] of tiles) {
        const x = Math.floor(k / 16384) - 4096;
        const z = (k % 16384) - 4096;
        let differs = false;
        for (let c = 0; c < 4; c++) {
            const g = grid.get(key(x + CORNER_DX[c], z + CORNER_DZ[c])) ?? 0;
            let best = -Infinity;
            for (const t of list) if (t.h[c] > best) best = t.h[c];
            top[c] = best === -Infinity ? g : best;
            if (top[c] !== g) differs = true;
        }
        let main = list[list.length - 1].main;
        for (const t of list) {
            if (t.h.every((h, c) => Number.isNaN(h) || h === top[c])) main = t.main;
        }
        splits[s++] = x;
        splits[s++] = z;
        splits[s++] = main ? 1 : 0;
        if (differs) tops.push(x, z, top[0], top[1], top[2], top[3], main ? 1 : 0);
    }
    return {splits, tops: new Float32Array(tops)};
}
