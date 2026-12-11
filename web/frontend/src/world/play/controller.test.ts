// The play controller against what Client_Base's handleMenuItemClicked (orsc/mudclient.java:13165-13700) and its magic
// tab's spell click (:9069-9101) do.
import assert from "node:assert/strict";
import {test} from "node:test";
import {INVENTORY_TAB, MAGIC_TAB} from "../stock/gui.ts";
import {type Command, emptyModel, type GuiModel, type ItemInfo} from "../stock/model.ts";
import {PlayController, type PlayDeps, type PlayView} from "./controller.ts";
import type {WalkTarget} from "./types.ts";

const ITEMS: Record<number, ItemInfo> = {
    20: {name: "Bones", stackable: false, command: "Bury", wearable: false, wield: false, basePrice: 1},
    33: {name: "Air-Rune", stackable: true, command: null, wearable: false, wield: false, basePrice: 4},
    35: {name: "Mind-Rune", stackable: true, command: null, wearable: false, wield: false, basePrice: 3},
    101: {name: "Staff of air", stackable: false, command: null, wearable: true, wield: true, basePrice: 1500},
};

const SPELLS = [
    {name: "Wind strike", level: 1, type: 2, runes: [[33, 1] as const, [35, 1] as const]},
    {name: "Confuse", level: 3, type: 2, runes: [[32, 3] as const]},
    {name: "Fire strike", level: 5, type: 2, runes: [[31, 3] as const]},
    // Spell 3 is on the inventory list (inventorySpellList, :231).
    {name: "Enchant lvl-1 amulet", level: 7, type: 3, runes: [[32, 1] as const]},
];

const VIEW: PlayView = {
    self: {x: 120, z: 650},
    holds: (npc, i) => (npc ? i === 7 : i === 42),
    sceneryAt: (x, z) => (x === 130 && z === 640 ? {id: 1, dir: 2} : null),
    boundaryAt: () => ({id: 2}),
};

interface Rig {
    c: PlayController;
    sent: Command[];
    walks: WalkTarget[];
    messages: string[];
    model: GuiModel;
    granted: {on: boolean};
}

function rig(over: Partial<GuiModel> = {}, path = true): Rig {
    const sent: Command[] = [];
    const walks: WalkTarget[] = [];
    const messages: string[] = [];
    const granted = {on: true};
    const model: GuiModel = {
        ...emptyModel((id) => ITEMS[id] ?? null),
        inventory: [
            {id: 20, amount: 1, noted: false, wielded: false},
            {id: 33, amount: 10, noted: false, wielded: false},
            {id: 35, amount: 10, noted: false, wielded: false},
        ],
        stats: {current: [1, 1, 1, 10, 1, 1, 1], base: [1, 1, 1, 10, 1, 1, 1], xp: []},
        ...over,
    };
    const deps: PlayDeps = {
        granted: () => granted.on,
        send: (c) => sent.push(c),
        walk: (t) => {
            walks.push(t);
            const at = t.kind === "mob" ? {x: 0, z: 0} : t;
            return path ? {kind: "walk", entity: t.kind !== "tile", x: at.x, z: at.z, steps: []} : null;
        },
        minimapWalk: (x, z) => ({kind: "walk", entity: false, x, z, steps: []}),
        view: () => VIEW,
        model: () => model,
        defs: {
            spell: (id) => SPELLS[id] ?? null,
            objectSize: () => ({w: 2, h: 1}),
            npcDescription: (id) => (id === 11 ? "One of Runescape's citizens" : ""),
            objectDescription: () => "A pointy tree",
            doorDescription: () => "The door is shut",
            itemDescription: (id) => `item ${id}`,
            itemName: (id) => (id in ITEMS ? ITEMS[id].name : ""),
        },
        message: (text) => messages.push(text),
        changed: () => undefined,
    };
    return {c: new PlayController(deps), sent, walks, messages, model, granted};
}

