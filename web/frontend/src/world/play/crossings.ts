// What Walk to sends to take a crossing or make a bank stop, as the session proxy's map walk sends it (rsc-map-renderer
// session-proxy-core MapWalk.java, Crossing.java, BankVisit.java and Menus.java, and nav TransportClick.java and
// WalkSession.java), from what the realm's walker file says of each (api/nav/<realm>.walk, read by walkFile.ts) beside
// nav-web's own list of them (`serverTransports`).

import type {ServerTransport} from "@rsc-map-renderer/world3d/sim/demoServer.ts";
import type {HeldItem} from "../own/client.ts";
import type {Npc} from "../own/view.ts";
import type {Command} from "../stock/model.ts";
import type {WalkTarget} from "./types.ts";

export interface Tile {
    x: number;
    z: number;
}

/** A crossing's engagement beyond nav-web's list: its conversation, its NPCs by id, and whether it uses a cutter. */
export interface CrossingSpec {
    /** Whether it opens a conversation that runs to its end before the player moves. */
    awaits: boolean;
    /** Keyword groups for its menus. */
    dialog: string[][];
    /** Whether menu N is answered by group N, rather than by whichever group matches. */
    sequenced: boolean;
    /** The NPCs it talks to by id, for when none of its spawns is in view. */
    npcIds: number[];
    /** Whether it uses the best cutter carried: a knife, else the first melee weapon. */
    cutter: boolean;
    /** The kinds of its gate's facts that refuse an item's notes as well as the item, each a key of `noteBans`. */
    refusesNotes: string[];
}

/** A bank stop the planner plans, by its tile, and what opens it. */
export interface BankSpec {
    x: number;
    z: number;
    chest: [number, number] | null;
    /** Opened by `::b` alone. */
    quick: boolean;
    /** Its bankers, by spawn index and NPC id. */
    staff: {index: number; id: number}[];
}

/**
 * How a crossing is taken (EngageSpec), as nav-web's `serverTransports` says it, for a walk planned without nav-web: its
 * target, scenery or a boundary by tile with the objects that answer it, NPCs by spawn index, or the player; its action;
 * and the items its gate wants worn. -1 for a field it has none of.
 */
export interface Engage {
    k: "obj" | "wall" | "npc" | "self";
    x: number;
    z: number;
    dir: number;
    ids: number[];
    npcs: number[];
    /**
     * A click on the target's command `cmd`, an NPC's command `cmd`, `item` used on it (-1 the best cutter), `item`'s
     * own command, or spell `spell` cast.
     */
    act: "click" | "npcCommand" | "use" | "cmd" | "cast";
    cmd: number;
    item: number;
    spell: number;
    wears: number[];
}

/** What the realm's walker file says of its crossings and bank stops (walkFile.ts `crossingsOf`). */
export interface CrossingsFile {
    crossings: Record<string, CrossingSpec>;
    knife: number;
    meleeWeapons: number[];
    banks: BankSpec[];
    /** By a kind of fact that refuses notes, the items whose notes it refuses. */
    noteBans: Record<string, number[]>;
    /** By name, how each crossing the walk can take is taken. */
    engage: Record<string, Engage>;
    /** By a kind of fact that refuses carried gear, the items it refuses carried unnoted. */
    banned: Record<string, number[]>;
    /** The foods whose carrying lets a Hits gate read the base level (nav Meals). */
    meals: number[];
}

/** What the crossings read of the character's client: an {@link OwnView}'s parts. */
export interface CrossingView {
    readonly npcs: readonly Npc[];
    readonly scenery: ReadonlyMap<number, {id: number; dir: number | null}>;
    readonly boundaries: ReadonlyMap<number, {id: number}>;
    readonly client: {
        readonly inventory: readonly HeldItem[];
        readonly equipment: ReadonlyMap<number, {id: number; amount: number}>;
        readonly bank: {readonly open: boolean; readonly items: readonly {id: number; amount: number}[]};
    };
}

export interface CrossingDeps {
    walk: (target: WalkTarget) => Command | null;
    objectSize: (id: number) => {w: number; h: number} | null;
}

const chebyshev = (a: Tile, b: Tile) => Math.max(Math.abs(a.x - b.x), Math.abs(a.z - b.z));
const tileKey = (x: number, z: number) => x * 65536 + z;

/**
 * The first option a keyword of `groups` names, -1 for none: one equal to a keyword, else one that starts with it as a
 * word, else one that contains it, ignoring case; the groups in order at each (Menus.optionFor).
 */
