// The commands' golden fixture (commands.golden.json): each case's command, what the client holds when it is sent, the
// bytes Client_Base would write for it, and the records the world's custom parser makes of them, which the server's
// MapCommandsGoldenTest reads the same bytes into.
import {ClientSide, type EncodeContext} from "./encode.ts";
import {AUTHENTIC_FLAGS, type ClientFlags, type Command, emptyModel, type Offer} from "../stock/model.ts";

/** What a case's client holds, as far as its command reads it. */
export interface GoldenModel {
    inventory?: {id: number; amount: number; noted?: boolean}[];
    /** Worn items by equipment slot. */
    equipment?: Record<string, {id: number; amount: number}>;
    bank?: {id: number; amount: number}[];
    shop?: {id: number; amount: number}[];
    trade?: {mine: Offer[]};
    duel?: {rules: boolean[]};
    privacy?: {chat: number; private: number; trade: number; duel: number};
}

export interface GoldenCase {
    name: string;
    /** The realm's flags where they differ from the file's. */
    flags?: Partial<ClientFlags>;
    model?: GoldenModel;
    side?: {certMode?: boolean; duel?: Offer[]};
    command: Command;
    /** The packets, hex; null for a command that sends nothing. */
    hex: string | null;
    /** Each packet's record as the parser reads it: its op, and the fields named (a coordinate as `{x, y}`). */
    inbound: Record<string, unknown>[];
}

export interface Golden {
    /** The realm's flags every case starts from. */
    flags: Partial<ClientFlags>;
    /** The stackable items' ids. */
    stackable: number[];
    cases: GoldenCase[];
}

export function contextOf(g: Golden, c: GoldenCase): EncodeContext {
    const stackable = new Set(g.stackable);
    const model = emptyModel(
        (id) => ({
            name: `item ${id}`,
            stackable: stackable.has(id),
            command: null,
            wearable: false,
            wield: false,
            basePrice: 0,
        }),
        {...AUTHENTIC_FLAGS, ...g.flags, ...c.flags},
    );
    const m = c.model ?? {};
    model.inventory = (m.inventory ?? []).map((i) => ({
        id: i.id,
        amount: i.amount,
        noted: i.noted ?? false,
        wielded: false,
    }));
    model.equipment = new Map(Object.entries(m.equipment ?? {}).map(([slot, e]) => [Number(slot), e]));
    if (m.bank) model.bank = {items: m.bank, memory: false};
    if (m.shop) {
        model.shop = {
            general: false,
            sellModifier: 0,
            buyModifier: 0,
            sensitivity: 0,
            items: m.shop.map((i) => ({...i, base: i.amount})),
        };
    }
    const exchange = {stage: "offer" as const, withName: null, theirs: [], accepted: false, otherAccepted: false};
    if (m.trade) model.trade = {...exchange, mine: m.trade.mine.map((o) => ({...o})), rules: null};
    if (m.duel) model.duel = {...exchange, mine: null, rules: m.duel.rules};
    if (m.privacy) model.privacy = m.privacy;
    const side = new ClientSide();
    side.certMode = c.side?.certMode ?? false;
    side.sync(model);
    side.duel = (c.side?.duel ?? []).map((o) => ({...o}));
    return {model, side};
}

export const hex = (b: Uint8Array | null): string | null =>
    b === null ? null : [...b].map((v) => v.toString(16).padStart(2, "0")).join("");