void test("nothing is sent, and nothing chosen, without a granted control", () => {
    const r = rig();
    r.granted.on = false;
    assert.equal(r.c.command({kind: "npc_talk", index: 7}), undefined);
    r.c.command({kind: "inv_use", slot: 0});
    r.c.command({kind: "logout"});
    assert.deepEqual(r.sent, []);
    assert.equal(r.c.targeting, null);
});

void test("Talk-to: the walk to the NPC, then the action, and the red cross", () => {
    const r = rig();
    assert.deepEqual(r.c.command({kind: "npc_talk", index: 7}), {cross: "red"});
    assert.deepEqual(r.walks, [{kind: "mob", npc: true, index: 7}]);
    assert.deepEqual(
        r.sent.map((c) => c.kind),
        ["walk", "npc_talk"],
    );
});

void test("a spell on the land: the entity's walk to the tile, then the cast", () => {
    const r = rig();
    r.c.command({kind: "cast_land", spell: 50, x: 123, z: 652});
    assert.deepEqual(r.walks, [{kind: "tile", x: 123, z: 652, entity: true}]);
    assert.deepEqual(
        r.sent.map((c) => c.kind),
        ["walk", "cast_land"],
    );
});

void test("an NPC the view no longer holds: nothing (getServerNPC null, :13500-13503)", () => {
    const r = rig();
    r.c.command({kind: "npc_attack", index: 99});
    assert.deepEqual(r.sent, []);
});

void test("no path: the action alone, and no cross", () => {
    const r = rig({}, false);
    assert.equal(r.c.command({kind: "object_command1", x: 130, z: 640}), undefined);
    assert.deepEqual(r.walks, [{kind: "object", x: 130, z: 640, w: 2, h: 1, dir: 2, id: 1}]);
    assert.deepEqual(r.sent, [{kind: "object_command1", x: 130, z: 640}]);
});

void test("Walk here: the walk alone, yellow", () => {
    const r = rig();
    assert.deepEqual(r.c.command({kind: "walk_here", x: 121, z: 650}), {cross: "yellow"});
    assert.deepEqual(r.sent, [{kind: "walk", entity: false, x: 121, z: 650, steps: []}]);
});

void test("trade, duel and follow go without a walk", () => {
    const r = rig();
    r.c.command({kind: "player_trade", index: 42});
    r.c.command({kind: "player_follow", index: 42});
    assert.deepEqual(r.walks, []);
    assert.equal(r.sent.length, 2);
});

void test("Use: the item chosen and the panel closed; its use on an NPC walks, sends and lets it go", () => {
    const r = rig();
    assert.deepEqual(r.c.command({kind: "inv_use", slot: 0}), {tab: 0});
    assert.deepEqual(r.c.targeting, {kind: "item", index: 0, id: 20, name: "Bones"});
    r.c.command({kind: "use_on_npc", slot: 0, index: 7});
    assert.deepEqual(
        r.sent.map((c) => c.kind),
        ["walk", "use_on_npc"],
    );
    assert.equal(r.c.targeting, null);
});

void test("Cancel lets the choice go and sends nothing", () => {
    const r = rig();
    r.c.command({kind: "inv_use", slot: 0});
    r.c.command({kind: "cancel_target"});
    assert.equal(r.c.targeting, null);
    assert.deepEqual(r.sent, []);
});

void test("a worn item on a world with the equipment tab: the client's refusal, the choice kept", () => {
    const r = rig({
        flags: {...emptyModel(() => null).flags, equipmentTab: true},
        equipment: new Map([[4, {id: 101, amount: 1}]]),
    });
    assert.deepEqual(r.c.command({kind: "equipment_use", slot: 4}), {tab: 0});
    assert.deepEqual(r.c.targeting, {kind: "item", index: 34, id: 101, name: "Staff of air"});
    r.c.command({kind: "use_on_npc", slot: 34, index: 7});
    assert.deepEqual(r.messages, ["Please unequip your item and try again."]);
    assert.deepEqual(r.sent, []);
    assert.notEqual(r.c.targeting, null);
});