export function optionFor(options: readonly string[], groups: readonly (readonly string[])[]): number {
    for (let pass = 0; pass < 3; pass++) {
        for (const group of groups) {
            for (const keyword of group) {
                const k = keyword.toLowerCase();
                const i = options.findIndex((o) => {
                    const option = o.toLowerCase();
                    return pass === 0 ? option === k : pass === 1 ? option.startsWith(k + " ") : option.includes(k);
                });
                if (i >= 0) return i;
            }
        }
    }
    return -1;
}

/** The keyword groups the crossing's next menu is answered from, `answered` menus in (Crossing.groups). */
export function groupsFor(spec: CrossingSpec, answered: number): string[][] {
    if (!spec.sequenced) return spec.dialog;
    const group = spec.dialog.at(answered);
    return group ? [group] : [];
}

/** An item to use: its pack slot, or its equipment slot when it is worn off the pack (a tab world's). */
interface Picked {
    id: number;
    slot: number;
    worn: boolean;
}

/** The pack's slots (Player.INVENTORY_SIZE). */
const PACK_SLOTS = 30;

/** The item a crossing uses (EngageSpec.ItemSelector.pickFrom): its own, or the best cutter carried. */
function pickItem(view: CrossingView, item: number, cutter: boolean, file: CrossingsFile): Picked | null {
    const pack = view.client.inventory;
    const worn = [...view.client.equipment.entries()];
    const find = (id: (i: number) => boolean): Picked | null => {
        const slot = pack.findIndex((h) => id(h.id) && !h.noted);
        if (slot >= 0) return {id: pack[slot].id, slot, worn: false};
        const on = worn.find(([, e]) => id(e.id));
        return on ? {id: on[1].id, slot: on[0], worn: true} : null;
    };
    if (!cutter) return item >= 0 ? find((i) => i === item) : null;
    const melee = new Set(file.meleeWeapons);
    return find((i) => i === file.knife) ?? find((i) => melee.has(i));
}

/**
 * What a crossing that uses an item on scenery or an NPC first takes off: the item, where it is worn off the pack. The
 * client sends a worn item's use on scenery as an index past the pack's (orsc/mudclient.java:13297-13305), which the
 * page sends no command for, and refuses one on an NPC ("Please unequip your item", :13482-13487); on a boundary it
 * sends the worn item's id (:13254-13256), which crossingCommands sends. One removal a tick, as the client clicks it;
 * a reason where it cannot be taken off for the use: the pack full, or the crossing's gate wanting it worn.
 */
export function unwearFor(
    t: ServerTransport,
    spec: CrossingSpec | undefined,
    file: CrossingsFile,
    view: CrossingView,
    wears: readonly number[],
): Command | string | null {
    if (t.act !== "use" || (t.k !== "obj" && t.k !== "npc")) return null;
    const picked = pickItem(view, t.item ?? -1, spec?.cutter ?? false, file);
    if (!picked?.worn) return null;
    if (wears.includes(picked.id)) return `can't take ${t.id}: it uses an item its gate wants worn`;
    if (view.client.inventory.length >= PACK_SLOTS)
        return `can't take ${t.id}: no room in the pack to take off its item`;
    return {kind: "equipment_remove", slot: picked.slot};
}

/**
 * The commands that take the crossing `t` from the tile `from` (TransportClick.of): a click, a carried item's use or a
 * spell on its scenery or boundary, after the walk to it the client sends; a talk to or a command of the nearest of its
 * NPCs; a spell cast or an item's command on the character itself. Null while none of its NPCs is in view; a reason
 * for a crossing that cannot be taken.
 */
