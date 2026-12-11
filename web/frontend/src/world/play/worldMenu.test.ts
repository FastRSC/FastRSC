// The world menu against cases derived by hand from Client_Base orsc/mudclient.java at 273e630b6 (drawUiTab0,
// :7749-8130; addPlayerToMenu, :1371-1510; createTopMouseMenu, :2509-2650) and orsc/util/ArrayUtil.java:63-97.
import assert from "node:assert/strict";
import {test} from "node:test";
import type {Command, Targeting} from "../stock/model.ts";
import type {Under} from "./types.ts";
import {
    type MenuDefs,
    type MenuNpc,
    type MenuPlayer,
    type MenuScene,
    type NpcDef,
    PRIORITY,
    type SceneryDef,
    sortMenu,
    wildernessDepth,
    worldMenu,
} from "./worldMenu.ts";

const MAN: NpcDef = {
    name: "Man",
    description: "One of Runescape's citizens",
    command1: "Pickpocket",
    command2: null,
    attackable: true,
    attack: 4,
    strength: 3,
    defense: 3,
    hits: 7,
};
const BANKER: NpcDef = {
    name: "Banker",
    description: "He can look after my money",
    command1: "Bank",
    command2: "Collect",
    attackable: false,
    attack: 0,
    strength: 0,
    defense: 0,
    hits: 0,
};
const TREE: SceneryDef = {name: "Tree", description: "A pointy tree", command1: "Chop", command2: "Examine"};
const DOOR: SceneryDef = {name: "Door", description: "The door is shut", command1: "Open", command2: "Close"};
const GATE: SceneryDef = {name: "Gate", description: "A gate", command1: "WalkTo", command2: "Examine"};

const DEFS: MenuDefs = {
    npc: (id) => ({11: MAN, 95: BANKER})[id] ?? null,
    object: (id) => (id === 1 ? TREE : null),
    door: (id) => ({2: DOOR, 3: GATE})[id] ?? null,
    itemName: (id) => ({10: "Coins", 20: "Bones"})[id] ?? "",
};

/** A character at Lumbridge, base attack, defense, strength 10 and hits 12: combat level (10+10+10+12+27)/4 = 17. */
function scene(over: Partial<MenuScene> = {}, players: MenuPlayer[] = [], npcs: MenuNpc[] = []): MenuScene {
    return {
        self: {x: 120, z: 650, level: 17},
        base: [10, 10, 10, 12],
        player: (k) => players.find((p) => `pl:${p.index}` === k) ?? null,
        npc: (k) => npcs.find((n) => `npc:${n.index}` === k) ?? null,
        members: true,
        android: false,
        ...over,
    };
}

const NOTHING: Under = {mobs: [], items: [], walls: [], objects: [], tile: null};

function entries(under: Partial<Under>, s: MenuScene, t: Targeting | null = null) {
    const out: {label: string; actor: string; priority: number; command: Command | null}[] = [];
    worldMenu({...NOTHING, ...under}, s, DEFS, t, (label, actor, priority, command) =>
        out.push({label, actor, priority, command}),
    );
    return out;
}

const lines = (es: {label: string; actor: string}[]) => es.map((e) => `${e.label} ${e.actor}`);

void test("the ground alone: Walk here, sent as a walk to the tile", () => {
    const es = entries({tile: {x: 121, z: 651}}, scene());
    assert.deepEqual(es, [
        {label: "Walk here", actor: "", priority: 920, command: {kind: "walk_here", x: 121, z: 651}},
    ]);
});

void test("an attackable NPC: Attack with its level coloured by the difference, Talk-to, its command, Examine", () => {
    // Man: (3 + 4 + 3 + 7) / 4 = 4; 17 - 4 = 13 > 9: @gre@, and Attack1 (715) for a difference of 0 or more.
    const man = {index: 7, x: 121, z: 650, id: 11};
    const es = sortMenu(entries({mobs: [{kind: "npc", key: "npc:7"}], tile: {x: 121, z: 650}}, scene({}, [], [man])));
    assert.deepEqual(lines(es), [
        "Attack @yel@Man @gre@(level-4)",
        "Talk-to @yel@Man",
        "Pickpocket @yel@Man",
        "Walk here ",
        "Examine @yel@Man",
    ]);
    assert.deepEqual(es[0].command, {kind: "npc_attack", index: 7});
    assert.deepEqual(es[4].command, {kind: "examine", of: "npc", id: 11});
});

