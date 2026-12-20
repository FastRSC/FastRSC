import {test} from "node:test";
import assert from "node:assert/strict";
import type {ServerTransport} from "@rsc-map-renderer/world3d/sim/demoServer.ts";
import type {Command} from "../stock/model.ts";
import {bankMoves, crossingCommands, type CrossingsFile, optionFor, unwearFor} from "./crossings.ts";
import {CROSSINGS, type Recorded, recording, run, setup, World} from "./walkToWorld.ts";

const COINS = 10;
const TOLL_MENU = ["No thank you", "Who does my money go to?", "Yes ok"];

/** A border guard by the toll gate who lets the character through for 10 coins once it says yes. */
function tollGuard(world: World, id: number, at: {x: number; z: number}, landing: {x: number; z: number}) {
    const talks: {x: number; z: number}[] = [];
    world.npc(40, id, at);
    const react = world.react;
    world.react = (cmd: Command) => {
        if (cmd.kind === "npc_talk" && cmd.index === 40) {
            talks.push(world.pos);
            world.says(40, "You must pay a toll of 10 gold coins to pass");
            world.view.client.menu = [...TOLL_MENU];
            return true;
        }
        if (cmd.kind === "answer" && world.view.client.menu === null) return react(cmd);
        if (cmd.kind === "answer") {
            world.view.client.menu = null;
            const coins = world.view.client.inventory.find((h) => h.id === COINS);
            if (TOLL_MENU[cmd.option] === "Yes ok" && coins && coins.amount >= 10) {
                coins.amount -= 10;
                world.teleport(landing);
            }
            return true;
        }
        return react(cmd);
    };
    return talks;
}

function carrying(world: World, items: {id: number; amount: number}[]) {
    world.view.client.inventory = items.map((i) => ({...i, wielded: false, noted: false}));
}

void test("a toll gate's guard is talked to from its entry, and its menu answered from the crossing's keywords", async () => {
    const rec = recording("lumbridge-alkharid-toll");
    const {world, walk} = setup(rec);
    carrying(world, [{id: COINS, amount: 30}]);
    const talks = tollGuard(
        world,
        CROSSINGS.crossings["AL_KHARID_BORDER#tollWest"].npcIds[0],
        {x: 92, z: 651},
        {x: 91, z: 649},
    );
    await run(world, walk, 300);

    assert.equal(walk.status.state, "arrived", walk.status.reason ?? "");
    assert.deepEqual(world.pos, rec.to);
    assert.deepEqual(talks, [{x: 92, z: 649}], "talked to once, from the crossing's entry");
    const answers = world.sent.filter((c) => c.kind === "answer");
    assert.deepEqual(answers, [{kind: "answer", option: 2}]);
    assert.equal(world.view.client.inventory[0].amount, 20);
});

void test("a menu the crossing names no option of ends the walk", async () => {
    const rec = recording("lumbridge-alkharid-toll");
    const {world, walk} = setup(rec);
    carrying(world, [{id: COINS, amount: 30}]);
    world.npc(40, CROSSINGS.crossings["AL_KHARID_BORDER#tollWest"].npcIds[0], {x: 92, z: 651});
    world.react = (cmd) => {
        if (cmd.kind === "npc_talk") world.view.client.menu = ["Hello", "Goodbye"];
        return true;
    };
    await run(world, walk, 300);
    assert.equal(walk.status.state, "stopped");
    assert.match(walk.status.reason ?? "", /names none of them/);
});

void test("a crossing whose NPCs are out of view waits for one, then gives up", async () => {
    const rec = recording("lumbridge-alkharid-toll");
    const {world, walk} = setup(rec);
    carrying(world, [{id: COINS, amount: 30}]);
    await run(world, walk, 300);
    assert.equal(walk.status.state, "stopped");
    assert.match(walk.status.reason ?? "", /nothing to click/);
    assert.deepEqual(world.pos, {x: 92, z: 649}, "on the crossing's entry");
    assert.ok(!world.sent.some((c) => c.kind === "npc_talk"));
});

