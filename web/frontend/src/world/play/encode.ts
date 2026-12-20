// The custom client's packets for the page's commands (docs/2026-11-24-world-map.md §7.8): Client_Base's at version
// 10009 under the realm's flags, each framed as a bot channel's DATA carries it, a u16 length counting the opcode, the
// opcode, the payload (orsc/net/Network_Base.java:144-199), with no ISAAC. The world reads them with its custom parser
// (`fastrsc.server.protocol.custom.Parser`). Line numbers are Client_Base orsc/mudclient.java's unless a comment names
// another file; most commands are handleMenuItemClicked's (:13165-13720).
import {clientByte, encipher} from "../own/chat.ts";
import type {Command, GuiModel, Offer} from "../stock/model.ts";

/** checkConnection (:1633-1646): the heartbeat, 67, goes when nothing was written for 5 s. */
export const HEARTBEAT_MS = 5_000;

/** A trade offer's items at most (:17875, :17883), and a duel stake's (:11484, :11492). */
const TRADE_MAX = 12;
const DUEL_MAX = 8;
/** A walk's turns at most (:18131). */
const WALK_MAX = 25;

/**
 * What the client keeps of its own that the server does not send it back, one for each control: its trade offer,
 * which the server's trade item packet replaces (PacketHandler.java:2581-2591); its duel stake, which only the opening
 * duel window clears (PacketHandler.java:2497), here cleared while the page holds no duel window; and the custom bank's
 * cert mode as it last sent it (CustomBankInterface.java:1113-1118), off at login (:15912).
 */
export class ClientSide {
    trade: Offer[] = [];
    duel: Offer[] = [];
    certMode = false;
    private tradeSeen: readonly Offer[] | null = null;

    /** Takes what the character's stream says: the trade offer the server sent back, a window closed. */
    sync(model: GuiModel): void {
        const mine = model.trade?.mine ?? null;
        if (mine !== this.tradeSeen) {
            this.tradeSeen = mine;
            this.trade = (mine ?? []).map((o) => ({...o}));
        }
        if (model.duel === null) this.duel = [];
    }
}

/** What a command is encoded against: what the client holds, and what it keeps of its own. */
export interface EncodeContext {
    model: GuiModel;
    side: ClientSide;
}

/** Packets as the client's stream writes them (orsc/buffers/RSBuffer.java). */
class Packets {
    private readonly b: number[] = [];
    private start = 0;

    /** newPacket: the length's two bytes, then the opcode. */
    op(opcode: number): this {
        this.end();
        this.start = this.b.length;
        this.b.push(0, 0, opcode);
        return this;
    }

    u8(v: number): this {
        this.b.push(v & 0xff);
        return this;
    }

    u16(v: number): this {
        this.b.push((v >> 8) & 0xff, v & 0xff);
        return this;
    }

    u32(v: number): this {
        this.b.push((v >>> 24) & 0xff, (v >> 16) & 0xff, (v >> 8) & 0xff, v & 0xff);
        return this;
    }

    /** putString (RSBuffer.java:108-118): the string's bytes, then a newline. */
    str(s: string): this {
        for (const c of new TextEncoder().encode(s)) this.b.push(c);
        this.b.push(10);
        return this;
    }

    /** putNullThenString (RSBuffer.java:30-45): a zero, the string as the client's bytes, a zero. */
    nullStr(s: string): this {
        this.b.push(0);
        for (let i = 0; i < s.length; i++) this.b.push(clientByte(s.charCodeAt(i)));
        this.b.push(0);
        return this;
    }

    raw(bytes: Uint8Array): this {
        for (const c of bytes) this.b.push(c);
        return this;
    }

    /** finishPacket: the length the packet took, its opcode counted. */
    private end(): void {
        if (this.b.length === 0) return;
        const n = this.b.length - this.start - 2;
        this.b[this.start] = (n >> 8) & 0xff;
        this.b[this.start + 1] = n & 0xff;
    }

    bytes(): Uint8Array {
        this.end();
        return Uint8Array.from(this.b);
    }
}

const one = (opcode: number): Uint8Array => new Packets().op(opcode).bytes();

/** The heartbeat (:1643-1644). */
export const heartbeatPacket = (): Uint8Array => one(67);

/** The Logout button's (sendLogout, :15960-15983). */
export const logoutPacket = (): Uint8Array => one(102);