void test("an NPC above the player: Attack2 below Walk here, orange by how far above", () => {
    // A level-17 character against an NPC of 21: -4 is below -3, @or2@, priority 2715.
    const big: NpcDef = {...MAN, name: "Big", attack: 21, strength: 21, defense: 21, hits: 21};
    const defs = {...DEFS, npc: (id: number) => (id === 1 ? big : null)};
    const out: string[] = [];
    worldMenu(
        {...NOTHING, mobs: [{kind: "npc", key: "npc:1"}], tile: {x: 1, z: 1}},
        scene({}, [], [{index: 1, x: 1, z: 1, id: 1}]),
        defs,
        null,
        (l, a, p) => out.push(`${p} ${l} ${a}`),
    );
    assert.equal(out[0], "2715 Attack @yel@Big @or2@(level-21)");
});

void test("a banker: no Attack, Talk-to and both commands", () => {
    const es = sortMenu(
        entries({mobs: [{kind: "npc", key: "npc:3"}]}, scene({}, [], [{index: 3, x: 1, z: 1, id: 95}])),
    );
    assert.deepEqual(lines(es), [
        "Talk-to @yel@Banker",
        "Bank @yel@Banker",
        "Collect @yel@Banker",
        "Examine @yel@Banker",
    ]);
    assert.deepEqual(es[2].command, {kind: "npc_command2", index: 3});
});

void test("a player outside the wilderness: Duel with on a members' world, Trade with, Follow, Report abuse", () => {
    const p = {index: 42, x: 121, z: 650, name: "Zezima", level: 20};
    const es = sortMenu(entries({mobs: [{kind: "player", key: "pl:42"}], tile: {x: 121, z: 650}}, scene({}, [p])));
    // 17 - 20 = -3: @or1@.
    assert.deepEqual(lines(es), [
        "Walk here ",
        "Duel with @whi@Zezima @whi@@or1@(level-20)",
        "Trade with @whi@Zezima @whi@@or1@(level-20)",
        "Follow @whi@Zezima @whi@@or1@(level-20)",
        "Report abuse @whi@Zezima @whi@@or1@(level-20)",
    ]);
    assert.equal(es[4].command, null);
    const free = sortMenu(entries({mobs: [{kind: "player", key: "pl:42"}]}, scene({members: false}, [p])));
    assert.equal(free[0].label, "Trade with");
});

void test("in a party, one not of it is invited (Invite to party, sent as 199's party invite); a member is not", () => {
    const p = {index: 42, x: 121, z: 650, name: "Zezima", level: 20};
    const under = {mobs: [{kind: "player" as const, key: "pl:42"}]};
    const party = {names: ["Owner", "zezima", "", "", ""], total: 2};
    assert.deepEqual(lines(sortMenu(entries(under, scene({party}, [p])))), [
        "Duel with @whi@Zezima @whi@@or1@(level-20)",
        "Trade with @whi@Zezima @whi@@or1@(level-20)",
        "Follow @whi@Zezima @whi@@or1@(level-20)",
        "Report abuse @whi@Zezima @whi@@or1@(level-20)",
    ]);
    // The third name needs a party of more than two, by the first member's total: of two, Zezima there is invited.
    const third = {names: ["Owner", "Wren", "Zezima", "", ""], total: 2};
    const es = sortMenu(entries(under, scene({party: third}, [p])));
    assert.deepEqual(lines(es), [
        "Duel with @whi@Zezima @whi@@or1@(level-20)",
        "Trade with @whi@Zezima @whi@@or1@(level-20)",
        "Follow @whi@Zezima @whi@@or1@(level-20)",
        "Report abuse @whi@Zezima @whi@@or1@(level-20)",
        "Invite to party @whi@Zezima @whi@@or1@(level-20)",
    ]);
    assert.deepEqual(es[4].command, {kind: "player_party_invite", index: 42});
    assert.equal(lines(sortMenu(entries(under, scene({party: {...third, total: 3}}, [p])))).length, 4);
    assert.equal(
        entries(under, scene({}, [p])).some((e) => e.label === "Invite to party"),
        false,
        "out of a party",
    );
});

