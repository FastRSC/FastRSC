import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {gunzipSync} from "node:zlib";
import {parseCell, type ParsedCell} from "../../viewer/src/cellParse.ts";
import {GroundSurface, heightIn, tileTriangles, type TileCorners} from "../../viewer/src/tileSurface.ts";

// Terrain cells of the authentic world's bake, as the viewer fetches them: p<plane>_<botX0>_<botZ0>.cell.gz.
const CELLS = ["p0_600_552", "p0_600_600", "p0_72_72", "p0_216_120", "p1_408_24", "p3_264_72", "p3_312_504"] as const;
const WORLD_UNITS = 1008 * 128;

interface Loaded {
    plane: number;
    cell: ParsedCell;
    ground: GroundSurface;
    // The triangles spanning exactly one tile, by "x,z": each corner as [x, height, z] in tiles and world units.
    tiles: Map<string, [number, number, number][][]>;
}

const loaded = new Map<string, Loaded>();
function load(name: (typeof CELLS)[number]): Loaded {
    const had = loaded.get(name);
    if (had) return had;
    const [plane, x0, z0] = name.slice(1).split("_").map(Number);
    const bytes = gunzipSync(readFileSync(new URL(`testdata/terrain/${name}.cell.gz`, import.meta.url)));
    const cell = parseCell(new Uint8Array(bytes), WORLD_UNITS, x0, z0, true);
    const ground = new GroundSurface(1009);
    ground.add(cell);
    const tiles = new Map<string, [number, number, number][][]>();
    for (const g of cell.groups) {
        for (let t = 0; t < g.index.length; t += 3) {
            const v = [0, 1, 2].map((k): [number, number, number] => {
                const i = g.index[t + k];
                return [(WORLD_UNITS - g.position[i * 3]) / 128, g.position[i * 3 + 1], g.position[i * 3 + 2] / 128];
            });
            const xs = v.map((p) => p[0]);
            const zs = v.map((p) => p[2]);
            if (!xs.every(Number.isInteger) || !zs.every(Number.isInteger)) continue;
            const x = Math.min(...xs);
            const z = Math.min(...zs);
            if (Math.max(...xs) - x !== 1 || Math.max(...zs) - z !== 1) continue;
            const key = `${x},${z}`;
            const list = tiles.get(key) ?? [];
            list.push(v);
            tiles.set(key, list);
        }
    }
    const l = {plane, cell, ground, tiles};
    loaded.set(name, l);
    return l;
}

// The height of triangle `v` over x, z, or null off it.
function onTriangle(v: [number, number, number][], x: number, z: number): number | null {
    const [a, b, c] = v;
    const d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    const l1 = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d;
    const l2 = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d;
    const l3 = 1 - l1 - l2;
    if (l1 < -1e-9 || l2 < -1e-9 || l3 < -1e-9) return null;
    return l1 * a[1] + l2 * b[1] + l3 * c[1];
}

// The top of the mesh over x, z: what the eye sees there.
function meshTop(tris: [number, number, number][][], x: number, z: number): number | null {
    let top: number | null = null;
    for (const v of tris) {
        const y = onTriangle(v, x, z);
        if (y != null && (top == null || y > top)) top = y;
    }
    return top;
}

function near(actual: number, expected: number, what: string): void {
    assert.ok(Math.abs(actual - expected) < 1e-6, `${what}: ${actual}, not ${expected}`);
}

const STEPS = [0.05, 0.2, 0.35, 0.5, 0.65, 0.8, 0.95];

function assertSurfaceIsMeshTop(l: Loaded, x: number, z: number): number {
    const tris = l.tiles.get(`${x},${z}`);
    assert.ok(tris, `tile ${x},${z} has ground`);
    const c = l.ground.tile(x, z);
    let checked = 0;
    for (const fx of STEPS) {
        for (const fz of STEPS) {
            const top = meshTop(tris, x + fx, z + fz);
            if (top == null) continue;
            near(heightIn(c, fx, fz), top, `tile ${x},${z} at ${fx},${fz}`);
            near(l.ground.surfaceAt(x + fx - 0.5, z + fz - 0.5), top, `surfaceAt ${x},${z} at ${fx},${fz}`);
            checked++;
        }
    }
    return checked;
}

