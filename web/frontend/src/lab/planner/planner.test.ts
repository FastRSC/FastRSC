// The Route panel's own parts: a hosted route as it is listed and drawn, and a gate by the game's names. The route
// itself is the walker's (Walker.route, bots/game/route.test.ts).
import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
import {test} from "node:test";
import {readWalkCrossings, type WalkFact} from "../../world/play/walkFile.ts";
import {worldTest} from "../bots/game/nodeWorld.ts";
import {gateHolds, judge} from "./judge.ts";
import {gateText, gateTree, unchecked} from "./needs.ts";
import {readRoutes, routePoints, shownRoute, type PlannedRoute} from "./routes.ts";

void test("a route is drawn with a jump onto each tile a transport lands on", () => {
    const tiles = [
        {x: 10, y: 10},
        {x: 11, y: 11},
        {x: 40, y: 900},
        {x: 40, y: 901},
    ];
    assert.deepEqual(
        routePoints(tiles).map((p) => p.hop),
        [false, false, true, false],
    );
});

void test("a hosted route is listed in ticks, its transports with what a use takes, a void walk marked", () => {
    const ship = {name: "SHIP_PORT_SARIM_TO_KARAMJA", kind: "NpcTalkTransport", cost: 50, region: false};
    const through = {name: "void 3", kind: "VoidWalk", cost: 30, region: false};
    const r = shownRoute(
        {
            weight: 1270,
            time: 970,
            steps: 5,
            hops: [
                {transport: ship, entry: {x: 268, y: 648}, landing: {x: 324, y: 713}},
                {transport: through, entry: {x: 330, y: 713}, landing: {x: 333, y: 713}},
            ],
            tiles: [
                {x: 268, y: 648, jump: false},
                {x: 324, y: 713, jump: true},
            ],
        },
        1.5,
    );
    assert.equal(r.ticks, 97);
    assert.equal(r.cost, 127, "its fares weighed in");
    assert.deepEqual(
        r.hops.map((h) => [h.name, h.void, h.ticks]),
        [
            ["SHIP_PORT_SARIM_TO_KARAMJA", false, 5],
            ["void 3", true, 3],
        ],
    );
    assert.deepEqual(r.tiles, [
        {x: 268, y: 648},
        {x: 324, y: 713},
    ]);
});

void test("a need reads by the game's names, and an assumed-open gate only by what the hosted world leaves out", () => {
    const fact = (kindName: string, item: number, threshold: number, skill = -1, key = ""): WalkFact => ({
        kindName,
        item,
        skill,
        threshold,
        key,
        probe: [false, false],
        refusesNotes: false,
    });
    const facts = [
        fact("CARRIED_AT_LEAST", 10, 30),
        fact("NOT_CARRYING", 318, 0),
        fact("SKILL_AT_LEAST", -1, 35, 16),
        fact("QUEST_COMPLETE", 9, -1),
        fact("CACHE_BOOL", -1, 1, -1, "garv_door"),
        fact("SOMETHING_NEW", 4, 2),
        fact("QUEST_EQUALS", 37, 3),
        fact("QUEST_EQUALS", 37, 4),
        fact("CACHE_INT_AT_LEAST", -1, 1, -1, "essence_entrance"),
        fact("CACHE_INT_AT_LEAST", -1, 2, -1, "essence_entrance"),
    ];
    const say = (gate: number[], checked: number[] | null = null) =>
        gateText(unchecked(gateTree(gate), checked && gateTree(checked)), facts, "radium");
    assert.equal(say([2, 0, 2, 1, 4, 2]), "30 coins and no Karamja rum");
    assert.equal(say([2, 0, 2, 1, 4, 2], [2, 0]), "no Karamja rum", "the coins are still checked");
    assert.equal(say([2, 0], [2, 0]), "30 coins", "nothing left: the gate whole");
    assert.equal(say([2, 2, 3, 3, 2, 4, 5, 2, 4, 2]), "Agility 35 and (Prince Ali rescue not done or garv_door)");
    assert.equal(say([2, 5]), "SOMETHING_NEW(4 2)", "a kind without a name: the walker's form");
    assert.equal(say([2, 10]), null, "a fact past the file's: the caller keeps the walker's text");
    assert.equal(say([2, 6, 2, 7, 5, 2]), "Biohazard at stage 3 or 4", "one quest's stages, as one");
    assert.equal(say([2, 6, 2, 7, 5, 2, 2, 4, 4, 2]), "(Biohazard at stage 3 or 4) and garv_door");
    assert.equal(say([2, 8, 3, 9, 4, 2]), "essence_entrance = 1", "at least a stage and not the next: that stage");
});