void test("a player in the wilderness: Attack, similar levels first, the rest below Walk here", () => {
    // z 400: 2203 - (400 + 1776) = 27 deep. A level 15: 17 - 15 = 2, similar (805); a level 10: 7, divergent (2805).
    const wild = scene({self: {x: 120, z: 400, level: 17}}, [
        {index: 1, x: 121, z: 400, name: "A", level: 15},
        {index: 2, x: 121, z: 400, name: "B", level: 10},
    ]);
    const a = entries({mobs: [{kind: "player", key: "pl:1"}]}, wild);
    assert.deepEqual(a[0], {
        label: "Attack",
        actor: "@whi@A @whi@@gr1@(level-15)",
        priority: PRIORITY.PLAYER_ATTACK_SIMILAR,
        command: {kind: "player_attack", index: 1},
    });
    const b = entries({mobs: [{kind: "player", key: "pl:2"}]}, wild);
    assert.equal(b[0].priority, PRIORITY.PLAYER_ATTACK_DIVERGENT);
    assert.equal(b[0].actor, "@whi@B @whi@@gr3@(level-10)");
});

void test("the wilderness as the client counts it: below z 427 of a floor, west of x 336", () => {
    assert.equal(wildernessDepth(120, 426), 1);
    assert.equal(wildernessDepth(120, 427), 0);
    assert.equal(wildernessDepth(120, 944 + 400), 27);
    assert.equal(wildernessDepth(336, 100), -50);
});

void test("scenery: its commands but WalkTo and Examine, then Examine, once however many of its faces", () => {
    const es = sortMenu(
        entries(
            {
                objects: [
                    {id: 1, x: 130, z: 640, dir: 0, w: 1, h: 1},
                    {id: 1, x: 130, z: 640, dir: 0, w: 1, h: 1},
                ],
                walls: [{id: 3, x: 131, z: 640, dir: 1}],
            },
            scene(),
        ),
    );
    assert.deepEqual(lines(es), ["Chop @cya@Tree", "Examine @cya@Gate", "Examine @cya@Tree"]);
    assert.deepEqual(es[0].command, {kind: "object_command1", x: 130, z: 640});
    assert.deepEqual(es[1].command, {kind: "examine", of: "boundary", id: 3});
});

void test("a door: Open first, Close below Walk here", () => {
    const es = sortMenu(entries({walls: [{id: 2, x: 5, z: 6, dir: 0}], tile: {x: 5, z: 6}}, scene()));
    assert.deepEqual(lines(es), ["Open @cya@Door", "Walk here ", "Close @cya@Door", "Examine @cya@Door"]);
    assert.deepEqual(es[2].command, {kind: "boundary_command2", x: 5, z: 6, dir: 0});
});

void test("ground items: Take each, Examine but on Android", () => {
    const under = {
        items: [
            {id: 10, x: 1, z: 2},
            {id: 20, x: 1, z: 2},
        ],
    };
    // The quick sort, by hand over [Take Coins 220, Examine Coins 3200, Take Bones 220, Examine Bones 3200], leaves the
    // Examines turned round.
    assert.deepEqual(lines(sortMenu(entries(under, scene()))), [
        "Take @lre@Coins",
        "Take @lre@Bones",
        "Examine @lre@Bones",
        "Examine @lre@Coins",
    ]);
    assert.deepEqual(lines(sortMenu(entries(under, scene({android: true})))), ["Take @lre@Coins", "Take @lre@Bones"]);
    assert.deepEqual(entries(under, scene())[0].command, {kind: "ground_take", x: 1, z: 2, id: 10});
});

