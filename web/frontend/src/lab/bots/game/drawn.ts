// What the page draws of a bot, from what its engine reports (engine.ts `Report`): the world round it as the map draws a
// character's own view, its pack and worn items, and the game windows it has open.
import type {BankSlot, InventoryItem, OpenWindows} from "@rsc-map-renderer/livemap/api.ts";
import {EMPTY_WORLD, type WorldPools} from "@rsc-map-renderer/livemap/worldPools.ts";
import type {MapEntity} from "@rsc-map-renderer/livemap";
import {npc} from "../gamedata/index.ts";
import type {Realm} from "../lang/api.ts";
import type {Report} from "./engine.ts";
import type {Held, Looks} from "./protocol.ts";

/** A fighting mob's sprite, and those past it (the game's directions are 0 to 7). */
const FIGHTING = 8;
/** An inventory item's bits (the report's `inventory`). */
const WORN = 1;
const NOTED = 2;
/** A place's kinds (bot-lang-rs/engine link/world.rs `PlaceKey`). */
const SCENERY = 0;
/** Keys for what has no index of the world's: below any it uses. */
const THING_KEY = -20_000_000;

/** The game windows a bot has open, with the pack and bank they show, as the map's BotWindows takes them. */
export interface BotScreens {
    windows: OpenWindows;
    pack: InventoryItem[];
    bank: BankSlot[];
    bankCapacity: number | null;
}

/**
 * The world as the bot `r` sees it at world tick `tick`: the players and NPCs within its view, the ground items in its
 * grid, and `places`, each changed from the boot (`[kind, x, y, side, id × 8 + direction]`, -1 for none), over the
 * bake's: one with no object now drawn gone. An NPC of `dead`, which the world has waiting to respawn, is not drawn: a
 * kill between ticks is the world's at once, and the engine's mirror has it with the next tick. A player's look is the
 * world's now, from `looks`, so a change of gear shows at once.
 */
export function drawnWorld(
    r: Report,
    places: readonly (readonly [number, number, number, number, number])[],
    tick: number,
    realm: Realm,
    dead: ReadonlySet<number> = new Set(),
    looks: Looks = new Map(),
): WorldPools {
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
    const objects: MapEntity[] = [];
    const wallObjects: MapEntity[] = [];
    for (const [kind, x, y, side, now] of places) {
        const t = now < 0 ? thing(-1, x, y, side) : thing(now >> 3, x, y, now & 7);
        (kind === SCENERY ? objects : wallObjects).push(t);
    }
    const v = r.view;
    if (v === null) return {...EMPTY_WORLD, objects, wallObjects, tick};
    const marks = (hits: number, max: number, damage: number | null, line: string | null): Partial<MapEntity> => ({
        hp: hits,
        maxHp: max,
        ...(damage !== null ? {dmg: damage, dmgTick: tick} : {}),
        ...(line !== null ? {msg: line, msgTick: tick} : {}),
    });
    const players = v.players.map(([index, name, x, y, sprite, hits, max, combat, damage, line]): MapEntity => ({
        serverIndex: index,
        id: 0,
        name,
        x,
        z: y,
        inCombat: sprite >= FIGHTING,
        dir: sprite,
        combatLvl: combat === 255 ? null : combat,
        appearance: looks.get(index)?.appearance ?? null,
        worn: looks.get(index)?.worn ?? null,
        ...marks(hits, max, damage, line),
        sees: index === r.index,
    }));
    const npcs = v.npcs
        .filter(([index]) => !dead.has(index))
        .map(([index, id, x, y, sprite, hits, max, damage, line]): MapEntity => ({
            serverIndex: index,
            id,
            name: npc(id, realm).name,
            x,
            z: y,
            inCombat: sprite >= FIGHTING,
            dir: sprite,
            ...marks(hits, max, damage, line),
        }));
    const groundItems = v.ground.map(([x, y, id, amount]): MapEntity => ({
        ...thing(id, x, y, null),
        dir: undefined,
        amount,
    }));
    return {players, npcs, groundItems, objects, wallObjects, tick};
}

/** What the bot holds: its pack, and its equipment tab's items on a world with one (`equipmentTab`). */
export function heldOf(r: Report | null, equipmentTab: boolean): Held {
    if (r === null) return {inventory: [], equipment: equipmentTab ? [] : null};
    return {
        inventory: r.inventory.map(([id, amount, bits]) => ({id, amount, wielded: (bits & WORN) !== 0})),
        equipment: equipmentTab ? r.worn.map(([slot, id, amount]) => ({slot, id, amount})) : null,
    };
}

/** The game windows the bot has open: its bank, shop or trade, and the dialogue's options; null when none is. */
export function screensOf(r: Report): BotScreens | null {
    const windows: OpenWindows = {};
    if (r.bankOpen) {
        windows.bank = {
            notes: false,
            wornDeposits: false,
            depositAll: false,
            depositWorn: false,
            unequip: false,
            rearrange: false,
        };
    }
    if (r.shop) {
        windows.shop = {
            general: r.shop.general,
            sellModifier: r.shop.sell,
            buyModifier: r.shop.buy,
            sensitivity: r.shop.sensitivity,
            items: r.shop.items.map(([id, amount, base]) => ({id, amount, base})),
        };
    }
    const t = r.trade;
    if (t) {
        const side = (o: [number, number, boolean][]) => o.map(([id, amount, noted]) => ({id, amount, noted}));
        windows.trade = {
            partner: r.view?.players.find((p) => p[0] === t.with)?.[1] ?? "",
            mine: side(t.ours),
            theirs: side(t.theirs),
            accepted: t.accepted,
            theyAccepted: t.theyAccepted,
            confirm: t.confirm !== null,
        };
    }
    if (r.menu && r.menu.length > 0) windows.menu = [...r.menu];
    if (Object.keys(windows).length === 0) return null;
    return {
        windows,
        pack: r.inventory.map(([id, amount, bits], slot) => ({
            slot,
            id,
            amount,
            equipped: (bits & WORN) !== 0,
            noted: (bits & NOTED) !== 0,
        })),
        bank: r.bank.map(([id, amount], slot) => ({slot, id, amount})),
        bankCapacity: null,
    };
}
