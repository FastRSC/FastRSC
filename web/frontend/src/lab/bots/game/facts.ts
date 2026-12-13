// What a lab bot's script reads (`ClientView`), answered from its client: what the world's packets told it, the region
// and collision its client keeps, and the game's data (gamedata) for what no packet carries.
import type {Npc, Thing} from "../../../world/own/view.ts";
import {nearestGoals, reaches, walkCommand, type Goal} from "../../../world/play/walk.ts";
import {shopPrice} from "../../../world/stock/shop.ts";
import {
    item as itemData,
    KIMCHI_SKILLS,
    npc as npcData,
    scenery as sceneryData,
    SKILLS,
    wall as wallData,
} from "../gamedata/index.ts";
import type {DefKind} from "../lang/api.ts";
import {COMBAT_STYLES} from "../lang/host.ts";
import {compare, type ClientView, type DefRef, type Fact, type Ref} from "../world.ts";
import type {LabClient} from "./client.ts";

/** The inventory's slots. */
export const INV_SIZE = 30;
/** A mob's sprite from which on it is fighting (the client's combat sprites, 8 and 9). */
const FIGHTING = 8;
/** The client's collision flags a tile nothing walks onto has: an object's, or the landscape's (CollisionFlag.java). */
const FULL_BLOCK = 16 | 32 | 64;

export const dist = (ax: number, ay: number, bx: number, by: number) => Math.max(Math.abs(ax - bx), Math.abs(ay - by));

/**
 * The script's handles on what it sees, kept for the session: a thing's ref is its number here, by what the client knows
 * it by: a tile and an id, an index.
 */
export class Refs {
    private readonly ids = new Map<string, number>();
    private readonly keys: string[] = [];

    of(key: string): number {
        let id = this.ids.get(key);
        if (id === undefined) {
            id = this.keys.length;
            this.keys.push(key);
            this.ids.set(key, id);
        }
        return id;
    }

    key(id: number): string | undefined {
        return this.keys.at(id);
    }
}

export const sceneryKey = (t: Thing) => `${t.x},${t.y}`;
export const wallKey = (t: Thing) => `${t.x},${t.y},${t.dir ?? 0}`;
export const groundKey = (t: Thing, n: number) => `${t.x},${t.y},${t.id},${n}`;

/** What the bot's own reads need of its session beyond the client: its fight and its walk, as the lab follows them. */
export interface Followed {
    /** The opponent's swings at the bot this fight. */
    rounds: number;
    /** The walk sent and not yet finished, where to. */
    walkingTo: {x: number; y: number} | null;
    /** The tick the bot's tile last changed, as its client saw it. */
    movedAt: number;
    /** What the bot last acted on: talked to, attacked, took, or clicked, used an item on or cast on. */
    acted: Ref | null;
}

/** The skills, Kimchi's among them, in the game's order: a skill's id is its index. */
const ALL_SKILLS: readonly string[] = [...SKILLS, ...KIMCHI_SKILLS];

/** The sleep screen's word the bot answers: the sandbox's words are not checked (UnpaintedSleepWords). */
const SLEEP_WORD = "sleep";

/** The ids of a def argument, one or many, of the kind. */
function idsOf(a: unknown, kind: DefKind): number[] {
    const one = (x: unknown) =>
        typeof x === "object" && x !== null && "def" in x && "id" in x && x.def === kind ? Number(x.id) : -1;
    return (Array.isArray(a) ? a.map(one) : [one(a)]).filter((id) => id >= 0);
}