void test("a bank stop talks to a banker, takes the bank option, withdraws the toll and plans on", async () => {
    const rec = recording("alkharid-bank-toll");
    const {world, plans, walk} = setup(rec);
    const bank = CROSSINGS.banks.find((b) => b.x === 89 && b.z === 695);
    assert.ok(bank);
    const banker = bank.staff[0];
    world.npc(banker.index, banker.id, {x: 88, z: 694});
    world.view.client.bank.items = [{id: COINS, amount: 500}];
    tollGuard(world, CROSSINGS.crossings["AL_KHARID_BORDER#tollEast"].npcIds[0], {x: 91, z: 651}, {x: 92, z: 649});
    const guard = world.react;
    world.react = (cmd) => {
        const c = world.view.client;
        if (cmd.kind === "npc_talk" && cmd.index === banker.index) {
            world.says(banker.index, "Good day, how may I help you?");
            c.menu = ["I'd like to access my bank account please", "What is this place?"];
            return true;
        }
        if (cmd.kind === "answer" && c.menu?.[0].startsWith("I'd like")) {
            c.menu = null;
            if (cmd.option === 0) c.bank = {...c.bank, open: true};
            return true;
        }
        if (cmd.kind === "bank_withdraw") {
            c.bank.items = c.bank.items.map((b) => (b.id === cmd.id ? {...b, amount: b.amount - cmd.amount} : b));
            c.inventory = [...c.inventory, {id: cmd.id, amount: cmd.amount, wielded: false, noted: false}];
            return true;
        }
        if (cmd.kind === "bank_close") {
            c.bank = {...c.bank, open: false};
            return true;
        }
        return guard(cmd);
    };
    const states = new Set<string>();
    walk.subscribe(() => states.add(walk.status.state));
    await run(world, walk, 300);

    assert.equal(walk.status.state, "arrived", walk.status.reason ?? "");
    assert.ok(states.has("banking"));
    const stop = world.sent.slice(0, world.sent.findIndex((c) => c.kind === "bank_close") + 1);
    assert.deepEqual(stop, [
        {kind: "npc_talk", index: banker.index},
        {kind: "answer", option: 0},
        {kind: "bank_withdraw", id: COINS, amount: 10, noted: false},
        {kind: "bank_close"},
    ]);
    assert.equal(plans.asked.length, 2, "planned on from the bank with what the pack holds");
    assert.equal(plans.asked[1].account.inventory[COINS], 10);
    assert.deepEqual(plans.asked[1].account.bank, {[COINS]: 490});
});

void test("an amulet's rub answers its menu with the crossing's destination", async () => {
    const rec = recording("amulet-edgeville");
    const {world, walk} = setup(rec);
    carrying(world, [
        {id: COINS, amount: 5},
        {id: 597, amount: 1},
    ]);
    world.react = (cmd) => {
        const c = world.view.client;
        if (cmd.kind === "inv_command" && c.inventory[cmd.slot].id === 597) {
            c.menu = ["Edgeville", "Karamja", "Draynor village", "Al Kharid", "Nowhere"];
        } else if (cmd.kind === "answer") {
            if (c.menu?.[cmd.option] === "Edgeville") world.teleport({x: 226, z: 447});
            c.menu = null;
        }
        return true;
    };
    await run(world, walk, 60);
    assert.equal(walk.status.state, "arrived", walk.status.reason ?? "");
    assert.deepEqual(world.sent, [
        {kind: "inv_command", slot: 1, command: 0},
        {kind: "answer", option: 0},
    ]);
});

void test("a teleport spell is cast on the character, and the walk goes on from where it lands", async () => {
    const rec = recording("varrock-teleport");
    const {world, walk} = setup(rec);
    world.react = (cmd) => {
        if (cmd.kind === "cast_self" && cmd.spell === 12) world.teleport({x: 120, z: 504});
        return true;
    };
    await run(world, walk, 60);
    assert.equal(walk.status.state, "arrived", walk.status.reason ?? "");
    assert.deepEqual(world.sent, [{kind: "cast_self", spell: 12}]);
});

