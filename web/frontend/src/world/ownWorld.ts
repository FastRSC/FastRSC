import type {MapEntity, WorldPools} from "@livemap";
import {type Look, type Marks, type Mob, type OwnView, VIEW_CUSTOM, VIEW_RETRO} from "./own/view.ts";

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
}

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

// Keys for what the public has no row of: below any the public uses.
const PLAYER_KEY = -1_000_000;
const NPC_KEY = -2_000_000;
const THING_KEY = -3_000_000;

/** `world` with each view's drawn within it. */
export function drawnWorld(world: WorldPools, views: readonly DrawnView[]): WorldPools {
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
    const seenNpcs = new Set<string>();
    let things = THING_KEY;

    for (const {view: v, tickOffset} of views) {
        const retro = v.layout.view === VIEW_RETRO;
        for (const m of [v.self, ...v.players]) {
            if (seenPlayers.has(m.index)) continue;
            seenPlayers.add(m.index);
            const look = v.lookOf(m.index);
            const pub = borrowed(world.players, m.x, m.y);
            players.push({
                ...pub,
                serverIndex: pub?.serverIndex ?? PLAYER_KEY - m.index,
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
            const pub = borrowed(world.npcs, n.x, n.y, n.id);
            const k = pub ? `p${pub.serverIndex}` : `${v.self.index}:${n.index}`;
            if (seenNpcs.has(k)) continue;
            seenNpcs.add(k);
            npcs.push({
                ...pub,
                serverIndex: pub?.serverIndex ?? NPC_KEY - n.index,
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
        if (v.layout.view === VIEW_CUSTOM) {
            for (const t of v.scenery.values()) {
                objects.push({
                    serverIndex: things--,
                    id: t.id,
                    name: null,
                    x: t.x,
                    z: t.y,
                    inCombat: false,
                    dir: t.dir,
                });
            }
        } else {
            // A client not sent scenery's directions: the view's object stands where the public's row has one, turned its way.
            for (const r of world.objects) {
                const t = r.id >= 0 && v.withinGrid(r.x, r.z) ? v.sceneryOn(r.x, r.z) : undefined;
                if (t && t.id !== r.id) objects.push({...r, serverIndex: things--, id: t.id});
            }
        }
        for (const t of v.boundaries.values()) {
            wallObjects.push({
                serverIndex: things--,
                id: t.id,
                name: null,
                x: t.x,
                z: t.y,
                inCombat: false,
                dir: t.dir,
            });
        }
    }
    return {
        ...world,
        players,
        npcs,
        groundItems,
        objects: [...objects, ...world.objects],
        wallObjects: [...wallObjects, ...world.wallObjects],
    };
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
