import assert from "node:assert/strict";
import {test} from "node:test";
import type {World} from "../home/api.ts";
import type {Realm} from "./realms.ts";
import {listedWorlds} from "./worldRows.ts";

const realms: Realm[] = [
    {key: "kimchi", name: "Kimchi", root: "/c/k", baked: true, worlds: [1001, 1002]},
    {key: "radium", name: "Radium", root: "/c/r", baked: true, worlds: [1]},
];
const site = (world: number, realm: string, players: number | null): World => ({
    world,
    realm,
    name: `${realm}-${world}`,
    live: players != null,
    players,
    full: false,
    tickMs: 430,
    tick: {p50Ms: 43, p95Ms: 80},
    browser: true,
    pending: false,
});

void test("the list is the realms' worlds in their order, the website's figures until the socket sends its own", () => {
    const rows = listedWorlds(realms, [], [site(1, "radium", 3), site(1002, "kimchi", 7), site(1001, "kimchi", null)]);
    assert.deepEqual(
        rows.map((w) => [w.world, w.realm, w.live, w.players, w.tick?.p50Ms]),
        [
            [1001, "kimchi", false, null, 43],
            [1002, "kimchi", true, 7, 43],
            [1, "radium", true, 3, 43],
        ],
    );
});

void test("the socket's live state and count win, the website's tick kept for the load", () => {
    const rows = listedWorlds(
        realms,
        [
            {world: 1001, name: "kimchi-1001", live: true, players: 12},
            {world: 1002, name: "kimchi-1002", live: false, players: 0},
        ],
        [site(1001, "kimchi", 10), site(1002, "kimchi", 7)],
    );
    assert.deepEqual(
        rows.map((w) => [w.world, w.live, w.players, w.tickMs]),
        [
            [1001, true, 12, 430],
            [1002, false, null, 430],
            [1, false, null, null],
        ],
    );
});

void test("before the website answers, the socket's worlds are listed without a tick, none pending", () => {
    const [first] = listedWorlds(realms, [{world: 1001, name: "kimchi-1001", live: true, players: 2}], null);
    assert.deepEqual(first, {
        world: 1001,
        realm: "kimchi",
        name: "kimchi-1001",
        live: true,
        players: 2,
        full: false,
        tickMs: null,
        tick: null,
        browser: false,
        pending: false,
    });
});

void test("a world is full by the website's word while it is live", () => {
    const full = {...site(1001, "kimchi", 2000), full: true};
    const rows = listedWorlds(
        realms,
        [
            {world: 1001, name: "kimchi-1001", live: true, players: 1998},
            {world: 1002, name: "kimchi-1002", live: false, players: 0},
        ],
        [full, {...site(1002, "kimchi", 2000), full: true}],
    );
    assert.deepEqual(
        rows.map((w) => [w.world, w.full]),
        [
            [1001, true],
            [1002, false],
            [1, false],
        ],
    );
});