void test("what a crossing checks is worn is put on before its click", async () => {
    const base = recording("lumbridge-draynor");
    const rec: Recorded = {
        ...base,
        response: {
            ...base.response,
            steps: base.response.steps.map((s) => (s.type === "hop" ? {...s, wears: [1006]} : s)),
        },
    };
    const {world, walk} = setup(rec);
    carrying(world, [{id: 1006, amount: 1}]);
    world.react = (cmd) => {
        if (cmd.kind === "inv_equip") world.view.client.inventory[cmd.slot].wielded = true;
        return true;
    };
    await run(world, walk, 400);
    assert.equal(walk.status.state, "arrived", walk.status.reason ?? "");
    const kinds = world.sent.map((c) => c.kind);
    const equip = kinds.indexOf("inv_equip");
    assert.ok(equip >= 0 && equip < kinds.indexOf("object_command1"), kinds.join(" "));
    assert.equal(kinds.filter((k) => k === "inv_equip").length, 1);
});

void test("a web is cut with a knife carried, else the first melee weapon", () => {
    const web: ServerTransport = {id: "WEB@227_107", k: "wall", x: 227, z: 107, dir: 0, act: "use", item: -1};
    const spec = {awaits: false, dialog: [], sequenced: false, npcIds: [], cutter: true, refusesNotes: []};
    const world = new World(recording("lumbridge-draynor"), {x: 227, z: 106});
    world.walkable.add("227,106");
    world.walkable.add("227,107");
    const sword = CROSSINGS.meleeWeapons[0];
    const cut = () => {
        const cmds = crossingCommands(
            web,
            spec,
            CROSSINGS,
            world.view,
            {x: 227, z: 106},
            {
                walk: world.walk,
                objectSize: () => ({w: 1, h: 1}),
            },
        );
        return Array.isArray(cmds) ? cmds.at(-1) : cmds;
    };
    carrying(world, [
        {id: COINS, amount: 1},
        {id: sword, amount: 1},
        {id: CROSSINGS.knife, amount: 1},
    ]);
    assert.deepEqual(cut(), {kind: "use_on_boundary", slot: 2, x: 227, z: 107, dir: 0});
    carrying(world, [
        {id: COINS, amount: 1},
        {id: sword, amount: 1},
    ]);
    assert.deepEqual(cut(), {kind: "use_on_boundary", slot: 1, x: 227, z: 107, dir: 0});
    carrying(world, [{id: COINS, amount: 1}]);
    const none = cut();
    assert.ok(typeof none === "string", "no cutter carried gives a reason");
    assert.match(none, /nothing carried/);
});

const NO_SPEC = {awaits: false, dialog: [], sequenced: false, npcIds: [], cutter: false, refusesNotes: []};
const SWORD = 70;
/** The reason a step gives, empty for a command or none. */
const reason = (r: Command | string | null): string => (typeof r === "string" ? r : "");

void test("a worn cutter is used on a web by its id, as the client sends it", () => {
    const web: ServerTransport = {id: "WEB@227_107", k: "wall", x: 227, z: 107, dir: 0, act: "use", item: -1};
    const world = new World(recording("lumbridge-draynor"), {x: 227, z: 106});
    world.walkable.add("227,106");
    world.walkable.add("227,107");
    carrying(world, [{id: COINS, amount: 1}]);
    world.view.client.equipment.set(4, {id: SWORD, amount: 1});
    const spec = {...NO_SPEC, cutter: true};
    const deps = {walk: world.walk, objectSize: () => ({w: 1, h: 1})};
    const cmds = crossingCommands(web, spec, CROSSINGS, world.view, {x: 227, z: 106}, deps);
    assert.ok(Array.isArray(cmds));
    assert.deepEqual(cmds.at(-1), {kind: "use_on_boundary", slot: -1, x: 227, z: 107, dir: 0, id: SWORD});
    assert.equal(unwearFor(web, spec, CROSSINGS, world.view, []), null, "nothing taken off for a boundary");
});

