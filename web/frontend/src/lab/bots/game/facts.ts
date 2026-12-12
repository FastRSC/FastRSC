// What a lab bot's script reads (`ClientView`), answered from its client: what the world's packets told it, the region
// and collision its client keeps, and the game's data (gamedata) for what no packet carries.
import type {Npc, Thing} from "../../../world/own/view.ts";
import {reaches, walkCommand} from "../../../world/play/walk.ts";
import {shopPrice} from "../../../world/stock/shop.ts";
import {
    item as itemData,
    itemNamed,
    npc as npcData,
    prayerNamed,
    scenery as sceneryData,
    SKILLS,
    wall as wallData,
} from "../gamedata/index.ts";
import {COMBAT_STYLES} from "../lang/host.ts";
import {compare, type ClientView, type Fact, type Ref} from "../world.ts";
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
    /** The ticks out of a fight since the bot last moved. */
    still: number;
}

/** The client's view of the world, for a script. */
export function clientView(c: LabClient, refs: Refs, followed: Followed): ClientView {
    const v = c.view;
    const w = c.world;
    if (v === null || w === null) throw new Error(`${c.name} is not logged in`);
    const me = v.self;
    const client = v.client;
    const names = (a: unknown): string[] => (Array.isArray(a) ? a.map(String) : [String(a)]);
    const ref = (kind: Ref["kind"], id: number): Ref => ({kind, id});
    // Of things as far, a square's side before its corner: the one a click on reaches without a step, so that
    // the nearest stays the nearest once the bot stands beside it.
    const away = (t: {x: number; y: number}) => {
        const dx = t.x - me.x;
        const dy = t.y - me.y;
        return dist(t.x, t.y, me.x, me.y) * 1024 + dx * dx + dy * dy;
    };
    const byDistance = <T extends {x: number; y: number}>(xs: Iterable<T>) => [...xs].sort((a, b) => away(a) - away(b));
    const itemName = (id: number) => (id >= 0 ? itemData(id).name : "");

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
    const count = (items: string[]) =>
        inv.filter((i) => items.includes(itemName(i.id))).reduce((n, i) => n + i.amount, 0);
    const shopItem = (item: string) =>
        client.shop.open ? client.shop.items.find((i) => itemName(i.id) === item) : undefined;
    const lastMessage = () => c.heard.at(-1);
    /** The NPC on the bot's tile in its fight. */
    const opponent = () =>
        fighting(me.sprite) ? v.npcs.find((n) => n.x === me.x && n.y === me.y && fighting(n.sprite)) : undefined;

    const itemFact = (id: number, fact: string): Fact | undefined => {
        const d = id >= 0 ? itemData(id) : null;
        switch (fact) {
            case "name":
                return d?.name ?? "";
            case "command":
                return d?.command ?? "";
            case "stackable":
            case "members":
            case "wearable":
                return d?.[fact] ?? false;
            case "value":
            case "heals":
            case "wieldLevel":
                return d?.[fact] ?? NaN;
            case "wieldSkill":
                return d?.wieldSkill ?? "";
            default:
                return undefined;
        }
    };

    const mine = (name: string, args: unknown[] | null): Fact => {
        const a = args ?? [];
        const stats = client.stats;
        const skill = SKILLS.indexOf(String(a[0]) as (typeof SKILLS)[number]);
        switch (name) {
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
            case "fatigue":
                return client.fatigue === null ? NaN : Math.trunc((client.fatigue * 100) / 750);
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
                const p = prayerNamed(String(a[0]));
                return p !== null && client.prayers?.[p.id] === true;
            }
            case "walking":
                return followed.walkingTo !== null;
            case "stillTicks":
                return followed.still;
            case "batching":
                return false;
            case "deaths":
                return client.deaths;
            case "lastMessage":
                return lastMessage()?.text ?? "";
            case "lastMessageAt":
                return lastMessage()?.tick ?? NaN;
            case "messages":
                return c.heardNow.map((h) => h.text);
            case "inventory":
                return inv.map((_, i) => ref("slot", i));
            case "freeSlots":
                return INV_SIZE - inv.length;
            case "item": {
                for (const want of names(a[0])) {
                    const i = inv.findIndex((x) => itemName(x.id) === want);
                    if (i >= 0) return ref("slot", i);
                }
                return ref("slot", -1);
            }
            case "itemInfo":
                return ref("item", itemNamed(String(a[0]))?.id ?? -1);
            case "count":
                return count(names(a[0]));
            case "reachable": {
                const x = Number(a[0]);
                const y = Number(a[1]);
                return blocked(x, y) ? reaches(w, x, y) : walkCommand(w, {kind: "tile", x, z: y}) !== null;
            }
            case "blocked":
                return blocked(Number(a[0]), Number(a[1]));
            case "wearing":
                return inv.some((i) => i.wielded && names(a[0]).includes(itemName(i.id)));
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
                const want = names(a[0]);
                const t = byDistance(v.scenery.values()).find((x) => want.includes(sceneryData(x.id).name));
                return t ? sceneryRef(t) : ref("scenery", -1);
            }
            case "nearestWall": {
                const want = names(a[0]);
                const t = byDistance(v.boundaries.values()).find((x) => want.includes(wallData(x.id).name));
                return t ? wallRef(t) : ref("wall", -1);
            }
            case "nearestNpc": {
                const want = names(a[0]);
                const n = byDistance(v.npcs).find((x) => want.includes(npcData(x.id).name));
                return n ? npcRef(n) : ref("npc", -1);
            }
            case "nearestGroundItem": {
                const want = names(a[0]);
                const g = byDistance(grounds().map((x) => ({x: x.t.x, y: x.t.y, id: x.t.id, r: x.r}))).find((x) =>
                    want.includes(itemName(x.id)),
                );
                return g ? g.r : ref("ground", -1);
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
                const want = names(a[0]);
                let n = 0;
                for (const [id, amount] of seen) if (want.includes(itemName(id))) n += amount;
                return n;
            }
            case "shopOpen":
                return client.shop.open;
            case "shopStock":
                return shopItem(String(a[0]))?.amount ?? 0;
            case "shopPrice": {
                const s = shopItem(String(a[0]));
                const sh = client.shop;
                if (!s) return NaN;
                return shopPrice(itemData(s.id).value, s.base, sh.buyModifier, true, 1, s.amount, sh.sensitivity ?? 1);
            }
            default:
                throw new Error(`bot.${name}`);
        }
    };

    const of = (r: Ref, name: string, args: unknown[] | null): Fact => {
        if (r.kind === "item") {
            const f = itemFact(r.id, name);
            if (f === undefined) throw new Error(`an item's ${name}`);
            return f;
        }
        if (r.kind === "slot") {
            const slot = r.id >= 0 ? inv.at(r.id) : undefined;
            switch (name) {
                case "exists":
                    return slot != null;
                case "amount":
                    return slot?.amount ?? 0;
                case "worn":
                    return slot?.wielded ?? false;
            }
            const f = itemFact(slot?.id ?? -1, name);
            if (f === undefined) throw new Error(`an item's ${name}`);
            return f;
        }
        const at = r.id >= 0 ? locate(r) : null;
        switch (name) {
            case "exists":
                return at !== null;
            case "x":
                return at ? at.x : NaN;
            case "y":
                return at ? at.y : NaN;
            case "distance":
                return at ? dist(at.x, at.y, me.x, me.y) : Infinity;
        }
        if (at === null) {
            if (name === "gives" || name === "gives2") return [];
            if (["name", "command1", "command2", "command", "wieldSkill"].includes(name)) return "";
            if (["inCombat", "stackable", "members", "wearable", "sees"].includes(name)) return false;
            return NaN;
        }
        switch (r.kind) {
            case "scenery": {
                const d = sceneryData(at.thing?.id ?? 0);
                if (name === "name") return d.name;
                if (name === "command1") return d.command1;
                if (name === "command2") return d.command2;
                if (name === "width") return d.width;
                if (name === "height") return d.height;
                if (name === "level") return d.gathers[0]?.level ?? NaN;
                if (name === "gives") return d.gathers[0]?.gives ?? [];
                if (name === "level2") return d.gathers[1]?.level ?? NaN;
                if (name === "gives2") return d.gathers[1]?.gives ?? [];
                break;
            }
            case "wall": {
                const d = wallData(at.thing?.id ?? 0);
                if (name === "name") return d.name;
                if (name === "command1") return d.command1;
                if (name === "command2") return d.command2;
                break;
            }
            case "npc": {
                const n = at.npc;
                if (n === undefined) break;
                const d = npcData(n.id);
                switch (name) {
                    case "name":
                    case "command1":
                    case "command2":
                    case "combatLevel":
                    case "maxHit":
                    case "attack":
                    case "strength":
                    case "defense":
                    case "hits":
                        return d[name];
                    case "inCombat":
                        return fighting(n.sprite);
                    case "hitsPercent": {
                        const h = v.npcMarks.get(n.index)?.hits;
                        return fighting(n.sprite) && h && h.max > 0 ? Math.round((100 * h.hits) / h.max) : NaN;
                    }
                    case "sees":
                        return sees(n.x, n.y, Number(args?.[0]), Number(args?.[1]));
                    case "shopPrice": {
                        const id = itemNamed(String(args?.[0]))?.id;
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
            case "ground": {
                // The custom client is sent no ground item's amount.
                if (name === "amount") return 1;
                const f = itemFact(at.thing?.id ?? -1, name);
                if (f !== undefined) return f;
                break;
            }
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
