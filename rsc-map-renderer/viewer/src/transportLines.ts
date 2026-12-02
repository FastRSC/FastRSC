import type {TransportKind, TransportPlace, TransportRoute} from "./transportPlaces.ts";

const FLOOR_TILES = 944;

/** A route that lands fewer tiles than this from where it is taken steps across a door or a gate. */
const APART_TILES = 3;
/** One this far or more is joined by an arc: no walk, but a crossing of the map. */
const ARC_TILES = 24;

/**
 * A route's line from where it is taken to where it lands, z absolute; `arc` for one across the map, `toDot` for one
 * that lands on a dot drawn with it.
 */
export interface TransportLink {
    kind: TransportKind;
    from: {x: number; z: number};
    to: {x: number; z: number};
    arc: boolean;
    toDot: boolean;
}

// Routes of a kind taken within this many tiles of each other that land on one tile draw one line between them.
const LINK_CELL = 8;

/**
 * The points of the bow from `a` to `b` (x, z), bent to one side by a fifth of its length, so a crossing of the map
 * never reads as a road.
 */
export function arcPoints(a: {x: number; z: number}, b: {x: number; z: number}, n = 24): {x: number; z: number}[] {
    const dx = b.x - a.x;
    const dz = b.z - a.z;
    const cx = (a.x + b.x) / 2 - dz * 0.2;
    const cz = (a.z + b.z) / 2 + dx * 0.2;
    const out: {x: number; z: number}[] = [];
    for (let i = 0; i <= n; i++) {
        const t = i / n;
        const u = 1 - t;
        out.push({x: u * u * a.x + 2 * u * t * cx + t * t * b.x, z: u * u * a.z + 2 * u * t * cz + t * t * b.z});
    }
    return out;
}

/**
 * The lines of the routes `dots` draw on `floor`, each from where it is taken to where it lands, both on that floor, an
 * arc for one across the map, `toDot` where it lands on one of `drawn`. A crowd of routes taken in one cell that land
 * on one tile, such as a row of barrels, is one line; a step across a door or a gate is always its own.
 */
export function dotLinks(
    dots: readonly {routes: readonly {place: TransportPlace; index: number}[]}[],
    floor: number,
    drawn: readonly {x: number; z: number}[],
): TransportLink[] {
    const at = new Set(drawn.map((d) => `${d.x},${d.z}`));
    const seen = new Set<string>();
    const out: TransportLink[] = [];
    for (const d of dots) {
        for (const {place: p, index} of d.routes) {
            const r = p.routes[index];
            const link = routeLink(p.kind, r, floor);
            if (!link) continue;
            const reach = Math.max(Math.abs(r.x - r.from.x), Math.abs(r.z - r.from.z));
            const from =
                reach < APART_TILES
                    ? `${r.from.x}|${r.from.z}`
                    : `${Math.round(r.from.x / LINK_CELL)}|${Math.round(r.from.z / LINK_CELL)}|cell`;
            const key = `${p.kind}|${from}|${r.x}|${r.z}`;
            if (seen.has(key)) continue;
            seen.add(key);
            out.push(at.has(`${r.x},${r.z}`) ? {...link, toDot: true} : link);
        }
    }
    return out;
}

/** Route `r`'s line on `floor`, from its origin to its landing; null where either is off it, or they are one tile. */
export function routeLink(kind: TransportKind, r: TransportRoute, floor: number): TransportLink | null {
    if (Math.floor(r.from.z / FLOOR_TILES) !== floor || Math.floor(r.z / FLOOR_TILES) !== floor) return null;
    const reach = Math.max(Math.abs(r.x - r.from.x), Math.abs(r.z - r.from.z));
    if (reach === 0) return null;
    return {kind, from: r.from, to: {x: r.x, z: r.z}, arc: reach >= ARC_TILES, toDot: false};
}

/**
 * Link `l` as drawn at `pxPerTile` pixels to a tile, with dots `dotPx` pixels in radius: a straight one kept to its own
 * side of its way, inside the dot it leaves, so the two ways through a door are two arrows side by side; one that lands
 * on a dot stopped at the dot's rim, its head clear of it. Null for one too short to draw at that scale.
 */
export function drawnLink(l: TransportLink, pxPerTile: number, dotPx: number): TransportLink | null {
    if (l.arc) return l;
    const dx = l.to.x - l.from.x;
    const dz = l.to.z - l.from.z;
    const len = Math.hypot(dx, dz);
    const ux = dx / len;
    const uz = dz / len;
    const lane = (LANE * dotPx) / pxPerTile;
    const gap = l.toDot ? (dotPx + RIM_PX) / pxPerTile : 0;
    if ((len - gap) * pxPerTile < MIN_LINK_PX) return null;
    return {
        ...l,
        from: {x: l.from.x - uz * lane, z: l.from.z + ux * lane},
        to: {x: l.to.x - uz * lane - ux * gap, z: l.to.z + ux * lane - uz * gap},
    };
}

// How far a straight link keeps to its side of its way, as a share of a dot's radius.
const LANE = 0.6;
// The room between a dot and the tip of an arrow at it, in pixels.
const RIM_PX = 1.5;
// The shortest link drawn, in pixels: a shorter one is lost under its dots.
const MIN_LINK_PX = 4;

/**
 * The two strokes of the arrowhead at `to` of a line arriving from `from` (the last step of an arc), `size` tiles
 * long, as `[left, to, right]`.
 */
export function arrowHead(
    from: {x: number; z: number},
    to: {x: number; z: number},
    size: number,
): {x: number; z: number}[] {
    const dx = to.x - from.x;
    const dz = to.z - from.z;
    const len = Math.hypot(dx, dz) || 1;
    const ux = dx / len;
    const uz = dz / len;
    const back = {x: to.x - ux * size, z: to.z - uz * size};
    const side = size * 0.6;
    return [{x: back.x - uz * side, z: back.z + ux * side}, to, {x: back.x + uz * side, z: back.z - ux * side}];
}