/** The client's view of the world, for a script. */
export function clientView(c: LabClient, refs: Refs, followed: Followed): ClientView {
    const v = c.view;
    const w = c.world;
    if (v === null || w === null) throw new Error(`${c.name} is not logged in`);
    const realm = c.realm;
    const me = v.self;
    const client = v.client;
    const ref = (kind: Ref["kind"], id: number): Ref => ({kind, id});
    const def = (kind: DefKind, id: number): DefRef => ({def: kind, id});
    /** The command, when one is asked for, is among the def's. */
    const offers = (commands: readonly string[], command: unknown) =>
        command === undefined || (typeof command === "string" && commands.includes(command));
    /** Scenery's tiles, turned as it stands. */
    const footprint = (t: Thing) => {
        const d = sceneryData(t.id, realm);
        const turned = t.dir !== null && t.dir !== 0 && t.dir !== 4;
        return {w: turned ? d.height : d.width, h: turned ? d.width : d.height};
    };
    // Of things as far, a square's side before its corner: the one a click on reaches without a step.
    const away = (t: {x: number; y: number}) => {
        const dx = t.x - me.x;
        const dy = t.y - me.y;
        return dist(t.x, t.y, me.x, me.y) * 1024 + dx * dx + dy * dy;
    };
    const byDistance = <T extends {x: number; y: number}>(xs: Iterable<T>) => [...xs].sort((a, b) => away(a) - away(b));

    const sceneryRef = (t: Thing) => ref("scenery", refs.of(`s${sceneryKey(t)}`));
    const wallRef = (t: Thing) => ref("wall", refs.of(`w${wallKey(t)}`));
    const npcRef = (n: Npc) => ref("npc", refs.of(`n${n.index}`));
    const playerRef = (index: number) => ref("player", refs.of(`p${index}`));
    /** Ground items, each with its place among the same items on its tile. */
    const grounds = () => {
        const n = new Map<string, number>();
        return v.items.map((t) => {
            const k = `${t.x},${t.y},${t.id}`;
            const i = n.get(k) ?? 0;
            n.set(k, i + 1);
            return {t, r: ref("ground", refs.of(`g${groundKey(t, i)}`))};
        });
    };

    /** What a ref is now, in view; null when it is not. */
    const locate = (r: Ref): {x: number; y: number; thing?: Thing; npc?: Npc; player?: number} | null => {
        const key = refs.key(r.id);
        if (key === undefined) return null;
        const rest = key.slice(1);
        switch (key[0]) {
            case "s": {
                const t = [...v.scenery.values()].find((x) => sceneryKey(x) === rest);
                return t ? {x: t.x, y: t.y, thing: t} : null;
            }
            case "w": {
                const t = [...v.boundaries.values()].find((x) => wallKey(x) === rest);
                return t ? {x: t.x, y: t.y, thing: t} : null;
            }
            case "n": {
                const n = v.npcs.find((x) => x.index === Number(rest));
                return n ? {x: n.x, y: n.y, npc: n} : null;
            }
            case "p": {
                const p = v.players.find((x) => x.index === Number(rest));
                return p ? {x: p.x, y: p.y, player: p.index} : null;
            }
            case "g": {
                const g = grounds().find((x) => x.r.id === r.id);
                return g ? {x: g.t.x, y: g.t.y, thing: g.t} : null;
            }
        }
        return null;
    };

    /**
     * Of `xs`, a ref to the one a click on walks to in the fewest steps, which the bot can get to (`nearestGoals`): of
     * those as near, the one the bot last acted on, else the first by its tile, x then y. A ref to nothing when it can
     * get to none.
     */
    const nearest = <T extends {x: number; y: number}>(
        xs: T[],
        goal: (t: T) => Goal,
        refOf: (t: T) => Ref,
        kind: Ref["kind"],
    ): Ref => {
        const ts = [...xs].sort((p, q) => p.x - q.x || p.y - q.y);
        const n = nearestGoals(w, ts.map(goal));
        if (n === null) return ref(kind, -1);
        const near = n.goals.map((i) => refOf(ts[i]));
        const acted = followed.acted;
        return near.find((r) => r.kind === acted?.kind && r.id === acted.id) ?? near[0];
    };

    const blocked = (x: number, y: number): boolean => {
        const lx = x - w.midRegionBaseX;
        const lz = y - w.midRegionBaseZ;
        if (lx < 0 || lz < 0 || lx >= 96 || lz >= 96) return false;
        return (w.flags[lx * 96 + lz] & FULL_BLOCK) !== 0;
    };

    /** The game's sight from one tile to another, which a blocked tile stops (the server's `canBeSeen`). */
    const sees = (fromX: number, fromY: number, toX: number, toY: number): boolean => {
        let fx = fromX;
        let fy = fromY;
        for (let count = 0; count <= 10; count++) {
            if (fy < toY) fy++;
            if (fy > toY) fy--;
            if (fx >= toX) fx--;
            if (fx <= toX) fx++;
            if (blocked(fx, fy)) return false;
            if (fx === toX && fy === toY) return true;
        }
        return true;
    };

    const fighting = (sprite: number) => sprite >= FIGHTING;
    const inv = client.inventory;
    // A world's equipment tab holds what is worn apart from the inventory; without one the inventory keeps it, marked worn.
    const worn = [...client.equipment.values()];
    const tab = c.flags.equipmentTab;
    const count = (items: number[]) =>
        [...inv, ...worn].filter((i) => items.includes(i.id)).reduce((n, i) => n + i.amount, 0);
    const shopItem = (items: number[]) =>
        client.shop.open ? client.shop.items.find((i) => items.includes(i.id)) : undefined;
    /** The NPC on the bot's tile in its fight. */
    const opponent = () =>
        fighting(me.sprite) ? v.npcs.find((n) => n.x === me.x && n.y === me.y && fighting(n.sprite)) : undefined;

    const mine = (name: string, args: unknown[] | null): Fact => {
        const a = args ?? [];
        const stats = client.stats;
        const skill = ALL_SKILLS.indexOf(String(a[0]));
        switch (name) {
            case "realm":
                return realm;
            case "tickMs":
                return c.traits.tickMs;
            case "idleTimeOut":
                return c.traits.idleTimeOut;
            case "idleInFights":
                return c.traits.idleInFights;
            case "now":
                return c.tick;
            case "x":
                return me.x;
            case "y":
                return me.y;
            case "level":
                return stats && skill >= 0 ? stats.current[skill] : NaN;
            case "maxLevel":
                return stats && skill >= 0 ? stats.base[skill] : NaN;
            case "combatLevel":
                return v.selfLook?.combat ?? NaN;
            case "fatigue": {
                const f = client.sleep.open ? client.sleep.fatigue : client.fatigue;
                return f === null ? NaN : Math.trunc((f * 100) / 750);
            }
            case "sleeping":
                return client.sleep.open;
            case "sleepWord":
                return client.sleep.open ? SLEEP_WORD : "";
            case "inCombat":
                return fighting(me.sprite);
            case "opponent": {
                const n = opponent();
                return n ? npcRef(n) : ref("npc", -1);
            }
            case "playerOpponent": {
                const p = fighting(me.sprite)
                    ? v.players.find((x) => x.x === me.x && x.y === me.y && x.index !== me.index && fighting(x.sprite))
                    : undefined;
                return p ? playerRef(p.index) : ref("player", -1);
            }
            case "combatRounds":
                return fighting(me.sprite) ? followed.rounds : 0;
            case "combatStyle":
                return COMBAT_STYLES[client.combatStyle ?? 0];
            case "prayer": {
                const p = idsOf(a[0], "prayer").at(0);
                return p !== undefined && client.prayers?.[p] === true;
            }
            case "walking":
                return followed.walkingTo !== null;
            case "movedAt":
                return followed.movedAt;
            case "batching":
                return false;
            case "deaths":
                return client.deaths;
            case "messages":
                return c.heardNow.filter((h) => h.from === null).map((h) => h.text);
            case "heardAt": {
                const want = String(a[0]).toLowerCase();
                for (let i = c.heard.length - 1; i >= 0; i--) {
                    if (c.heard[i].text.toLowerCase().includes(want)) return c.heard[i].tick;
                }
                return NaN;
            }
            case "inventory":
                return inv.map((_, i) => ref("slot", i));
            case "freeSlots":
                return INV_SIZE - inv.length;
            case "item": {
                // Its option as the compiler passes it: `worn`, undefined for any.
                const worn = a[1];
                const want = idsOf(a[0], "item");
                for (const id of want) {
                    const i = inv.findIndex((x) => x.id === id && (worn === undefined || x.wielded === worn));
                    if (i >= 0) return ref("slot", i);
                }
                if (tab && worn !== false)
                    for (const id of want)
                        for (const [s, x] of [...client.equipment].sort(([p], [q]) => p - q))
                            if (x.id === id) return ref("worn", s);
                return ref("slot", -1);
            }
            case "count":
                return count(idsOf(a[0], "item"));
            case "reachable": {
                const x = Number(a[0]);
                const y = Number(a[1]);
                return blocked(x, y) ? reaches(w, x, y) : walkCommand(w, {kind: "tile", x, z: y}) !== null;
            }
            case "blocked":
                return blocked(Number(a[0]), Number(a[1]));
            case "worn":
                return tab
                    ? [...client.equipment.keys()].sort((p, q) => p - q).map((s) => ref("worn", s))
                    : inv.flatMap((i, s) => (i.wielded ? [ref("slot", s)] : []));
            case "wearing": {
                const want = idsOf(a[0], "item");
                return inv.some((i) => i.wielded && want.includes(i.id)) || worn.some((i) => want.includes(i.id));
            }
            case "scenery":
                return byDistance(v.scenery.values()).map(sceneryRef);
            case "walls":
                return byDistance(v.boundaries.values()).map(wallRef);
            case "npcs":
                return byDistance(v.npcs).map(npcRef);
            case "players":
                return byDistance(v.players.filter((p) => p.index !== me.index)).map((p) => playerRef(p.index));
            case "groundItems":
                return byDistance(grounds().map((g) => ({x: g.t.x, y: g.t.y, r: g.r}))).map((g) => g.r);
            case "nearestScenery": {
                const want = idsOf(a[0], "scenery");
                const xs = [...v.scenery.values()].filter(
                    (x) => want.includes(x.id) && offers(sceneryData(x.id, realm).commands, a[1]),
                );
                return nearest(
                    xs,
                    (x) => ({kind: "object", x: x.x, z: x.y, ...footprint(x), dir: x.dir ?? 0, id: x.id}),
                    sceneryRef,
                    "scenery",
                );
            }
            case "nearestWall": {
                const want = idsOf(a[0], "wall");
                const xs = [...v.boundaries.values()].filter(
                    (x) => want.includes(x.id) && offers(wallData(x.id, realm).commands, a[1]),
                );
                return nearest(
                    xs,
                    (x) => ({kind: "boundary", x: x.x, z: x.y, dir: x.dir ?? 0, id: x.id}),
                    wallRef,
                    "wall",
                );
            }
            case "nearestNpc": {
                const want = idsOf(a[0], "npc");
                // Its options as the compiler passes them: the command, then whether in a fight, as `inCombat` reads it.
                const xs = v.npcs.filter(
                    (x) =>
                        want.includes(x.id) &&
                        offers(npcData(x.id, realm).commands, a[1]) &&
                        (a[2] === undefined || fighting(x.sprite) === a[2]),
                );
                return nearest(xs, (x) => ({kind: "tile", x: x.x, z: x.y, beside: true}), npcRef, "npc");
            }
            case "nearestGroundItem": {
                const want = idsOf(a[0], "item");
                const xs = grounds().filter((g) => want.includes(g.t.id));
                // A take reaches an item from its tile, or from beside it where scenery stands on the tile
                // (GroundItemTake.java:51).
                return nearest(
                    xs.map((g) => ({x: g.t.x, y: g.t.y, r: g.r})),
                    (g) => ({kind: "tile", x: g.x, z: g.y, beside: v.sceneryOn(g.x, g.y) !== undefined}),
                    (g) => g.r,
                    "ground",
                );
            }
            case "sceneryAt": {
                const x = Number(a[0]);
                const y = Number(a[1]);
                const want = a[2] === undefined ? null : idsOf(a[2], "scenery");
                const t = [...v.scenery.values()].find((s) => {
                    const f = footprint(s);
                    const on = x >= s.x && x < s.x + f.w && y >= s.y && y < s.y + f.h;
                    return on && (want === null || want.includes(s.id));
                });
                return t ? sceneryRef(t) : ref("scenery", -1);
            }
            case "wallAt": {
                const x = Number(a[0]);
                const y = Number(a[1]);
                const want = a[2] === undefined ? null : idsOf(a[2], "wall");
                const t = [...v.boundaries.values()].find(
                    (b) => b.x === x && b.y === y && (want === null || want.includes(b.id)),
                );
                return t ? wallRef(t) : ref("wall", -1);
            }
            case "nearestPlayer": {
                const p = byDistance(v.players.filter((x) => x.index !== me.index)).at(0);
                return p ? playerRef(p.index) : ref("player", -1);
            }
            case "menu":
                return client.menu ?? [];
            case "bankOpen":
                return client.bank.open;
            case "banked": {
                const seen = c.bankSeen;
                if (seen === null) return NaN;
                const want = idsOf(a[0], "item");
                let n = 0;
                for (const [id, amount] of seen) if (want.includes(id)) n += amount;
                return n;
            }
            case "shopOpen":
                return client.shop.open;
            case "shopStock":
                return shopItem(idsOf(a[0], "item"))?.amount ?? 0;
            case "shopPrice": {
                const s = shopItem(idsOf(a[0], "item"));
                const sh = client.shop;
                if (!s) return NaN;
                return shopPrice(
                    itemData(s.id, realm).value,
                    s.base,
                    sh.buyModifier,
                    true,
                    1,
                    s.amount,
                    sh.sensitivity ?? 1,
                );
            }
            default:
                throw new Error(`bot.${name}`);
        }
    };

    const of = (r: Ref, name: string, args: unknown[] | null): Fact => {
        if (r.kind === "slot" || r.kind === "worn") {
            const slot = r.kind === "worn" ? client.equipment.get(r.id) : r.id >= 0 ? inv.at(r.id) : undefined;
            switch (name) {
                case "present":
                    return slot != null;
                case "def":
                    return def("item", slot?.id ?? -1);
                case "amount":
                    return slot?.amount ?? 0;
                case "worn":
                    return r.kind === "worn" ? slot !== undefined : (inv.at(r.id)?.wielded ?? false);
            }
            throw new Error(`an inventory item's ${name}`);
        }
        const at = r.id >= 0 ? locate(r) : null;
        switch (name) {
            case "present":
                return at !== null;
            case "x":
                return at ? at.x : NaN;
            case "y":
                return at ? at.y : NaN;
            case "distance":
                return at ? dist(at.x, at.y, me.x, me.y) : Infinity;
            case "def":
                switch (r.kind) {
                    case "scenery":
                    case "wall":
                        return def(r.kind, at?.thing?.id ?? -1);
                    case "npc":
                        return def("npc", at?.npc?.id ?? -1);
                    case "ground":
                        return def("item", at?.thing?.id ?? -1);
                }
                break;
        }
        if (at === null) {
            if (name === "name") return "";
            if (name === "inCombat" || name === "sees") return false;
            // The custom client is sent no ground item's amount.
            if (name === "amount") return r.kind === "ground" ? 1 : NaN;
            return NaN;
        }
        switch (r.kind) {
            case "npc": {
                const n = at.npc;
                if (n === undefined) break;
                switch (name) {
                    case "inCombat":
                        return fighting(n.sprite);
                    case "hitsPercent": {
                        const h = v.npcMarks.get(n.index)?.hits;
                        return fighting(n.sprite) && h && h.max > 0 ? Math.round((100 * h.hits) / h.max) : NaN;
                    }
                    case "sees":
                        return sees(n.x, n.y, Number(args?.[0]), Number(args?.[1]));
                    case "shopPrice": {
                        const id = idsOf(args?.[0], "item").at(0);
                        return id === undefined ? NaN : (c.shopsSeen.get(n.id)?.get(id) ?? NaN);
                    }
                }
                break;
            }
            case "player": {
                const look = v.looks.get(at.player ?? -1);
                if (name === "name") return look?.name ?? "";
                if (name === "combatLevel") return look?.combat ?? NaN;
                break;
            }
            case "ground":
                // The custom client is sent no ground item's amount.
                if (name === "amount") return 1;
                break;
        }
        throw new Error(`a ${r.kind}'s ${name}`);
    };

    return {
        me: mine,
        of,
        test: (r, name, args, op, rhs) => {
            const x = r ? of(r, name, args) : mine(name, args);
            return typeof x === "number" && compare(x, op, rhs);
        },
    };
}
