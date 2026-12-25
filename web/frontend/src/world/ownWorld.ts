import type {MapEntity, WorldPools} from "@rsc-map-renderer/livemap";
import type {StreamLine} from "./chatFeed.ts";
import {type Look, type Marks, type Mob, type OwnView, VIEW_RETRO} from "./own/view.ts";

/**
 * The world a page with owner streams draws (docs/2026-11-24-world-map.md §7.5): the public map's, but within each
 * character's view what its game client holds. Players and NPCs within {@link MOB_VIEW} tiles of a character are its
 * view's; ground items, scenery and boundaries within its grid range are its view's, over the public's elsewhere.
 */

/** How far a player sees players and NPCs, in tiles, as the server's `OwnerScope.MOB_VIEW`. */
export const MOB_VIEW = 15;

/** A view drawn, and the public tick its last tick landed at less its own count: an overhead's tick is the public's. */
export interface DrawnView {
    view: OwnView;
    tickOffset: number;
    /** The view's mob indices are the server's, its world the only one (the lab's): each mob drawn under its own. */
    serverIndices?: boolean;
}

/** A scenery or boundary as the bake places it, `z` absolute (the floor's rows added). */
export interface Placed {
    id: number;
    x: number;
    z: number;
    dir: number;
}

/**
 * The bake's scenery and boundaries by 8-tile cell: what a client is sent of a tile no change has touched. Within a
 * character's grid range, a placement its client does not hold is drawn gone.
 */
export class BakedPlaces {
    private readonly scenery = new Map<number, Placed[]>();
    private readonly boundaries = new Map<number, Placed[]>();

    constructor(scenery: readonly Placed[], boundaries: readonly Placed[]) {
        for (const p of scenery) BakedPlaces.put(this.scenery, p);
        for (const p of boundaries) BakedPlaces.put(this.boundaries, p);
    }

    private static put(into: Map<number, Placed[]>, p: Placed): void {
        const k = cellKey(p.x >> 3, p.z >> 3);
        let at = into.get(k);
        if (!at) into.set(k, (at = []));
        at.push(p);
    }

    /** The placements in the cells of a view's grid range. */
    within(v: OwnView, boundaries: boolean): Placed[] {
        const from = boundaries ? this.boundaries : this.scenery;
        const out: Placed[] = [];
        const cx = v.self.x >> 3;
        const cy = v.self.y >> 3;
        const r = v.viewDistance;
        for (let x = cx - r; x <= cx + r; x++) {
            for (let y = cy - r; y <= cy + r; y++) {
                const at = from.get(cellKey(x, y));
                if (at) out.push(...at);
            }
        }
        return out;
    }

    static readonly NONE = new BakedPlaces([], []);
}

const cellKey = (cx: number, cy: number) => cx * 1024 + cy;

const inMobView = (self: Mob, x: number, z: number) => {
    const dx = x - self.x;
    const dz = z - self.y;
    return Math.trunc(Math.sqrt(dx * dx + dz * dz)) <= MOB_VIEW;
};

/** A look's appearance token, as the renderer reads one: twelve sprites, then the colours. */
function token(l: Look): string {
    const sprites = Array.from({length: 12}, (_, i) => l.sprites[i] ?? 0);
    return `${sprites.join(",")}|${l.colours.join(",")}`;
}

/** The public row on the tile, of `id` when given, when it is the only one; else null. */
function borrowed(rows: readonly MapEntity[], x: number, z: number, id?: number): MapEntity | null {
    let found: MapEntity | null = null;
    for (const r of rows) {
        if (r.x !== x || r.z !== z || (id !== undefined && r.id !== id)) continue;
        if (found) return null;
        found = r;
    }
    return found;
}

function overheads(m: Marks | undefined, offset: number): Partial<MapEntity> {
    if (!m) return {};
    return {
        ...(m.hits ? {hp: m.hits.hits, maxHp: m.hits.max} : {}),
        ...(m.damage ? {dmg: m.damage.amount, dmgTick: m.damage.tick + offset} : {}),
        ...(m.chat?.text != null ? {msg: m.chat.text, msgTick: m.chat.tick + offset} : {}),
        ...(m.bubble ? {bubble: m.bubble.id, bubbleTick: m.bubble.tick + offset} : {}),
    };
}