void test("an item chosen: its use on each thing, no Walk here, no commands", () => {
    const t: Targeting = {kind: "item", index: 4, id: 20, name: "Bones"};
    const es = sortMenu(
        entries(
            {
                mobs: [{kind: "npc", key: "npc:7"}],
                items: [{id: 10, x: 1, z: 2}],
                objects: [{id: 1, x: 3, z: 3, dir: 0, w: 1, h: 1}],
                walls: [{id: 2, x: 4, z: 4, dir: 1}],
                tile: {x: 1, z: 2},
            },
            scene({}, [], [{index: 7, x: 1, z: 2, id: 11}]),
            t,
        ),
    );
    assert.deepEqual(lines(es), [
        "Use Bones with @lre@Coins",
        "Use Bones with @cya@Door",
        "Use Bones with @cya@Tree",
        "Use Bones with @yel@Man",
    ]);
    assert.deepEqual(es[1].command, {kind: "use_on_boundary", slot: 4, x: 4, z: 4, dir: 1});
});

void test("a worn item chosen on a boundary: the slot -1 and the item's id", () => {
    const t: Targeting = {kind: "item", index: 33, id: 1277, name: "Sword"};
    const es = entries({walls: [{id: 2, x: 4, z: 4, dir: 1}]}, scene(), t);
    assert.deepEqual(es[0].command, {kind: "use_on_boundary", slot: -1, x: 4, z: 4, dir: 1, id: 1277});
});

void test("a spell chosen: only its type's targets, the self cast for types 0 and 1, the ground for 6", () => {
    const under = {
        mobs: [{kind: "npc" as const, key: "npc:7"}],
        items: [{id: 10, x: 1, z: 2}],
        tile: {x: 1, z: 2},
    };
    const s = scene({}, [], [{index: 7, x: 1, z: 2, id: 11}]);
    const bolt: Targeting = {kind: "spell", spell: 0, name: "Wind strike", type: 2};
    assert.deepEqual(lines(entries(under, s, bolt)), ["Cast Wind strike on @yel@Man"]);
    const home: Targeting = {kind: "spell", spell: 1, name: "Teleport", type: 0};
    assert.deepEqual(entries(under, s, home), [
        {label: "Cast Teleport on self", actor: "", priority: 1000, command: {kind: "cast_self", spell: 1}},
    ]);
    const grab: Targeting = {kind: "spell", spell: 16, name: "Telekinetic grab", type: 3};
    assert.deepEqual(entries(under, s, grab)[0].command, {kind: "cast_ground", spell: 16, x: 1, z: 2, id: 10});
    const ground: Targeting = {kind: "spell", spell: 50, name: "Charge", type: 6};
    assert.deepEqual(entries(under, s, ground)[0].command, {kind: "cast_land", spell: 50, x: 1, z: 2});
});

void test("Menu.sort's quick sort: equal priorities in the order it leaves them", () => {
    // Hand-run of ArrayUtil.quickSort over priorities [720, 720, 720] tagged a, b, c: mid 1 swaps to the end
    // ([a, c, b]); i = 0 (even: 720 > 720 no), i = 1 (odd: 721 > 720 yes, swaps with pivot 0: [c, a, b]); pivot 1
    // swaps with the end: [c, b, a].
    const es = ["a", "b", "c"].map((n) => ({n, priority: 720}));
    assert.deepEqual(
        sortMenu(es).map((e) => e.n),
        ["c", "b", "a"],
    );
    const mixed = [
        {n: "examine", priority: 3700},
        {n: "talk", priority: 720},
        {n: "walk", priority: 920},
        {n: "attack", priority: 715},
    ];
    assert.deepEqual(
        sortMenu(mixed).map((e) => e.n),
        ["attack", "talk", "walk", "examine"],
    );
});
