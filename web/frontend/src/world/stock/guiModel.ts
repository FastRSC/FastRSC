// The stock GUI's model from what the page holds of a character: its stream's client state when the page has its stream
// (own/client.ts), and what the map's records say it holds (the inspector's holdings) otherwise
// (docs/2026-12-09-map-client.md §13.7, §13.8).
import type {ItemDefFull} from "@livemap/api";
import {HELD_NOTED, HELD_WIELDED, type Held} from "@livemap/holdings";
import {friendWorldIsStatus, type ClientState} from "../own/client.ts";
import {QUESTS} from "./quests.ts";
import {
    AUTHENTIC_FLAGS,
    type BankItem,
    emptyModel,
    type ClientFlags,
    type Exchange,
    type GuiModel,
    type InvSlot,
    type ItemInfo,
    type MinimapTerrain,
    type MinimapView,
    type Quest,
} from "./model.ts";

/** The realm's items, by id, as the GUI reads them. */
export function itemsOf(defs: Record<string, ItemDefFull>): (id: number) => ItemInfo | null {
    const cache = new Map<number, ItemInfo | null>();
    return (id) => {
        const known = cache.get(id);
        if (known !== undefined) return known;
        const d = defs[String(id)] as ItemDefFull | undefined;
        const info: ItemInfo | null = d
            ? {
                  name: d.name,
                  stackable: d.stackable === true,
                  command: d.command ?? null,
                  wearable: d.wearable === true,
                  wield: d.wield === true,
                  basePrice: d.basePrice ?? 0,
              }
            : null;
        cache.set(id, info);
        return info;
    };
}

function slotsOf(held: Held): InvSlot[] {
    return (held.inv ?? []).map(([id, amount, bits]) => ({
        id,
        amount,
        noted: (bits & HELD_NOTED) !== 0,
        wielded: (bits & HELD_WIELDED) !== 0,
    }));
}

function bankOf(held: Held): BankItem[] {
    return (held.bank ?? []).map(([id, amount]) => ({id, amount}));
}

/** What every source gives the GUI alike. */
export interface Common {
    flags?: ClientFlags;
    item: (id: number) => ItemInfo | null;
    /** The bank as last banked shown, the bank closed (`B`). */
    bankMemory: boolean;
    /** The character's combat level, as the map shows it. */
    combatLevel: number | null;
    minimap: MinimapView | null;
    terrain: MinimapTerrain | null;
}

function empty(c: Common): GuiModel {
    return {
        ...emptyModel(c.item, c.flags ?? AUTHENTIC_FLAGS),
        combatLevel: c.combatLevel,
        minimap: c.minimap,
        terrain: c.terrain,
    };
}

/** The GUI from a character's records: its inventory, and its bank for the memory. */
export function modelFromRecords(c: Common, held: Held | null): GuiModel {
    return {
        ...empty(c),
        inventory: held ? slotsOf(held) : [],
        bank: c.bankMemory && held?.bank ? {items: bankOf(held), memory: true} : null,
    };
}

/** Quests as the client lists them: the custom client's by its names and stages, the others' by the client's list. */
function questsOf(c: ClientState): Quest[] | null {
    if (c.quests === null) return null;
    if (c.quests.every((q) => q.name !== null)) {
        return c.quests.map((q) => ({name: q.name ?? "", stage: q.stage ?? (q.complete ? -1 : 0)}));
    }
    const byId = new Map(c.quests.map((q) => [q.id, q]));
    const out: Quest[] = [];
    for (const [id, name] of QUESTS) {
        const q = byId.get(id);
        if (q !== undefined) out.push({name, stage: q.complete ? -1 : 0});
    }
    return out;
}

function exchangeOf(e: ClientState["trade"]): Exchange | null {
    if (e === null) return null;
    return {
        stage: e.stage,
        withName: e.withName,
        theirs: e.theirs,
        mine: e.mine,
        rules: e.rules,
        accepted: e.accepted,
        otherAccepted: e.otherAccepted,
    };
}

/**
 * The GUI from a character's stream: what its client holds. The bank's memory comes from the records where the bank is
 * closed.
 */
export function modelFromClient(c: Common, client: ClientState, family: number, held: Held | null): GuiModel {
    const stats = client.stats;
    return {
        ...empty(c),
        inventory: client.inventory.map((i) => ({id: i.id, amount: i.amount, noted: i.noted, wielded: i.wielded})),
        equipment: client.equipment,
        stats: stats ? {current: stats.current, base: stats.base, xp: stats.xp ?? stats.base.map(() => 0)} : null,
        questPoints: client.questPoints,
        fatigue: client.fatigue === null ? null : Math.trunc((client.fatigue * 100) / 750),
        equipmentStats: client.equipmentStats,
        quests: questsOf(client),
        prayersOn: client.prayers ?? [],
        // The 38 and 69 clients' "this world", 2, as the other families' world byte for it, 99.
        friends: friendWorldIsStatus(family)
            ? client.friends.map((f) => (f.world === 2 ? {...f, world: 99} : f))
            : client.friends,
        ignores: client.ignores,
        settings: client.settings,
        privacy: client.privacy
            ? {
                  chat: client.privacy.chat,
                  private: client.privacy.private,
                  trade: client.privacy.trade,
                  duel: client.privacy.duel,
              }
            : null,
        bank: client.bank.open
            ? {items: client.bank.items, memory: false}
            : c.bankMemory && held?.bank
              ? {items: bankOf(held), memory: true}
              : null,
        bankPresets: client.presets,
        shop: client.shop.open
            ? {
                  general: client.shop.general,
                  sellModifier: client.shop.sellModifier,
                  buyModifier: client.shop.buyModifier,
                  sensitivity: client.shop.sensitivity,
                  items: client.shop.items,
              }
            : null,
        trade: exchangeOf(client.trade),
        duel: exchangeOf(client.duel),
        menu: client.menu,
        box: client.box,
    };
}