void test("a spell: the level, then the runes, checked as the client does", () => {
    const r = rig();
    r.c.command({kind: "cast_spell", spell: 1});
    assert.deepEqual(r.messages, ["Your magic ability is not high enough for this spell"]);
    r.model.stats = {current: [1, 1, 1, 10, 1, 1, 5], base: [], xp: []};
    r.c.command({kind: "cast_spell", spell: 1});
    assert.equal(r.messages[1], "You don't have all the reagents you need for this spell");
    assert.equal(r.c.targeting, null);
    assert.equal(r.c.command({kind: "cast_spell", spell: 0}), undefined);
    assert.deepEqual(r.c.targeting, {kind: "spell", spell: 0, name: "Wind strike", type: 2});
    r.c.command({kind: "cast_npc", spell: 0, index: 7});
    assert.deepEqual(
        r.sent.map((c) => c.kind),
        ["walk", "cast_npc"],
    );
    assert.equal(r.c.targeting, null);
});

void test("a staff of air wielded stands for air runes", () => {
    const r = rig({
        inventory: [
            {id: 101, amount: 1, noted: false, wielded: true},
            {id: 35, amount: 1, noted: false, wielded: false},
        ],
    });
    r.c.command({kind: "cast_spell", spell: 0});
    assert.equal(r.c.targeting?.kind, "spell");
});

void test("an inventory spell opens the inventory; its cast on an item goes back to the magic tab", () => {
    const r = rig({
        stats: {current: [1, 1, 1, 10, 1, 1, 10], base: [], xp: []},
        inventory: [{id: 32, amount: 5, noted: false, wielded: false}],
    });
    assert.deepEqual(r.c.command({kind: "cast_spell", spell: 3}), {tab: INVENTORY_TAB});
    assert.deepEqual(r.c.command({kind: "cast_item", spell: 3, slot: 0}), {tab: MAGIC_TAB});
    assert.equal(r.c.targeting, null);
});

void test("Examine is answered from the definitions, in the chat box, nothing sent", () => {
    const r = rig();
    r.c.command({kind: "examine", of: "npc", id: 11});
    r.c.command({kind: "examine", of: "object", id: 1});
    assert.deepEqual(r.messages, ["One of Runescape's citizens", "A pointy tree"]);
    assert.deepEqual(r.sent, []);
});

void test("Drop: sent, the panel closed", () => {
    const r = rig();
    assert.deepEqual(r.c.command({kind: "inv_drop", slot: 0}), {tab: 0});
    assert.deepEqual(r.sent, [{kind: "inv_drop", slot: 0}]);
});

void test("a driver hears each command of the player's that sends, before it goes; not the local ones", () => {
    const r = rig();
    const heard: string[] = [];
    const send = r.c.drive((c) => heard.push(c.kind));
    const leg: Command = {kind: "walk", entity: false, x: 140, z: 650, steps: []};
    assert.equal(send(leg), true);
    r.c.command({kind: "examine", of: "npc", id: 11});
    r.c.command({kind: "heartbeat"});
    assert.deepEqual(heard, []);
    r.c.command({kind: "npc_talk", index: 7});
    // The walk to the NPC, then its talk.
    assert.deepEqual(heard, ["walk", "npc_talk"]);
    assert.deepEqual(
        r.sent.map((c) => c.kind),
        ["walk", "heartbeat", "walk", "npc_talk"],
    );
    r.c.stopDriver();
    assert.equal(send(leg), false);
});

void test("a new driver replaces the last; none sends without the control", () => {
    const r = rig();
    r.c.drive(() => undefined);
    const second = r.c.drive(() => undefined);
    r.granted.on = false;
    assert.equal(second({kind: "logout"}), false);
    assert.deepEqual(r.sent, []);
});

void test("the rest goes straight to the control", () => {
    const r = rig();
    r.c.command({kind: "logout"});
    r.c.command({kind: "bank_close"});
    assert.deepEqual(r.sent, [{kind: "logout"}, {kind: "bank_close"}]);
});