void test("an item a crossing names is used on its NPC, taken off first where it is worn", () => {
    const ferry: ServerTransport = {id: "SHOWN", k: "npc", npcs: [40], act: "use", item: SWORD};
    const world = new World(recording("lumbridge-draynor"));
    world.npc(40, 99, world.pos);
    const c = world.view.client;
    const deps = {walk: world.walk, objectSize: () => ({w: 1, h: 1})};
    carrying(world, [
        {id: COINS, amount: 1},
        {id: SWORD, amount: 1},
    ]);
    assert.equal(unwearFor(ferry, NO_SPEC, CROSSINGS, world.view, []), null);
    assert.deepEqual(crossingCommands(ferry, NO_SPEC, CROSSINGS, world.view, world.pos, deps), [
        {kind: "use_on_npc", slot: 1, index: 40},
    ]);

    carrying(world, [{id: COINS, amount: 1}]);
    c.equipment.set(4, {id: SWORD, amount: 1});
    assert.deepEqual(unwearFor(ferry, NO_SPEC, CROSSINGS, world.view, []), {kind: "equipment_remove", slot: 4});
    assert.match(reason(unwearFor(ferry, NO_SPEC, CROSSINGS, world.view, [SWORD])), /wants worn/);
    carrying(
        world,
        Array.from({length: 30}, () => ({id: COINS + 1, amount: 1})),
    );
    assert.match(reason(unwearFor(ferry, NO_SPEC, CROSSINGS, world.view, [])), /no room/);
});

void test("an item worn for a scenery crossing's use is taken off, then used from the pack", async () => {
    const base = recording("lumbridge-draynor");
    const rec: Recorded = {
        ...base,
        transports: base.transports.map((t) => ({...t, act: "use" as const, item: SWORD})),
    };
    const {world, walk} = setup(rec);
    carrying(world, [{id: COINS, amount: 1}]);
    const c = world.view.client;
    c.equipment.set(4, {id: SWORD, amount: 1});
    world.react = (cmd) => {
        if (cmd.kind === "equipment_remove") {
            const worn = c.equipment.get(cmd.slot);
            c.equipment.delete(cmd.slot);
            if (worn) c.inventory = [...c.inventory, {...worn, wielded: false, noted: false}];
        }
        return true;
    };
    await run(world, walk, 400);
    assert.equal(walk.status.state, "arrived", walk.status.reason ?? "");
    const kinds = world.sent.map((s) => s.kind);
    assert.ok(kinds.indexOf("equipment_remove") < kinds.indexOf("use_on_object"), kinds.join(" "));
    assert.deepEqual(
        world.sent.find((s) => s.kind === "use_on_object"),
        {
            kind: "use_on_object",
            slot: 1,
            x: 139,
            z: 1592,
        },
    );
    assert.equal(kinds.filter((k) => k === "equipment_remove").length, 1);
});

/** The bake's file, with the toll refusing a sword's notes as Entrana's monk refuses them. */
const REFUSING: CrossingsFile = {
    ...CROSSINGS,
    crossings: Object.fromEntries(
        Object.entries(CROSSINGS.crossings).map(([name, spec]) => [
            name,
            name.startsWith("AL_KHARID_BORDER") ? {...spec, refusesNotes: ["NOT_CARRYING_COMBAT_GEAR"]} : spec,
        ]),
    ),
    noteBans: {NOT_CARRYING_COMBAT_GEAR: [SWORD]},
};

void test("a bank stop before a crossing that refuses notes banks the pack's notes of what it refuses", async () => {
    const rec = recording("alkharid-bank-toll");
    const {world, walk} = setup(rec, [], REFUSING);
    const bank = CROSSINGS.banks.find((b) => b.x === 89 && b.z === 695);
    assert.ok(bank);
    const banker = bank.staff[0];
    world.npc(banker.index, banker.id, {x: 88, z: 694});
    const c = world.view.client;
    c.inventory = [{id: SWORD, amount: 3, wielded: false, noted: true}];
    c.bank.items = [{id: COINS, amount: 500}];
    tollGuard(world, CROSSINGS.crossings["AL_KHARID_BORDER#tollEast"].npcIds[0], {x: 91, z: 651}, {x: 92, z: 649});
    const guard = world.react;
    world.react = (cmd) => {
        if (cmd.kind === "npc_talk" && cmd.index === banker.index) {
            c.menu = ["I'd like to access my bank account please", "What is this place?"];
            return true;
        }
        if (cmd.kind === "answer" && c.menu?.[0].startsWith("I'd like")) {
            c.menu = null;
            c.bank = {...c.bank, open: true};
            return true;
        }
        if (cmd.kind === "bank_deposit") {
            c.inventory = c.inventory.filter((h) => h.id !== cmd.id);
            return true;
        }
        if (cmd.kind === "bank_withdraw") {
            c.inventory = [...c.inventory, {id: cmd.id, amount: cmd.amount, wielded: false, noted: cmd.noted}];
            return true;
        }
        if (cmd.kind === "bank_close") {
            c.bank = {...c.bank, open: false};
            return true;
        }
        return guard(cmd);
    };
    await run(world, walk, 300);
    assert.equal(walk.status.state, "arrived", walk.status.reason ?? "");
    const moves = world.sent.filter((s) => s.kind === "bank_deposit" || s.kind === "bank_withdraw");
    assert.deepEqual(moves, [
        {kind: "bank_deposit", id: SWORD, amount: 3, uncert: false},
        {kind: "bank_withdraw", id: COINS, amount: 10, noted: false},
    ]);
});