// Keys for what the public has no row of: below any the public uses, a player's by its index, an NPC's by its viewer's
// and its own index.
const PLAYER_KEY = -1_000_000;
const NPC_KEY = -2_000_000;
const THING_KEY = -20_000_000;

/** The key a view's player `m` is drawn under: the public row's on its tile, else one of its own. */
function playerKey(world: WorldPools, m: Mob, own = false): {key: number; pub: MapEntity | null} {
    if (own) return {key: m.index, pub: null};
    const pub = borrowed(world.players, m.x, m.y);
    return {key: pub?.serverIndex ?? PLAYER_KEY - m.index, pub};
}

/** The key a view's NPC `n` is drawn under: the public row of its id on its tile, else one of its viewer's. */
function npcKey(
    world: WorldPools,
    v: OwnView,
    n: Mob & {id: number},
    own = false,
): {key: number; pub: MapEntity | null} {
    if (own) return {key: n.index, pub: null};
    const pub = borrowed(world.npcs, n.x, n.y, n.id);
    return {key: pub?.serverIndex ?? NPC_KEY - (v.self.index * 4096 + n.index), pub};
}

/** `world` with each view's drawn within it; `baked`, the bake's places, drawn gone where a view holds none. */
export function drawnWorld(world: WorldPools, views: readonly DrawnView[], baked = BakedPlaces.NONE): WorldPools {
    if (views.length === 0) return world;
    const selves = views.map((d) => d.view.self);
    const outsideMobs = (e: MapEntity) => !selves.some((s) => inMobView(s, e.x, e.z));
    const outsideGrids = (e: MapEntity) => !views.some((d) => d.view.withinGrid(e.x, e.z));

    const players = world.players.filter(outsideMobs);
    const npcs = world.npcs.filter(outsideMobs);
    const groundItems = world.groundItems.filter(outsideGrids);
    const objects: MapEntity[] = [];
    const wallObjects: MapEntity[] = [];
    const seenPlayers = new Set<number>();
    const seenNpcs = new Set<number>();
    const seenObjects = new Set<string>();
    const seenWalls = new Set<string>();
    let things = THING_KEY;
    const thing = (id: number, x: number, z: number, dir: number | null): MapEntity => ({
        serverIndex: things--,
        id,
        name: null,
        x,
        z,
        inCombat: false,
        dir,
    });

    for (const {view: v, tickOffset, serverIndices: own} of views) {
        const retro = v.layout.view === VIEW_RETRO;
        for (const m of [v.self, ...v.players]) {
            if (seenPlayers.has(m.index)) continue;
            seenPlayers.add(m.index);
            const look = v.lookOf(m.index);
            const {key, pub} = playerKey(world, m, own);
            players.push({
                ...pub,
                serverIndex: key,
                id: pub?.id ?? 0,
                name: look?.name ?? pub?.name ?? null,
                x: m.x,
                z: m.y,
                inCombat: m.sprite >= 8,
                dir: m.sprite,
                appearance: look && !retro ? token(look) : (pub?.appearance ?? null),
                combatLvl: look?.combat ?? pub?.combatLvl ?? null,
                skulled: look?.skulled ?? pub?.skulled ?? false,
                ...overheads(v.playerMarks.get(m.index), tickOffset),
                sees: m === v.self || pub?.sees === true,
            });
        }
        for (const n of v.npcs) {
            const {key, pub} = npcKey(world, v, n, own);
            if (seenNpcs.has(key)) continue;
            seenNpcs.add(key);
            npcs.push({
                ...pub,
                serverIndex: key,
                id: n.id,
                name: pub?.name ?? null,
                x: n.x,
                z: n.y,
                inCombat: n.sprite >= 8,
                dir: n.sprite,
                ...overheads(v.npcMarks.get(n.index), tickOffset),
            });
        }
        const taken = new Set<MapEntity>();
        for (const t of v.items) {
            const pub = world.groundItems.find((g) => !taken.has(g) && g.x === t.x && g.z === t.y && g.id === t.id);
            if (pub) taken.add(pub);
            groundItems.push(
                pub ?? {serverIndex: things--, id: t.id, name: null, x: t.x, z: t.y, inCombat: false, noted: t.noted},
            );
        }
        // Within its grid the client holds every scenery and boundary there is: a baked one it does not hold is gone.
        for (const t of v.scenery.values()) {
            const k = `${t.x},${t.y}`;
            if (seenObjects.has(k)) continue;
            seenObjects.add(k);
            objects.push(thing(t.id, t.x, t.y, t.dir));
        }
        for (const p of baked.within(v, false)) {
            if (!v.withinGrid(p.x, p.z) || v.sceneryOn(p.x, p.z) || seenObjects.has(`${p.x},${p.z}`)) continue;
            objects.push(thing(-1, p.x, p.z, p.dir));
        }
        for (const t of v.boundaries.values()) {
            const k = `${t.x},${t.y},${t.dir ?? 0}`;
            if (seenWalls.has(k)) continue;
            seenWalls.add(k);
            wallObjects.push(thing(t.id, t.x, t.y, t.dir));
        }
        for (const p of baked.within(v, true)) {
            const k = `${p.x},${p.z},${p.dir}`;
            if (!v.withinGrid(p.x, p.z) || seenWalls.has(k)) continue;
            wallObjects.push(thing(-1, p.x, p.z, p.dir));
        }
    }
    return {
        ...world,
        players,
        npcs,
        groundItems,
        objects: [...objects, ...world.objects.filter(outsideGrids)],
        wallObjects: [...wallObjects, ...world.wallObjects.filter(outsideGrids)],
    };
}