export function crossingCommands(
    t: ServerTransport,
    spec: CrossingSpec | undefined,
    file: CrossingsFile,
    view: CrossingView,
    from: Tile,
    deps: CrossingDeps,
): Command[] | string | null {
    const item = (): Picked | string => {
        const picked = pickItem(view, t.item ?? -1, spec?.cutter ?? false, file);
        return picked ?? `nothing carried to take ${t.id}`;
    };
    // A worn item off the pack is taken off before its use on scenery or an NPC (unwearFor).
    const used = (): number | string => {
        const picked = item();
        if (typeof picked === "string") return picked;
        return picked.worn ? `can't take ${t.id} with a worn item` : picked.slot;
    };
    const x = t.x ?? 0;
    const z = t.z ?? 0;
    switch (t.k) {
        case "obj": {
            const obj = view.scenery.get(tileKey(x, z));
            const dir = obj?.dir ?? 0;
            const id = obj?.id ?? -1;
            const target: WalkTarget = {kind: "object", x, z, dir, id, ...placed(deps.objectSize(id), dir)};
            let act: Command;
            if (t.act === "cast") {
                act = {kind: "cast_object", spell: t.spell ?? -1, x, z};
            } else if (t.act === "use") {
                const slot = used();
                if (typeof slot === "string") return slot;
                act = {kind: "use_on_object", slot, x, z};
            } else {
                act = {kind: t.cmd === 2 ? "object_command2" : "object_command1", x, z};
            }
            return withWalk(deps.walk(target), act, t);
        }
        case "wall": {
            const dir = t.dir ?? 0;
            const wall = view.boundaries.get(tileKey(x, z) * 4 + (dir & 3));
            const target: WalkTarget = {kind: "boundary", x, z, dir, id: wall?.id ?? -1};
            let act: Command;
            if (t.act === "use") {
                const picked = item();
                if (typeof picked === "string") return picked;
                // A worn item off the pack as slot -1 and its id (orsc/mudclient.java:13254-13256), which the server
                // takes on a tab world (Interactions.useOnBoundary).
                act = picked.worn
                    ? {kind: "use_on_boundary", slot: -1, x, z, dir, id: picked.id}
                    : {kind: "use_on_boundary", slot: picked.slot, x, z, dir};
            } else {
                act = {kind: t.cmd === 2 ? "boundary_command2" : "boundary_command1", x, z, dir};
            }
            return withWalk(deps.walk(target), act, t);
        }
        case "npc": {
            const npc = nearestNpc(view.npcs, t.npcs ?? [], spec?.npcIds ?? [], from);
            if (!npc) return null;
            if (t.act === "npcCommand")
                return [{kind: t.cmd === 2 ? "npc_command2" : "npc_command1", index: npc.index}];
            // The item the crossing names used on the NPC (EngageSpec.Action.UseItem), where the proxy's click talks to it
            // (TransportClick.of); the server follows the NPC to take it (Interactions.useOnNpc).
            if (t.act === "use") {
                const slot = used();
                if (typeof slot === "string") return slot;
                return [{kind: "use_on_npc", slot, index: npc.index}];
            }
            return [{kind: "npc_talk", index: npc.index}];
        }
        case "self": {
            if (t.act === "cast") return [{kind: "cast_self", spell: t.spell ?? -1}];
            if (t.act !== "cmd") return `can't take ${t.id}`;
            const picked = item();
            if (typeof picked === "string") return picked;
            // The item's first command, as ItemCommandPacket and WornItemCommandPacket send it.
            return [
                picked.worn
                    ? {kind: "equipment_command", slot: picked.slot, command: 0}
                    : {kind: "inv_command", slot: picked.slot, command: 0},
            ];
        }
    }
}

function withWalk(walk: Command | null, act: Command, t: ServerTransport): Command[] | string {
    return walk ? [walk, act] : `can't reach ${t.id}`;
}

/** The nearest NPC in view of the crossing's spawns, else the nearest of its ids (TransportClick.nearest). */
export function nearestNpc(
    npcs: readonly Npc[],
    indexes: readonly number[],
    ids: readonly number[],
    from: Tile,
): Npc | null {
    let spawned: Npc | null = null;
    let same: Npc | null = null;
    const nearer = (best: Npc | null, n: Npc) =>
        !best || chebyshev(from, {x: n.x, z: n.y}) < chebyshev(from, {x: best.x, z: best.y}) ? n : best;
    for (const n of npcs) {
        if (indexes.includes(n.index)) spawned = nearer(spawned, n);
        else if (ids.includes(n.id)) same = nearer(same, n);
    }
    return spawned ?? same;
}

/** The equip a crossing needs before it is taken: the first of `wears` carried and not worn (WalkSession.assertWorn). */
export function wearFor(view: CrossingView, wears: readonly number[]): Command | null {
    const pack = view.client.inventory;
    const worn = (id: number) =>
        pack.some((h) => h.id === id && h.wielded) || [...view.client.equipment.values()].some((e) => e.id === id);
    for (const id of wears) {
        if (worn(id)) continue;
        const slot = pack.findIndex((h) => h.id === id && !h.noted && !h.wielded);
        if (slot >= 0) return {kind: "inv_equip", slot};
    }
    return null;
}

/** A footprint as placed: its width and height swapped by any direction but 0 and 4. */
export function placed(size: {w: number; h: number} | null, dir: number): {w: number; h: number} {
    const w = size?.w ?? 1;
    const h = size?.h ?? 1;
    return dir === 0 || dir === 4 ? {w, h} : {w: h, h: w};
}

/** The menu options that open a bank: a banker's, then a staffed chest's (BankVisit.BANK_OPTION). */
export const BANK_OPTION = [["access my bank account"], ["use bank chest"]];

