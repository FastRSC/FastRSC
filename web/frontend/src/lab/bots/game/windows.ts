import type {BankSlot, ExchangeSides, InventoryItem, OpenWindows} from "@rsc-map-renderer/livemap/api.ts";
import type {ClientState, Exchange} from "../../../world/own/client.ts";
import type {Look} from "../../../world/own/view.ts";

/** The game windows a bot's client has open, with the pack and bank they show, as the map's BotWindows takes them. */
export interface BotScreens {
    windows: OpenWindows;
    pack: InventoryItem[];
    bank: BankSlot[];
    bankCapacity: number | null;
}

/**
 * What the client `c` has open: its bank, shop, trade or duel, and the dialogue's options; null when none is. Only shown,
 * so the bank's moves are all off. `looks` names the other side of a trade or duel before its confirm screen does.
 */
export function openWindows(c: ClientState, looks: ReadonlyMap<number, Look>): BotScreens | null {
    const windows: OpenWindows = {};
    if (c.bank.open) {
        windows.bank = {
            notes: false,
            wornDeposits: false,
            depositAll: false,
            depositWorn: false,
            unequip: false,
            rearrange: false,
        };
    }
    if (c.shop.open) {
        windows.shop = {
            general: c.shop.general,
            sellModifier: c.shop.sellModifier,
            buyModifier: c.shop.buyModifier,
            // A family whose packet does not carry it sends its stock's offset alone, which 1 scales as it is.
            sensitivity: c.shop.sensitivity ?? 1,
            items: c.shop.items.map((i) => ({id: i.id, amount: i.amount, base: i.base})),
        };
    }
    if (c.trade) windows.trade = {partner: partnerOf(c.trade, looks), ...sides(c.trade)};
    if (c.duel) {
        const [noRetreat = false, noMagic = false, noPrayer = false, noWeapons = false] = c.duel.rules ?? [];
        windows.duel = {
            opponent: partnerOf(c.duel, looks),
            ...sides(c.duel),
            noRetreat,
            noMagic,
            noPrayer,
            noWeapons,
        };
    }
    if (c.menu && c.menu.length > 0) windows.menu = [...c.menu];
    if (Object.keys(windows).length === 0) return null;
    return {
        windows,
        pack: c.inventory.map((i, slot) => ({
            slot,
            id: i.id,
            amount: i.amount,
            equipped: i.wielded,
            noted: i.noted,
        })),
        bank: c.bank.items.map((i, slot) => ({slot, id: i.id, amount: i.amount})),
        bankCapacity: c.bank.max,
    };
}

function partnerOf(e: Exchange, looks: ReadonlyMap<number, Look>): string {
    return e.withName ?? looks.get(e.with)?.name ?? "";
}

function sides(e: Exchange): ExchangeSides {
    return {
        mine: (e.mine ?? []).map((o) => ({...o})),
        theirs: e.theirs.map((o) => ({...o})),
        accepted: e.accepted,
        theyAccepted: e.otherAccepted,
        confirm: e.stage === "confirm",
    };
}
