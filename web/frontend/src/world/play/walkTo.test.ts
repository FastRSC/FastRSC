import {test} from "node:test";
import assert from "node:assert/strict";
import {accountOf, closedDoor, legsOf, walkToEntry} from "./walkTo.ts";
import {cheb, key, recording, run, setup, World} from "./walkToWorld.ts";
import type {Command} from "../stock/model.ts";

/** From the floor above Lumbridge castle, down its stairs (a crossing), across three regions to Draynor. */
const recorded = recording("lumbridge-draynor");
/** The step of the plan, after the stairs, that a door is set on: (116, 656) to (116, 655). */
const DOOR_STEP = 7 + 29;

void test("a walk down the stairs and through a closed door across three regions arrives", async () => {
    const {world, plans, walk} = setup(recorded, ["SCRIPTED@1_1"]);
    world.setDoor(DOOR_STEP, true);
    const states = new Set<string>();
    walk.subscribe(() => states.add(walk.status.state));
    const ticks = await run(world, walk, 400);

    assert.equal(walk.status.state, "arrived", walk.status.reason ?? "");
    assert.deepEqual(world.pos, recorded.to);
    assert.ok(ticks < 200, `arrived in ${ticks} ticks`);
    assert.deepEqual([...states].sort(), ["arrived", "crossing", "opening", "planning", "walking"]);
    assert.equal(plans.asked.length, 1, "planned once");
    assert.deepEqual(
        plans.asked[0].policy.costOverrides,
        {"SCRIPTED@1_1": 2147483647},
        "a crossing nav-web does not list, which a script drives, is ruled out",
    );

    const kinds = world.sent.map((c) => c.kind);
    const climb = kinds.indexOf("object_command1");
    assert.ok(climb > 0 && kinds[climb - 1] === "walk", "the stairs' click follows the walk to them");
    assert.deepEqual(world.sent[climb], {kind: "object_command1", x: 139, z: 1592});
    const open = kinds.indexOf("boundary_command1");
    assert.ok(open > climb && kinds[open - 1] === "walk", "the door's click follows the walk to it");
    assert.deepEqual(world.sent[open], {kind: "boundary_command1", x: 116, z: 656, dir: 0});
    assert.equal(kinds.filter((k) => k === "boundary_command1").length, 1);
    assert.ok(kinds.length < 30, `${kinds.length} commands`);
    assert.equal(walk.status.route, null);
});

void test("a door someone else opened is walked through without a click", async () => {
    const {world, walk} = setup(recorded);
    world.setDoor(DOOR_STEP, true);
    await run(world, walk, 400, (t) => {
        if (t === 12) world.setDoor(DOOR_STEP, false);
    });
    assert.equal(walk.status.state, "arrived", walk.status.reason ?? "");
    assert.ok(!world.sent.some((c) => c.kind === "boundary_command1"));
});

void test("a door closed again after it was opened is opened again", async () => {
    const {world, walk} = setup(recorded);
    world.setDoor(DOOR_STEP, true);
    let closedAgain = false;
    await run(world, walk, 400, () => {
        if (!closedAgain && world.door && !world.doorClosed()) {
            world.setDoor(DOOR_STEP, true);
            closedAgain = true;
        }
    });
    assert.ok(closedAgain);
    assert.equal(walk.status.state, "arrived", walk.status.reason ?? "");
    assert.equal(world.sent.filter((c) => c.kind === "boundary_command1").length, 2);
});

void test("cancel stops the walk where it is and sends nothing after", async () => {
    const {world, walk} = setup(recorded);
    await run(world, walk, 40);
    assert.equal(walk.status.state, "walking");
    assert.ok((walk.status.route?.length ?? 0) > 50);
    const before = world.sent.length;
    walk.cancel();
    assert.equal(walk.status.state, "stopped");
    assert.equal(walk.status.reason, "cancelled");
    assert.deepEqual(world.sent.slice(before), [
        {kind: "walk", entity: false, x: world.pos.x, z: world.pos.z, steps: []},
    ]);
    await run(world, walk, 20);
    assert.equal(world.sent.length, before + 1);
});