/** A projectile as the page flies it: each end's key in the drawn world, and the sprite. */
export interface DrawnShot {
    fromNpc: boolean;
    from: number;
    toNpc: boolean;
    to: number;
    type: number;
}

/**
 * The projectiles of a view's last tick under the keys `drawnWorld` draws their ends by, each end one the client holds;
 * none whose both ends are public rows, which the public frame flies itself (§6.19).
 */
export function drawnShots(world: WorldPools, v: OwnView): DrawnShot[] {
    const out: DrawnShot[] = [];
    const end = (npc: boolean, index: number) => {
        if (npc) {
            const n = v.npcOf(index);
            return n ? npcKey(world, v, n) : null;
        }
        const m = v.playerOf(index);
        return m ? playerKey(world, m) : null;
    };
    for (const s of v.shots) {
        const from = end(s.fromNpc, s.from);
        const to = end(s.toNpc, s.to);
        if (!from || !to || (from.pub && to.pub)) continue;
        out.push({fromNpc: s.fromNpc, from: from.key, toNpc: s.toNpc, to: to.key, type: s.sprite});
    }
    return out;
}

/** The teleport bubbles of a view's last tick, as the page draws them: `kind` 1 a telegrab's. */
export function drawnBubbles(v: OwnView): {x: number; z: number; kind: number}[] {
    return v.teleports.map((b) => ({x: b.x, z: b.y, kind: b.grab ? 1 : 0}));
}

/** How long after a bubble one of the same kind on its tile is the same bubble, sent again, ms: about two ticks. */
export const SAME_BUBBLE_MS = 1_300;

/**
 * Of `fresh`, the bubbles not already drawn: one the public frame and a stream, or two streams, were each sent is drawn
 * once.
 */
export function distinctBubbles<B extends {x: number; z: number; kind: number}>(
    live: readonly {x: number; z: number; kind: number; start: number}[],
    fresh: readonly B[],
    now: number,
): B[] {
    const out: B[] = [];
    for (const b of fresh) {
        const same = (o: {x: number; z: number; kind: number}) => o.x === b.x && o.z === b.z && o.kind === b.kind;
        if (live.some((l) => same(l) && now - l.start < SAME_BUBBLE_MS) || out.some(same)) continue;
        out.push(b);
    }
    return out;
}

