import {test} from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {ClientSide, encodeCommand, heartbeatPacket, logoutPacket} from "./encode.ts";
import {contextOf, type Golden, hex} from "./golden.ts";
import {Bytes} from "../own/bytes.ts";
import {decipher, encipher} from "../own/chat.ts";
import {AUTHENTIC_FLAGS, emptyModel, type Command} from "../stock/model.ts";

const golden = JSON.parse(readFileSync(new URL("commands.golden.json", import.meta.url), "utf8")) as Golden;

void test("each command is the golden bytes, which the server's MapCommandsGoldenTest parses", () => {
    for (const c of golden.cases) {
        assert.equal(hex(encodeCommand(c.command, contextOf(golden, c))), c.hex, c.name);
        assert.equal(c.inbound.length === 0, c.hex === null, `${c.name}: a record for each packet`);
    }
});

void test("the golden cases cover every command kind", () => {
    const kinds = new Set(golden.cases.map((c) => c.command.kind));
    const all: Command["kind"][] = [
        "inv_unequip",
        "inv_equip",
        "inv_command",
        "inv_command_all",
        "inv_use",
        "inv_drop",
        "inv_drop_x",
        "inv_drop_all",
        "inv_examine",
        "cast_spell",
        "prayer",
        "bank_withdraw",
        "bank_deposit",
        "bank_deposit_all",
        "bank_wield",
        "bank_unequip",
        "bank_preset_load",
        "bank_preset_save",
        "bank_rearrange",
        "bank_inventory_rearrange",
        "bank_close",
        "shop_buy",
        "shop_sell",
        "shop_close",
        "trade_offer",
        "trade_remove",
        "trade_accept",
        "trade_confirm",
        "trade_decline",
        "duel_offer",
        "duel_offer_equipment",
        "duel_remove",
        "duel_rule",
        "duel_accept",
        "duel_confirm",
        "duel_decline",
        "answer",
        "box_close",
        "friend_add",
        "friend_remove",
        "message",
        "ignore_add",
        "ignore_remove",
        "setting",
        "privacy",
        "logout",
        "equipment_remove",
        "equipment_command",
        "equipment_use",
        "equipment_drop",
        "walk_minimap",
        "walk",
        "npc_talk",
        "npc_command1",
        "npc_command2",
        "npc_attack",
        "player_attack",
        "player_follow",
        "player_trade",
        "player_duel",
        "player_party_invite",
        "party_create",
        "party_accept",
        "party_decline",
        "party_kick",
        "party_rank",
        "party_setting",
        "party_search",
        "party_invite_name",
        "ignore_delayed",
        "ground_take",
        "object_command1",
        "object_command2",
        "boundary_command1",
        "boundary_command2",
        "use_on_npc",
        "use_on_player",
        "use_on_item",
        "use_on_ground",
        "use_on_object",
        "use_on_boundary",
        "cast_self",
        "cast_npc",
        "cast_player",
        "cast_item",
        "cast_ground",
        "cast_object",
        "cast_land",
        "cast_boundary",
        "chat",
        "private_message",
        "friend_add_name",
        "ignore_add_name",
        "combat_style",
        "report",
        "report_abuse",
        "sleep_word",
        "heartbeat",
    ];
    assert.deepEqual(
        all.filter((k) => !kinds.has(k)),
        [],
    );
});

void test("the heartbeat and the logout are a bare opcode each", () => {
    assert.equal(hex(heartbeatPacket()), "000143");
    assert.equal(hex(logoutPacket()), "000166");
});

void test("a line enciphered reads back as the server deciphers it", () => {
    for (const text of ["", "a", "Hello world", "€5 for a café — ok?", "x".repeat(200), "tab\there"]) {
        assert.equal(decipher(new Bytes(encipher(text))), text, JSON.stringify(text));
    }
    assert.equal(decipher(new Bytes(encipher("a ✓ b"))), "a ? b", "past the client's characters, a question mark");
});

void test("the client's own state carries between a control's commands", () => {
    const items = (id: number) => ({
        name: "",
        stackable: id === 10,
        command: null,
        wearable: false,
        wield: false,
        basePrice: 0,
    });
    const model = emptyModel(items, {...AUTHENTIC_FLAGS, customBanks: true, bankNotes: true});
    model.inventory = [
        {id: 10, amount: 500, noted: false, wielded: false},
        {id: 20, amount: 9, noted: true, wielded: false},
    ];
    model.bank = {items: [], memory: false};
    const ctx = {model, side: new ClientSide()};
    const send = (c: Command) => hex(encodeCommand(c, ctx));
    assert.equal(send({kind: "bank_deposit", id: 20, amount: 1, uncert: true}), "0003c7000100071700140000000" + "1");
    assert.equal(send({kind: "bank_deposit", id: 20, amount: 1, uncert: true}), "000717001400000001", "mode held");
    assert.equal(send({kind: "bank_deposit", id: 10, amount: 1, uncert: false}), "0003c70000000717000a00000001");

    const mine: {id: number; amount: number; noted: boolean}[] = [];
    model.trade = {
        stage: "offer",
        withName: null,
        theirs: [],
        mine,
        rules: null,
        accepted: false,
        otherAccepted: false,
    };
    send({kind: "trade_offer", slot: 0, amount: 100});
    assert.equal(
        send({kind: "trade_offer", slot: 1, amount: 4}),
        "0012" + "2e02" + "000a000000640000" + "0014000000040001",
        "the client's offer before the server sends it back",
    );
    model.trade = {...model.trade, mine: [{id: 20, amount: 2, noted: true}]};
    assert.equal(
        send({kind: "trade_offer", slot: 1, amount: 1}),
        "000a2e010014000000030001",
        "the server's offer replaces the client's",
    );

    model.duel = {
        stage: "offer",
        withName: null,
        theirs: [],
        mine: null,
        rules: null,
        accepted: false,
        otherAccepted: false,
    };
    send({kind: "duel_offer", slot: 0, amount: 5});
    assert.equal(ctx.side.duel.length, 1);
    model.duel = null;
    ctx.side.sync(model);
    assert.deepEqual(ctx.side.duel, [], "a closed duel window clears the stake");
});