void test("an answer of the user's while a crossing waits is the crossing's", async () => {
    const {world, walk} = setup(recorded);
    await run(world, walk, 400, () => {
        if (walk.status.state === "crossing") walk.onUserCommand({kind: "answer", option: 0});
    });
    assert.equal(walk.status.state, "arrived");
});

void test("a command of the user's that stops or turns the walk on the server ends it, sending nothing", async () => {
    const stops: Command[] = [
        {kind: "walk", entity: false, x: 1, z: 1, steps: []},
        {kind: "walk_minimap", x: 1, z: 1},
        {kind: "npc_talk", index: 1},
        {kind: "npc_command1", index: 1},
        {kind: "npc_attack", index: 1},
        {kind: "player_attack", index: 1},
        {kind: "player_follow", index: 1},
        {kind: "player_trade", index: 1},
        {kind: "player_duel", index: 1},
        {kind: "ground_take", x: 1, z: 1, id: 10},
        {kind: "object_command1", x: 1, z: 1},
        {kind: "boundary_command2", x: 1, z: 1, dir: 0},
        {kind: "use_on_npc", slot: 0, index: 1},
        {kind: "use_on_object", slot: 0, x: 1, z: 1},
        {kind: "use_on_boundary", slot: 0, x: 1, z: 1, dir: 0},
        {kind: "use_on_ground", slot: 0, x: 1, z: 1, id: 10},
        {kind: "cast_self", spell: 12},
        {kind: "cast_self", spell: 31},
        {kind: "cast_npc", spell: 0, index: 1},
        {kind: "cast_object", spell: 0, x: 1, z: 1},
        {kind: "cast_land", spell: 0, x: 1, z: 1},
        {kind: "inv_drop", slot: 0},
        {kind: "equipment_drop", slot: 0},
    ];
    for (const cmd of stops) {
        const {world, walk} = setup(recorded);
        await run(world, walk, 10);
        const before = world.sent.length;
        walk.onUserCommand(cmd);
        assert.equal(walk.status.reason, "cancelled", cmd.kind);
        assert.equal(world.sent.length, before, `${cmd.kind}: the user's own command moves the character`);
    }
});

void test("a command of the user's the server takes while walking leaves the walk going", async () => {
    const goes: Command[] = [
        {kind: "chat", text: "hi"},
        {kind: "chat", text: "::onlinelist"},
        {kind: "private_message", name: "someone", text: "hi"},
        {kind: "friend_add_name", name: "someone"},
        {kind: "ignore_remove", name: "someone"},
        {kind: "setting", setting: "sound", value: 1},
        {kind: "privacy", setting: "chat", value: 1},
        {kind: "prayer", prayer: 0, on: true},
        {kind: "combat_style", style: 1},
        {kind: "inv_command", slot: 0, command: 0},
        {kind: "inv_equip", slot: 0},
        {kind: "inv_unequip", slot: 0},
        {kind: "equipment_remove", slot: 0},
        {kind: "use_on_item", slot: 0, target: 1},
        {kind: "cast_item", spell: 10, slot: 0},
        {kind: "cast_self", spell: 7},
        {kind: "cast_self", spell: 47},
        {kind: "answer", option: 0},
        {kind: "heartbeat"},
    ];
    const {world, walk} = setup(recorded);
    await run(world, walk, 10);
    for (const cmd of goes) {
        walk.onUserCommand(cmd);
        assert.equal(walk.status.state, "walking", cmd.kind);
    }
    await run(world, walk, 400);
    assert.equal(walk.status.state, "arrived");
});

void test("a blocked step plans again from where the character stands, and goes on once the way clears", async () => {
    const {world, plans, walk} = setup(recorded);
    const s = recorded.response.steps[7 + 50];
    let blockedFor = 0;
    await run(world, walk, 400, () => {
        const near = cheb(world.pos, s) <= 2;
        if (near && blockedFor === 0) world.blocked.add(key(s));
        if (world.blocked.size > 0 && ++blockedFor > 14) world.blocked.clear();
    });
    assert.equal(walk.status.state, "arrived", walk.status.reason ?? "");
    assert.ok(plans.asked.length >= 2, `planned ${plans.asked.length} times`);
    const replan = plans.asked[1];
    assert.ok(cheb(replan.from, s) <= 2, "planned again from beside the block");
});