// The tile's own triangles, by the corners each takes in the order 00, 10, 11, 01.
function cornerSets(tris: [number, number, number][][], x: number, z: number): string[] {
    const at = (p: [number, number, number]) => p[0] - x + 2 * (p[2] - z);
    const order = [0, 1, 3, 2];
    return tris
        .map((v) =>
            v
                .map((p) => order[at(p)])
                .sort()
                .join(""),
        )
        .sort();
}

void test("tiles split along the anti-diagonal, 608,555 and 624,639: corners, split and triangles as the mesh draws them", () => {
    const cases: [(typeof CELLS)[number], number, number, TileCorners][] = [
        ["p0_600_552", 608, 555, {h00: 300, h10: 372, h11: 378, h01: 348, main: false}],
        ["p0_600_600", 624, 639, {h00: 0, h10: 234, h11: 0, h01: 0, main: false}],
    ];
    for (const [name, x, z, want] of cases) {
        const l = load(name);
        assert.deepEqual(l.ground.tile(x, z), want, `${x},${z}`);
        const tris = l.tiles.get(`${x},${z}`) ?? [];
        const drawn = tileTriangles(want.main);
        const ours = [drawn.slice(0, 3), drawn.slice(3)].map((t) => [...t].sort().join("")).sort();
        assert.deepEqual(cornerSets(tris, x, z), ours, `${x},${z} triangles`);
        assertSurfaceIsMeshTop(l, x, z);
        // Split along the other diagonal, the middle of the tile sinks under the terrain: what the hover drew.
        const sunk = heightIn({...want, main: true}, 0.5, 0.5);
        assert.ok((meshTop(tris, x + 0.5, z + 0.5) ?? -Infinity) - sunk >= 21, `${x},${z} would sink`);
    }
});

void test("a tile split along the main diagonal, by a decoration's border: 117,110", () => {
    const l = load("p0_72_72");
    const c = l.ground.tile(117, 110);
    assert.equal(c.main, true);
    assert.notEqual(c.h00 + c.h11, c.h10 + c.h01, "not planar, so the split shows");
    assertSurfaceIsMeshTop(l, 117, 110);
});

void test("by a bridge: the water the mesh levels (220,129) and the deck laid over it (222,130) are the drawn tops", () => {
    const l = load("p0_216_120");
    const levelled = l.ground.tile(220, 129);
    assert.notDeepEqual(
        [levelled.h00, levelled.h10, levelled.h11, levelled.h01],
        [l.ground.corner(220, 129), l.ground.corner(221, 129), l.ground.corner(221, 130), l.ground.corner(220, 130)],
        "the levelled water lies under the corners things stand on",
    );
    assertSurfaceIsMeshTop(l, 220, 129);
    assert.equal(l.tiles.get("222,130")?.length, 4, "two layers");
    assertSurfaceIsMeshTop(l, 222, 130);
});

void test("half tiles, upstairs and underground, and every other tile of every fixture cell lie on the mesh's top", () => {
    let tiles = 0;
    let points = 0;
    for (const name of CELLS) {
        const l = load(name);
        for (const key of l.tiles.keys()) {
            const [x, z] = key.split(",").map(Number);
            points += assertSurfaceIsMeshTop(l, x, z);
            tiles++;
        }
    }
    assert.equal(load("p1_408_24").tiles.get("415,34")?.length, 1, "a half tile upstairs");
    assert.equal(load("p3_264_72").tiles.get("288,99")?.length, 1, "a half tile underground");
    assert.ok(tiles > 10000 && points > tiles * 20, `${tiles} tiles, ${points} points`);
});

void test("standAt keeps the corners things stand on, and is the surface wherever the mesh neither levels nor decks", () => {
    const l = load("p0_216_120");
    const over = STEPS.some(
        (f) => l.ground.standAt(220 + f - 0.5, 129 + f - 0.5) > l.ground.surfaceAt(220 + f - 0.5, 129 + f - 0.5),
    );
    assert.ok(over, "over the levelled water");
    const g = load("p0_600_552").ground;
    for (const [x, z] of [
        [608, 555],
        [610.3, 556.8],
    ]) {
        assert.equal(g.standAt(x, z), g.surfaceAt(x, z));
    }
});