/**
 * The lines of a view's last tick its client shows in its chat box: each player's public line, by the name its look
 * gave; its own side of a dialogue; an NPC's line to it, by the NPC's name (PacketHandler.java:1892-1901,
 * 2643-2668). `npcName` names an NPC's id.
 */
export function chatBoxLines(v: OwnView, npcName: (id: number) => string | null): StreamLine[] {
    const out: StreamLine[] = [];
    for (const l of v.lines) {
        if (l.text == null) continue;
        if (l.npc) {
            const n = v.npcOf(l.index);
            const name = n ? npcName(n.id) : null;
            if (l.to === v.self.index && name != null) out.push({kind: "quest", from: name, text: l.text});
            continue;
        }
        const name = v.lookOf(l.index)?.name;
        if (name == null) continue;
        if (l.kind === "public") out.push({kind: "public", from: name, text: l.text});
        else if (l.index === v.self.index) out.push({kind: "quest", from: name, text: l.text});
    }
    return out;
}

/**
 * The login's characters the page may ask streams of, at their tiles: those its `own` event names (an owner's page), and
 * its characters among the world's rows (a staff member's page too, whose rows are every player's). `ownNames` are its
 * characters' names, lower-cased.
 */
export function ownCandidatesOf(
    ownOnline: readonly {name: string; x: number; z: number}[],
    players: readonly MapEntity[],
    ownNames: ReadonlySet<string>,
): {name: string; x: number; z: number}[] {
    const at = new Map<string, {name: string; x: number; z: number}>();
    for (const c of ownOnline) at.set(c.name.toLowerCase(), c);
    for (const p of players) {
        if (p.name != null && ownNames.has(p.name.toLowerCase()))
            at.set(p.name.toLowerCase(), {name: p.name, x: p.x, z: p.z});
    }
    return [...at.values()];
}

/**
 * The names the INTEREST wants, in order: `first` (the character the page plays, the one it follows, the one its address
 * names), then the candidates within `reach` tiles of the camera's centre (`floorRows` a floor's rows); none of
 * `broken`'s (lower-cased).
 */
export function interestWanted(
    first: readonly (string | null)[],
    candidates: readonly {name: string; x: number; z: number}[],
    cam: {x: number; z: number} | null,
    reach: number,
    floorRows: number,
    broken: ReadonlySet<string>,
): string[] {
    const near = candidates.filter(
        (c) =>
            cam != null && Math.abs(c.x - cam.x) <= reach && Math.abs((c.z % floorRows) - (cam.z % floorRows)) <= reach,
    );
    const firsts = first.filter((n): n is string => n != null);
    const seen = new Set<string>();
    const out: string[] = [];
    for (const n of [...firsts, ...near.map((c) => c.name)]) {
        const lc = n.toLowerCase();
        if (seen.has(lc) || broken.has(lc)) continue;
        seen.add(lc);
        out.push(n);
    }
    return out;
}

/**
 * The INTEREST's names by slot: each name kept in its slot, a name no longer wanted leaving its slot free (""), a new
 * one in the first free slot; at most `max`, and no free slot last.
 */
export function interestSlots(prev: readonly string[], wanted: readonly string[], max = 16): string[] {
    const want = new Set(wanted.map((n) => n.toLowerCase()));
    const out = prev.map((n) => (n !== "" && want.has(n.toLowerCase()) ? n : ""));
    const held = new Set(out.filter((n) => n !== "").map((n) => n.toLowerCase()));
    for (const n of wanted) {
        if (held.has(n.toLowerCase())) continue;
        const free = out.indexOf("");
        if (free >= 0) out[free] = n;
        else if (out.length < max) out.push(n);
        else continue;
        held.add(n.toLowerCase());
    }
    while (out.length > 0 && out[out.length - 1] === "") out.pop();
    return out;
}