void test("a way that stays blocked ends the walk", async () => {
    const {world, walk} = setup(recorded);
    const s = recorded.response.steps[7 + 50];
    await run(world, walk, 400, () => {
        if (cheb(world.pos, s) <= 2) world.blocked.add(key(s));
    });
    assert.equal(walk.status.state, "stopped");
    assert.match(walk.status.reason ?? "", /blocked|no route/);
});

void test("a teleport plans again from the tile it landed on", async () => {
    const {world, plans, walk} = setup(recorded);
    const landing = recorded.response.steps[7 + 90];
    await run(world, walk, 400, (t) => {
        if (t === 30) world.teleport(landing);
    });
    assert.equal(walk.status.state, "arrived", walk.status.reason ?? "");
    assert.equal(plans.asked.length, 2);
    assert.deepEqual(plans.asked[1].from, {x: landing.x, z: landing.z});
});

void test("a death ends the walk", async () => {
    const {world, walk} = setup(recorded);
    await run(world, walk, 400, (t) => {
        if (t === 20) world.view.client.deaths++;
    });
    assert.equal(walk.status.reason, "died");
});

void test("the plan's walk is cut into legs at its crossings", () => {
    const legs = legsOf(recorded.response.steps);
    assert.equal(legs.length, 2);
    assert.deepEqual(legs[0].tiles.at(-1), {x: 139, z: 1593});
    assert.deepEqual(legs[0].stop, {kind: "hop", name: "CLIMB@139_1592", landing: {x: 139, z: 649}, wears: []});
    assert.deepEqual(legs[1].tiles[0], {x: 139, z: 649});
    assert.deepEqual(legs[1].tiles.at(-1), recorded.to);
});

void test("a closed door or gate on a step is found as the client holds it", () => {
    const world = new World(recorded);
    const a = {x: 116, z: 656};
    const b = {x: 116, z: 655};
    assert.equal(
        closedDoor(world.view, a, b, () => null),
        null,
    );
    world.view.boundaryAt(116, 656, 2, 0);
    assert.deepEqual(closedDoor(world.view, a, b, () => null)?.open, {
        kind: "boundary_command1",
        x: 116,
        z: 656,
        dir: 0,
    });
    assert.deepEqual(closedDoor(world.view, b, a, () => null)?.open, {
        kind: "boundary_command1",
        x: 116,
        z: 656,
        dir: 0,
    });
    world.view.boundaryAt(116, 656, 1, 0);
    assert.equal(
        closedDoor(world.view, a, b, () => null),
        null,
    );
    // A gate two tiles wide, turned by its direction to run along z, south of the step's edge.
    world.view.sceneryAt(116, 654, 60, 2);
    const gate = closedDoor(world.view, a, b, () => ({w: 2, h: 1}));
    assert.deepEqual(gate?.open, {kind: "object_command1", x: 116, z: 654});
});

void test("the account is the client's levels, quests, pack and bank", () => {
    const world = new World(recorded);
    const c = world.view.client;
    c.stats = {current: [5, 6, 7, 10], base: [5, 6, 7, 10], xp: null};
    c.quests = [
        {id: 3, stage: null, name: null, complete: true},
        {id: 4, stage: 2, name: null, complete: false},
    ];
    c.inventory = [
        {id: 10, amount: 50, wielded: false, noted: false},
        {id: 11, amount: 1, wielded: true, noted: false},
        {id: 11, amount: 1, wielded: false, noted: false},
        {id: 12, amount: 3, wielded: false, noted: true},
    ];
    c.bank = {open: false, max: null, items: [{id: 20, amount: 7}]};
    assert.deepEqual(accountOf(c), {
        skills: {attack: 5, defense: 6, strength: 7, hits: 10},
        quests: {3: -1, 4: 2},
        inventory: {10: 50, 11: 2},
        bank: {20: 7},
    });
});

void test("Walk to is offered out of the character's sight or on another floor", () => {
    const world = new World(recorded, {x: 120, z: 650});
    assert.equal(walkToEntry(world.view, {x: 125, z: 655}), null);
    assert.deepEqual(walkToEntry(world.view, {x: 200, z: 650})?.label, "Walk to");
    assert.deepEqual(walkToEntry(world.view, {x: 120, z: 650 + 944})?.label, "Walk to");
});