/** What opens the bank: its chest, `::b`, or its nearest banker in view (BankVisit.open); null for none in view. */
export function bankOpener(bank: BankSpec | null, view: CrossingView, from: Tile): Command | null {
    if (!bank) return null;
    if (bank.chest) return {kind: "object_command1", x: bank.chest[0], z: bank.chest[1]};
    if (bank.quick) return {kind: "chat", text: "::b"};
    const banker = view.npcs
        .filter((n) => bank.staff.some((s) => s.index === n.index && s.id === n.id))
        .reduce<Npc | null>(
            (best, n) =>
                !best || chebyshev(from, {x: n.x, z: n.y}) < chebyshev(from, {x: best.x, z: best.y}) ? n : best,
            null,
        );
    return banker ? {kind: "npc_talk", index: banker.index} : null;
}

const count = (pack: readonly HeldItem[], id: number, noted: boolean) =>
    pack.reduce((n, h) => (h.id === id && h.noted === noted ? n + h.amount : n), 0);

/**
 * The deposits, then the withdrawals, that leave the pack holding at most `deposit` and at least `withdraw` of each
 * item, and `notes` of each item's notes (BankVisit.settle).
 */
export function bankMoves(
    view: CrossingView,
    withdraw: Readonly<Record<number, number>>,
    deposit: Readonly<Record<number, number>>,
    notes: Readonly<Record<number, number>> = {},
): Command[] {
    const pack = view.client.inventory;
    const moves: Command[] = [];
    for (const [key, most] of Object.entries(deposit)) lower(pack, Number(key), false, most, moves);
    for (const [key, most] of Object.entries(notes)) lower(pack, Number(key), true, most, moves);
    const raise = (id: number, noted: boolean, least: number) => {
        const missing = least - count(pack, id, noted);
        const banked = view.client.bank.items.reduce((n, b) => (b.id === id ? n + b.amount : n), 0);
        if (missing > 0 && banked > 0)
            moves.push({kind: "bank_withdraw", id, amount: Math.min(missing, banked), noted});
    };
    for (const [key, least] of Object.entries(withdraw)) raise(Number(key), false, least);
    for (const [key, least] of Object.entries(notes)) raise(Number(key), true, least);
    return moves;
}

/**
 * The deposit that leaves at most `most` of the item in one form (BankVisit.lower). The server deposits from the last
 * slot holding the item, noted or not: to take the excess of one form, the deposit also takes the other form's slots
 * behind it, and withdrawals right after it put those back.
 */
function lower(pack: readonly HeldItem[], id: number, noted: boolean, most: number, moves: Command[]): void {
    const excess = count(pack, id, noted) - most;
    if (excess <= 0) return;
    let taken = 0;
    let behindNoted = 0;
    let behindUnnoted = 0;
    for (let i = pack.length - 1; i >= 0 && taken < excess; i--) {
        const h = pack[i];
        if (h.id !== id) continue;
        if (h.noted === noted) taken += Math.min(h.amount, excess - taken);
        else if (h.noted) behindNoted += h.amount;
        else behindUnnoted += h.amount;
    }
    moves.push({kind: "bank_deposit", id, amount: behindNoted + behindUnnoted + excess, uncert: false});
    if (behindUnnoted > 0) moves.push({kind: "bank_withdraw", id, amount: behindUnnoted, noted: false});
    if (behindNoted > 0) moves.push({kind: "bank_withdraw", id, amount: behindNoted, noted: true});
}

/** What the pack holds of the stop's items, both forms: unchanged after its moves, the bank refused them. */
export function heldOf(
    view: CrossingView,
    withdraw: Readonly<Record<number, number>>,
    deposit: Readonly<Record<number, number>>,
    notes: Readonly<Record<number, number>> = {},
): string {
    const ids = [...Object.keys(deposit), ...Object.keys(withdraw), ...Object.keys(notes)].map(Number);
    const pack = view.client.inventory;
    return ids.map((id) => `${count(pack, id, false)}/${count(pack, id, true)}`).join(" ");
}

/**
 * The items whose notes the pack holds and a crossing of `specs` refuses (nav Engine.refusedBy): its planner, told only
 * the pack's items (PlanAccountInput), cannot see them.
 */
export function refusedNotes(
    view: CrossingView,
    specs: readonly (CrossingSpec | undefined)[],
    file: CrossingsFile,
): number[] {
    const banned = new Set<number>();
    for (const spec of specs)
        for (const kind of spec?.refusesNotes ?? []) for (const id of file.noteBans[kind] ?? []) banned.add(id);
    const out = new Set<number>();
    for (const h of view.client.inventory) if (h.noted && banned.has(h.id)) out.add(h.id);
    return [...out];
}