/** getInventoryCount (:11673-11690): a stack's amount, or one for each unstacked item; of `noted` alone unless null. */
function countOf(model: GuiModel, id: number, noted: boolean | null): number {
    let count = 0;
    for (const s of model.inventory) {
        if (s.id !== id || (noted !== null && s.noted !== noted)) continue;
        count += model.item(id)?.stackable === true || s.noted ? s.amount : 1;
    }
    return count;
}

const stackable = (model: GuiModel, id: number): boolean => model.item(id)?.stackable === true;

/** A trade offer or a duel stake as packet 46 or 33 carries it, whole (:17899-17908, :11380-11389). */
function offerList(opcode: number, list: readonly Offer[]): Uint8Array {
    const p = new Packets().op(opcode).u8(list.length);
    for (const o of list)
        p.u16(o.id)
            .u32(o.amount)
            .u16(o.noted ? 1 : 0);
    return p.bytes();
}

/**
 * tradeOffer (:17829-17911) of `count` from inventory slot `slot`. The client also refuses an untradeable item with a
 * message; the page holds no untradeable flag, and the world refuses it too (Trades.java's check).
 */
function tradeOffer(model: GuiModel, list: Offer[], slot: number, count: number): boolean {
    const item = model.inventory.at(slot);
    if (item === undefined) return false;
    const stacks = stackable(model, item.id) || item.noted;
    let offered = 0;
    let success = false;
    for (const t of list) {
        if (t.id !== item.id || t.noted !== item.noted) continue;
        if (stacks) {
            t.amount = Math.min(t.amount + count, item.amount);
            success = true;
        } else {
            offered++;
        }
    }
    const available = countOf(model, item.id, item.noted);
    if (available <= offered) success = true;
    if (!success) {
        for (let l = 0; l < count && list.length < TRADE_MAX && available > offered; l++) {
            list.push({id: item.id, amount: 1, noted: item.noted});
            success = true;
            offered++;
            if (l === 0 && stacks) {
                list[list.length - 1].amount = Math.min(count, item.amount);
                break;
            }
        }
    }
    return success;
}

/** tradeRemove (:17918-17968) and duelRemoveItem (:11343-11391): `count` of the offer's item at `index`. */
function removeFrom(model: GuiModel, list: Offer[], index: number, count: number): boolean {
    const item = list.at(index);
    if (item === undefined) return false;
    if (stackable(model, item.id) || item.noted) {
        item.amount -= count;
        if (item.amount <= 0) list.splice(index, 1);
    } else {
        let removed = 0;
        for (let j = 0; j < list.length && removed < count; j++) {
            if (list[j].id === item.id && !list[j].noted) {
                list.splice(j--, 1);
                removed++;
            }
        }
    }
    return true;
}

/** getEquipmentItems (:18339-18358): the worn items in slot order; null for none. */
function worn(model: GuiModel): {id: number; amount: number}[] | null {
    const out = [...model.equipment.entries()].sort(([a], [b]) => a - b).map(([, e]) => e);
    return out.length === 0 ? null : out;
}

/** duelStakeItem (:11397-11518) of `count` from inventory slot `index`, or from the worn items with `equipment`. */
function duelStake(model: GuiModel, list: Offer[], index: number, count: number, equipment: boolean): boolean {
    const tab = model.flags.equipmentTab;
    const wornItems = worn(model);
    let pick: {id: number; amount: number; noted: boolean};
    let held: number;
    if (equipment) {
        const w = wornItems?.at(index);
        if (w === undefined) return false;
        pick = {id: w.id, amount: w.amount, noted: false};
        held = countOf(model, w.id, false);
    } else {
        const s = model.inventory.at(index);
        if (s === undefined) return false;
        pick = s;
        held = countOf(model, s.id, s.noted);
    }
    if (tab && wornItems?.some((w) => w.id === pick.id)) held++;
    const stacks = stackable(model, pick.id);
    if (tab && stacks && equipment) return false;
    let hits = 0;
    let success = false;
    for (const d of list) {
        if (d.id !== pick.id || d.noted !== pick.noted) continue;
        if (stacks || d.noted) {
            d.amount = Math.min(d.amount + count, pick.amount);
            success = true;
        } else {
            hits++;
        }
    }
    if (hits >= held) success = true;
    if (!success) {
        for (let v = 0; v < count && list.length < DUEL_MAX && hits < held; v++) {
            list.push({id: pick.id, amount: 1, noted: pick.noted});
            hits++;
            success = true;
            if (v === 0 && (stacks || pick.noted)) {
                list[list.length - 1].amount = Math.min(pick.amount, count);
                break;
            }
        }
    }
    return success;
}