void worldTest("the walker file's transports carry their gates, kinds, costs and entries", async () => {
    const file = readWalkCrossings(
        new Uint8Array(await readFile(new URL("../../../target/lab-nav/radium/walk", import.meta.url))),
    );
    const ship = file.transports.find((t) => t.name === "SHIP_PORT_SARIM_TO_KARAMJA");
    assert.ok(ship);
    assert.equal(ship.region, -1);
    assert.equal(ship.landing, null);
    assert.ok(ship.cost > 0);
    assert.ok(
        ship.entries.some((e) => e.lx === 324 && e.ly === 713),
        JSON.stringify(ship.entries),
    );
    const casts = file.transports.filter((t) => t.region >= 0);
    assert.ok(casts.length > 0 && casts.every((t) => t.landing !== null && t.entries.length === 0));
});

void test("every route known is judged for a state: those it may take first, lightest first, its pick the planner's", () => {
    // Each need reads one fact: fact 1 unmet, fact 2 met; the first route pays a 30 coins fare.
    const route = (weight: number, coins: number, gates: number[][]) => ({
        ticks: weight / 10,
        weight,
        coins: {total: coins, fares: coins > 0 ? [{transport: "SHIP", count: coins, when: "true"}] : []},
        needs: gates.map((gate) => ({text: "t", facts: [gate[1]], gate, transports: ["X"]})),
        transports: [{index: 3, name: "SHIP", entry: [268, 648] as [number, number], landing: null}],
        path: [944 * 648 + 268, 944 * 713 + 324],
    });
    const json = JSON.stringify({
        truncated: false,
        completeTo: null,
        work: 9,
        routes: [route(500, 30, []), route(700, 0, [[2, 1]]), route(900, 0, [[2, 2]]), route(1200, 0, [])],
    });
    const truths = [false, false, true];
    const known = readRoutes(json, {
        width: 944,
        label: (g) => g.text,
        meets: (gate) => gateHolds(gate, truths),
        coins: 0,
    });
    assert.deepEqual(
        known.routes.map((r) => [r.coinsMet, r.needs.map((n) => n.met), r.takes]),
        [
            [false, [], false],
            [true, [false], false],
            [true, [true], true],
            [true, [], true],
        ],
    );
    assert.deepEqual(known.routes[0].tiles, [
        {x: 268, y: 648},
        {x: 324, y: 713},
    ]);
    const planned = (weight: number): PlannedRoute => ({
        ticks: weight / 10,
        cost: weight / 10,
        weight,
        tiles: [],
        hops: [],
        steps: 1,
        ms: 0,
    });
    const v = judge(known, planned(900));
    assert.deepEqual(v.order, [2, 3, 0, 1], "those it may take first, then the rest");
    assert.equal(v.pick, 2);
    assert.equal(v.agrees, true);
    assert.equal(judge(known, planned(500)).agrees, false, "the planner took a route the state cannot");
    assert.equal(judge(known, null).agrees, false);
    // Without the free walk round: nothing it may take, and the planner finds nothing.
    const gated = JSON.stringify({
        ...(JSON.parse(json) as object),
        routes: [route(500, 30, []), route(700, 0, [[2, 1]])],
    });
    const nv = judge(readRoutes(gated, {width: 944, label: (g) => g.text, meets: () => false, coins: 0}), null);
    assert.equal(nv.pick, null);
    assert.equal(nv.agrees, true, "no route either way");
    assert.deepEqual(nv.order, [0, 1], "all lacking, lightest first");
});