void test("a crossing that refuses the pack's notes with no bank stop before it is planned again with them shown", async () => {
    const rec = recording("lumbridge-alkharid-toll");
    const {world, plans, walk} = setup(rec, [], REFUSING);
    carrying(world, [{id: COINS, amount: 30}]);
    world.view.client.inventory.push({id: SWORD, amount: 2, wielded: false, noted: true});
    await run(world, walk, 20);
    assert.equal(plans.asked.length, 2);
    assert.equal(plans.asked[0].account.inventory[SWORD], undefined, "the planner is told only the pack's items");
    assert.equal(plans.asked[1].account.inventory[SWORD], 1, "the notes shown as one of the item");
    assert.equal(walk.status.state, "stopped");
    assert.match(walk.status.reason ?? "", /refuses the notes of item 70/);
});

void test("a menu's option is the first a keyword names: equal, then starting with it, then holding it", () => {
    assert.equal(optionFor(["Yes please", "Yes", "No"], [["yes"]]), 1);
    assert.equal(optionFor(["Okay yes", "Yes please"], [["yes"]]), 1);
    assert.equal(optionFor(["Okay yes", "No"], [["yes"]]), 0);
    assert.equal(optionFor(["Go to Karamja", "Go to Edgeville"], [["edgeville"], ["karamja"]]), 1);
    assert.equal(optionFor(["No"], [["yes"]]), -1);
});

void test("a bank stop deposits the excess, the notes behind it put back, and withdraws what is short", () => {
    const world = new World(recording("lumbridge-draynor"));
    const c = world.view.client;
    c.inventory = [
        {id: 20, amount: 1, wielded: false, noted: false},
        {id: 20, amount: 1, wielded: false, noted: false},
        {id: 20, amount: 5, wielded: false, noted: true},
        {id: 20, amount: 1, wielded: false, noted: false},
        {id: COINS, amount: 3, wielded: false, noted: false},
    ];
    c.bank.items = [{id: COINS, amount: 4}];
    assert.deepEqual(bankMoves(world.view, {[COINS]: 10}, {20: 1}), [
        {kind: "bank_deposit", id: 20, amount: 7, uncert: false},
        {kind: "bank_withdraw", id: 20, amount: 5, noted: true},
        {kind: "bank_withdraw", id: COINS, amount: 4, noted: false},
    ]);
});

void test("a bank stop lowers and raises an item's notes, the unnoted slots behind them put back", () => {
    const world = new World(recording("lumbridge-draynor"));
    const c = world.view.client;
    c.inventory = [
        {id: 20, amount: 4, wielded: false, noted: true},
        {id: 20, amount: 1, wielded: false, noted: false},
        {id: 30, amount: 1, wielded: false, noted: true},
    ];
    c.bank.items = [{id: 30, amount: 9}];
    assert.deepEqual(bankMoves(world.view, {}, {}, {20: 1, 30: 5}), [
        {kind: "bank_deposit", id: 20, amount: 4, uncert: false},
        {kind: "bank_withdraw", id: 20, amount: 1, noted: false},
        {kind: "bank_withdraw", id: 30, amount: 4, noted: true},
    ]);
});