/** The shop's stock of `id` as the client sends it with a buy or a sell (shopItemCount, :3897-3901). */
function shopStock(model: GuiModel, id: number): number | null {
    const shop = model.shop;
    if (shop === null) return null;
    return shop.items.find((i) => i.id === id)?.amount ?? 0;
}

const SETTING_INDEX = {camera: 0, mouse: 1, sound: 2} as const;

/**
 * The packets `c` sends, concatenated; null for a command that sends nothing by itself: one the client answers
 * locally or that only selects (Use, a spell, Examine, closing the message box), one that opens a prompt (an amount of
 * AMOUNT_X, adding a friend or an ignore, a message's text), one the client's state refuses (an offer with no window
 * open, a worn item used on what refuses it), and a click on the minimap, which the page paths into a `walk`. Targeted
 * commands send their own packet alone: the client's walk to the target before it is a `walk` of its own.
 */
export function encodeCommand(c: Command, ctx: EncodeContext): Uint8Array | null {
    const {model, side} = ctx;
    side.sync(model);
    const p = new Packets();
    switch (c.kind) {
        case "heartbeat":
            return heartbeatPacket();
        case "logout":
            return logoutPacket();
        // The ones that select, prompt or answer locally.
        case "inv_use":
        case "equipment_use":
        case "cast_spell":
        case "inv_examine":
        case "box_close":
        case "friend_add":
        case "ignore_add":
        case "message":
        case "report":
        case "walk_minimap":
            return null;
        case "walk": {
            // walkToArea (:18096-18145): a walk to an entity with no turns, on a tile whose x is a multiple of 5, carries
            // one turn of nothing (:18127-18129).
            const steps =
                c.entity && c.steps.length === 0 && c.x % 5 === 0 ? [{dx: 0, dz: 0}] : c.steps.slice(0, WALK_MAX);
            p.op(c.entity ? 16 : 187)
                .u16(c.x)
                .u16(c.z);
            for (const s of steps) p.u8(s.dx).u8(s.dz);
            return p.bytes();
        }
        case "walk_waypoints": {
            p.op(187).u16(c.x).u16(c.z);
            for (const s of c.steps) p.u8(s.dx).u8(s.dz);
            return p.bytes();
        }
        // The inventory (:13354-13461).
        case "inv_unequip":
            return p.op(170).u16(c.slot).bytes();
        case "inv_equip":
            return p.op(169).u16(c.slot).bytes();
        case "inv_command":
            return p.op(90).u16(c.slot).u32(1).u8(c.command).bytes();
        case "inv_command_all": {
            const s = model.inventory.at(c.slot);
            if (s === undefined) return null;
            return p
                .op(90)
                .u16(c.slot)
                .u32(countOf(model, s.id, null))
                .u8(0)
                .bytes();
        }
        case "inv_drop": {
            const s = model.inventory.at(c.slot);
            if (s === undefined) return null;
            return p.op(246).u16(c.slot).u32(s.amount).bytes();
        }
        case "inv_drop_x":
            // The amount prompt's DROP_X (:6174-6191).
            if (c.amount < 0) return null;
            return p.op(246).u16(c.slot).u32(c.amount).bytes();
        case "inv_drop_all": {
            const s = model.inventory.at(c.slot);
            if (s === undefined) return null;
            return p
                .op(246)
                .u16(c.slot)
                .u32(countOf(model, s.id, s.noted))
                .bytes();
        }
        // The equipment tab (:13354-13359, :13390-13399, :13445-13461; the bar's click, :8355-8359).
        case "equipment_remove":
            return p.op(168).u8(c.slot).bytes();
        case "equipment_command": {
            const e = model.equipment.get(c.slot);
            if (e === undefined) return null;
            return p.op(90).u16(0xffff).u32(1).u16(e.id).u8(c.command).bytes();
        }
        case "equipment_drop": {
            const e = model.equipment.get(c.slot);
            if (e === undefined) return null;
            return p.op(246).u16(0xffff).u32(e.amount).u16(e.id).bytes();
        }
        // NPCs and players (:13462-13633).
        case "npc_talk":
            return p.op(153).u16(c.index).bytes();
        case "npc_command1":
            return p.op(202).u16(c.index).bytes();
        case "npc_command2":
            return p.op(203).u16(c.index).bytes();
        case "npc_attack":
            return p.op(190).u16(c.index).bytes();
        case "player_attack":
            return p.op(171).u16(c.index).bytes();
        case "player_follow":
            return p.op(165).u16(c.index).bytes();
        case "player_trade":
            return p.op(142).u16(c.index).bytes();
        case "player_duel":
            return p.op(103).u16(c.index).bytes();
        case "player_party_invite":
            // PLAYER_PARTY_INVITE (:13620-13627): the interface options' party (12), its invite by index (2).
            return p.op(199).u8(12).u8(2).u16(c.index).bytes();
        case "party_create":
            // sendCreateParty (PartyInterface.java:823-832).
            return p.op(199).u8(12).u8(0).str(c.name).str(c.tag).bytes();
        case "party_accept":
            // sendPartyAccept (PartyInterface.java:843-850).
            return p.op(199).u8(12).u8(3).bytes();
        case "party_decline":
            // sendPartyDecline (PartyInterface.java:852-859).
            return p.op(199).u8(12).u8(4).bytes();
        case "party_kick":
            // KICK_PARTY_PLAYER's OK (mudclient.java:6219-6224).
            return p.op(199).u8(12).u8(5).str(c.name).bytes();
        case "party_rank":
            // sendPartyRank (PartyInterface.java:861-868), and PARTY_DELEGATE_LEADERSHIP's OK (mudclient.java:6225-6231).
            return p.op(199).u8(12).u8(6).str(c.name).u8(c.rank).bytes();
        case "party_setting":
            // sendPartySettings (PartyInterface.java:870-877).
            return p.op(199).u8(12).u8(7).u8(c.setting).u8(c.state).bytes();
        case "party_search":
            // sendPartySearch (PartyInterface.java:879-884).
            return p.op(199).u8(12).u8(8).bytes();
        case "party_invite_name":
            // INVITE_PARTY_PLAYER's OK (mudclient.java:6213-6218).
            return p.op(199).u8(12).u8(9).str(c.name).bytes();
        case "ignore_delayed":
            // addDelayedIgnore (mudclient.java:1320-1323).
            return p.op(194).str(c.name).bytes();
        // Ground items, boundaries and scenery (:13181-13322).
        case "ground_take":
            return p.op(247).u16(c.x).u16(c.z).u16(c.id).bytes();
        case "object_command1":
            return p.op(136).u16(c.x).u16(c.z).bytes();
        case "object_command2":
            return p.op(79).u16(c.x).u16(c.z).bytes();
        case "boundary_command1":
            return p.op(14).u16(c.x).u16(c.z).u8(c.dir).bytes();
        case "boundary_command2":
            return p.op(127).u16(c.x).u16(c.z).u8(c.dir).bytes();
        // An item used on something (:13192-13208, :13248-13262, :13297-13306, :13339-13353, :13478-13498, :13573-13593).
        case "use_on_npc":
            return c.slot < 0 ? null : p.op(135).u16(c.index).u16(c.slot).bytes();
        case "use_on_player":
            return c.slot < 0 ? null : p.op(113).u16(c.index).u16(c.slot).bytes();
        case "use_on_item":
            // The item clicked first, then the one in use.
            return c.slot < 0 || c.target < 0 ? null : p.op(91).u16(c.target).u16(c.slot).bytes();
        case "use_on_ground":
            return c.slot < 0 ? null : p.op(53).u16(c.x).u16(c.z).u16(c.slot).u16(c.id).bytes();
        case "use_on_object":
            // A worn item's index past the inventory's is not a command's to name.
            return c.slot < 0 ? null : p.op(115).u16(c.x).u16(c.z).u16(c.slot).bytes();
        case "use_on_boundary":
            p.op(161).u16(c.x).u16(c.z).u8(c.dir);
            if (c.slot >= 0) return p.u16(c.slot).bytes();
            return c.id === undefined ? null : p.u16(0xffff).u16(c.id).bytes();
        // Spells (:13181-13190, :13236-13247, :13286-13296, :13328-13338, :13462-13477, :13557-13572, :13657-13682).
        case "cast_self":
            return p.op(137).u16(c.spell).bytes();
        case "cast_npc":
            return p.op(50).u16(c.spell).u16(c.index).bytes();
        case "cast_player":
            return p.op(229).u16(c.spell).u16(c.index).bytes();
        case "cast_item":
            return p.op(4).u16(c.spell).u16(c.slot).bytes();
        case "cast_ground":
            return p.op(249).u16(c.spell).u16(c.x).u16(c.z).u16(c.id).bytes();
        case "cast_object":
            return p.op(99).u16(c.spell).u16(c.x).u16(c.z).bytes();
        case "cast_land":
            return p.op(158).u16(c.spell).u16(c.x).u16(c.z).bytes();
        case "cast_boundary":
            // The spell last, where the parser reads it first (PayloadCustomParser.java:711-716): the world takes the
            // x for the spell, as from the client.
            return p.op(180).u16(c.x).u16(c.z).u8(c.dir).u16(c.spell).bytes();
        case "prayer":
            // The magic tab's prayers (:9138-9152).
            return p
                .op(c.on ? 60 : 254)
                .u8(c.prayer)
                .bytes();
        // The bank: the custom bank's (CustomBankInterface.java), else the stock one's (BankInterface.java).
        case "bank_withdraw": {
            // sendWithdraw (BankInterface.java:562-583, CustomBankInterface.java:1202-1213).
            const held = model.bank?.items.find((i) => i.id === c.id);
            if (model.bank === null || model.bank.memory || held === undefined || c.amount < 0) return null;
            p.op(22).u16(c.id).u32(Math.min(c.amount, held.amount));
            if (model.flags.bankNotes) p.u8(c.noted ? 1 : 0);
            return p.bytes();
        }
        case "bank_deposit": {
            // sendDeposit (BankInterface.java:540-560, CustomBankInterface.java:1157-1183); the custom bank first
            // sets the cert mode the deposit wants where it differs from the last it sent (packet 199, :1113-1132).
            if (model.bank === null || model.bank.memory || c.amount < 0) return null;
            if (model.flags.customBanks && side.certMode !== c.uncert) {
                p.op(199)
                    .u8(0)
                    .u8(c.uncert ? 1 : 0);
                side.certMode = c.uncert;
            }
            return p
                .op(23)
                .u16(c.id)
                .u32(Math.min(c.amount, countOf(model, c.id, null)))
                .bytes();
        }
        case "bank_deposit_all":
            return p.op(c.from === "inventory" ? 24 : 26).bytes();
        case "bank_wield":
            return p.op(172).u16(c.index).bytes();
        case "bank_unequip":
            return p.op(173).u8(c.slot).bytes();
        case "bank_preset_load":
            return p.op(28).u16(c.preset).bytes();
        case "bank_preset_save":
            return p.op(27).u16(c.preset).bytes();
        case "bank_rearrange":
            // sendItemSwap (CustomBankInterface.java:1144-1155): 2 in Swap mode, 3 in Insert.
            return p
                .op(199)
                .u8(c.insert ? 3 : 2)
                .u32(c.from)
                .u32(c.to)
                .bytes();
        case "bank_inventory_rearrange":
            // sendInventoryOrganize (CustomBankInterface.java:1135-1142): 4 in Swap mode, 5 in Insert.
            return p
                .op(199)
                .u8(c.insert ? 5 : 4)
                .u32(c.from)
                .u32(c.to)
                .bytes();
        case "bank_close":
            // bankClose (BankInterface.java:533-538).
            return p.op(212).bytes();
        // The shop (:3843-3940, :5916-5965).
        case "shop_buy":
        case "shop_sell": {
            const stock = shopStock(model, c.id);
            if (stock === null || c.amount < 0) return null;
            return p
                .op(c.kind === "shop_buy" ? 236 : 221)
                .u16(c.id)
                .u16(stock)
                .u16(c.amount)
                .bytes();
        }
        case "shop_close":
            return p.op(166).bytes();
        // The trade (:4143-4390, :7315-7340, :17829-17968).
        case "trade_offer":
            if (model.trade === null || c.amount < 0) return null;
            return tradeOffer(model, side.trade, c.slot, c.amount) ? offerList(46, side.trade) : null;
        case "trade_remove":
            if (model.trade === null || c.amount < 0) return null;
            return removeFrom(model, side.trade, c.index, c.amount) ? offerList(46, side.trade) : null;
        case "trade_accept":
            return p.op(55).bytes();
        case "trade_confirm":
            return p.op(104).bytes();
        case "trade_decline":
            return p.op(230).bytes();
        // The duel (:3011-3320, :3569-3690, :11343-11518).
        case "duel_offer":
        case "duel_offer_equipment": {
            if (model.duel === null || c.amount < 0) return null;
            const equipment = c.kind === "duel_offer_equipment";
            const index = equipment ? c.index : c.slot;
            return duelStake(model, side.duel, index, c.amount, equipment) ? offerList(33, side.duel) : null;
        }
        case "duel_remove":
            if (model.duel === null || c.amount < 0) return null;
            return removeFrom(model, side.duel, c.index, c.amount) ? offerList(33, side.duel) : null;
        case "duel_rule": {
            // No retreat, no magic, no prayer, no weapons, each as the client holds it, the one clicked turned (:3122-3150).
            if (model.duel === null) return null;
            const rules = [...(model.duel.rules ?? [false, false, false, false])];
            rules[c.rule] = c.on;
            p.op(8);
            for (const r of rules) p.u8(r ? 1 : 0);
            return p.bytes();
        }
        case "duel_accept":
            return p.op(176).bytes();
        case "duel_confirm":
            return p.op(77).bytes();
        case "duel_decline":
            return p.op(197).bytes();
        case "answer":
            // drawDialogOptionsMenu (:3711-3728), and the custom client's keys (:12629-12637).
            return p.op(116).u8(c.option).bytes();
        // Friends and ignores (:1155-1330, :15640-15690), and a private message (putStringPair, :15628-15638).
        case "friend_add_name":
            return p.op(195).str(c.name).bytes();
        case "ignore_add_name":
            return p.op(132).str(c.name).bytes();
        case "friend_remove":
            return p.op(167).nullStr(c.name).bytes();
        case "ignore_remove":
            return p.op(241).nullStr(c.name).bytes();
        case "private_message":
            return p.op(218).str(c.name).raw(encipher(c.text)).bytes();
        // The options panel (handleAuthenticSettingsClicks, :10903-11003).
        case "setting":
            return p.op(111).u8(SETTING_INDEX[c.setting]).u8(c.value).bytes();
        case "option":
            // handleGeneralSettingsClicks (:10167-10486), handleSocialSettingsClicks (:10539-10566) and
            // handleAndroidSettingsClicks (:10644-10733).
            return p.op(111).u8(c.index).u8(c.value).bytes();
        case "skip_tutorial":
        case "exit_black_hole":
            // Sent once the prompt's OK confirms it (drawInputX, :5994-5999).
            if (!c.confirmed) return null;
            return p.op(c.kind === "skip_tutorial" ? 84 : 86).bytes();
        case "privacy": {
            // createPacket64 (:2433-2445): all four, the one clicked changed (:10966-11003).
            const v = model.privacy ?? {chat: 0, private: 0, trade: 0, duel: 0};
            const all = {chat: v.chat, private: v.private, trade: v.trade, duel: v.duel ?? 0, [c.setting]: c.value};
            return p.op(64).u8(all.chat).u8(all.private).u8(all.trade).u8(all.duel).bytes();
        }
        case "combat_style":
            // The combat style menu (:2976-2984).
            return p.op(29).u8(c.style).bytes();
        case "report_abuse":
            // handleReportAbuseClick (:13800-13808).
            return p
                .op(206)
                .str(c.name)
                .u8(c.reason)
                .u8(c.mute ? 1 : 0)
                .bytes();
        case "chat":
            // The chat line (:12251-12293): `::` and a command is packet 38 (sendCommandString, :15950-15958) but
            // `::wiki`, which only opens the wiki; any other line goes enciphered (sendChatMessage, :15939-15948).
            if (c.text.startsWith("::")) {
                return c.text.startsWith("::wiki") ? null : p.op(38).str(c.text.substring(2)).bytes();
            }
            return p.op(216).raw(encipher(c.text)).bytes();
        case "sleep_word":
            // The sleep screen's word (:12491-12503): the byte is sleepWordDelay, set at start (:662) and cleared
            // only by the client's own mouse counters (:12104-12136), which the page has none of.
            return p.op(45).u8(1).nullStr(c.word).bytes();
    }
    // The page's own kinds, which no packet carries.
    return null;
}
