import assert from "node:assert/strict";
import {test} from "node:test";
import type {Account, CharacterDetail} from "../api";
import type {BotState, HostedBot, MemNode, ScriptFile} from "./api";
import {
    BOTS_FIRST,
    addEdit,
    botRows,
    botWorlds,
    filterBots,
    followAddress,
    lineCol,
    liveDetail,
    mapOpensAt,
    memoryHref,
    nodesById,
    parseStoreParam,
    parseValue,
    scalarText,
    setEdit,
    stateCounts,
    stepTo,
    storeParam,
    watchEvent,
    NOTHING_WATCHED,
    LINES_KEPT,
    varName,
    fullness,
    reasonShown,
    scriptChoices,
    shownRealm,
    STATE_LABEL,
} from "./logic.ts";

const character = (realm: string, online: number | null = null) => ({
    realm,
    totalLevel: 30,
    combatLevel: 3,
    questPoints: 0,
    online: online == null ? null : {world: online, worldName: String(online)},
    lastSeenMs: 0,
    lastWorld: null,
});

const account = (name: string, ...realms: string[]): Account => ({
    name,
    createdMs: 0,
    characters: realms.map((r) => character(r)),
});

const bot = (realm: string, character: string, state: HostedBot["state"], world = 1, generation = 1): HostedBot => ({
    realm,
    character,
    world,
    entry: `scripts/${character.toLowerCase()}.ts`,
    files: {},
    program: "",
    running: state === "running" || state === "starting",
    generation,
    state,
    reason: state === "faulted" ? "TypeError" : "",
    stateMs: 0,
    api: 3,
    updateError: "",
    lastStatus: null,
});

void test("every character a row, its bot found by realm and name in any case", () => {
    const rows = botRows(
        [account("Wren", "radium", "kimchi"), account("Mossy", "radium")],
        [bot("kimchi", "wren", "running", 1001), bot("radium", "MOSSY", "faulted")],
    );
    assert.equal(rows.length, 3);
    assert.equal(rows.find((r) => r.name === "Wren" && r.realm === "kimchi")?.bot?.world, 1001);
    assert.equal(rows.find((r) => r.name === "Wren" && r.realm === "radium")?.bot, null);
    assert.equal(rows.find((r) => r.name === "Mossy")?.bot?.state, "faulted");
    assert.deepEqual(stateCounts(rows), {faulted: 1, running: 1, starting: 0, parked: 0, stopped: 0, none: 1});
});

void test("the list filtered by search, realm, world and state, and sorted with faults first when asked", () => {
    const rows = botRows(
        [account("Wren", "radium", "kimchi"), account("Mossy", "radium"), account("Pebble", "radium")],
        [
            bot("kimchi", "Wren", "running", 1001),
            bot("radium", "Mossy", "faulted", 2),
            bot("radium", "Pebble", "stopped", 1),
        ],
    );
    const names = (f: Partial<Parameters<typeof filterBots>[1]>, sort = BOTS_FIRST) =>
        filterBots(rows, {q: "", realm: "", world: null, state: "", ...f}, sort).map((r) => `${r.name}/${r.realm}`);
    assert.deepEqual(names({}, {by: "state", desc: false}), [
        "Mossy/radium",
        "Wren/kimchi",
        "Pebble/radium",
        "Wren/radium",
    ]);
    assert.deepEqual(names({realm: "radium"}), ["Mossy/radium", "Pebble/radium", "Wren/radium"]);
    assert.deepEqual(names({world: 2}), ["Mossy/radium"]);
    assert.deepEqual(names({state: "none"}), ["Wren/radium"]);
    assert.deepEqual(names({q: "pebble.ts"}), ["Pebble/radium"]);
    assert.deepEqual(names({}, {by: "name", desc: false}), [
        "Mossy/radium",
        "Pebble/radium",
        "Wren/kimchi",
        "Wren/radium",
    ]);
    // A character with no bot stays last by world either way.
    assert.deepEqual(names({}, {by: "world", desc: true}).at(-1), "Wren/radium");
    assert.deepEqual(names({}, {by: "world", desc: false}).at(-1), "Wren/radium");
    assert.deepEqual(botWorlds(rows, ""), [1, 2, 1001]);
    assert.deepEqual(botWorlds(rows, "radium"), [1, 2]);
});

void test("the list's first order keeps a row in its place as its bot stops or faults", () => {
    const accounts = [account("Alder", "radium"), account("Birch", "radium"), account("Cedar", "radium")];
    const order = (states: readonly BotState[]) =>
        filterBots(
            botRows(
                accounts,
                ["Alder", "Birch", "Cedar"].map((n, i) => bot("radium", n, states[i], 1)),
            ),
            {q: "", realm: "", world: null, state: ""},
            BOTS_FIRST,
        ).map((r) => r.name);
    const before = order(["running", "running", "running"]);
    assert.deepEqual(order(["running", "stopped", "running"]), before, "Birch stopped stays put");
    assert.deepEqual(order(["running", "starting", "faulted"]), before);
});

void test("why a bot is in its state shown unless it runs, else why its latest version does not; the scripts to pick, the user's first", () => {
    const late = "Your latest version of main.ts does not compile, so it runs the one before: main.ts: nope";
    assert.equal(
        reasonShown({state: "stopped", reason: "Login refused: character in use", updateError: late}),
        "Login refused: character in use",
    );
    assert.equal(reasonShown({state: "starting", reason: "Engine unavailable", updateError: ""}), "Engine unavailable");
    assert.equal(reasonShown({state: "running", reason: "stale", updateError: ""}), "");
    assert.equal(
        reasonShown({state: "running", reason: "", updateError: late}),
        late,
        "a running bot runs the one before",
    );
    assert.equal(reasonShown({state: "stopped", reason: "", updateError: late}), late);
    assert.equal(reasonShown(null), "");
    assert.equal(STATE_LABEL.none, "No script");
    const realms = [{key: "radium"}, {key: "kimchi"}];
    assert.equal(shownRealm(realms, "kimchi", []), "kimchi");
    assert.equal(shownRealm(realms, "nope", [{realm: "kimchi"}]), "kimchi", "the first with a bot");
    assert.equal(shownRealm(realms, null, null), "radium");
    const file = (path: string): ScriptFile => ({path, version: 1, bytes: 1, updatedMs: 0, api: 9, stuck: ""});
    assert.deepEqual(
        scriptChoices([file("b.ts"), file("types.d.ts"), file("a.ts")], ["examples/fighter.ts"]).map((g) => [
            g.label,
            g.items.map((i) => i.path),
        ]),
        [
            ["Your scripts", ["a.ts", "b.ts"]],
            ["Examples", ["examples/fighter.ts"]],
        ],
    );
});

void test("a store as the address names it, and back", () => {
    for (const s of [{kind: "user"}, {kind: "world", world: 2}, {kind: "bot", character: "Big Wren"}] as const) {
        assert.deepEqual(parseStoreParam(storeParam(s)), s);
    }
    assert.equal(parseStoreParam("world:x"), null);
    assert.equal(parseStoreParam("bot:"), null);
    assert.equal(
        memoryHref("kimchi", {kind: "bot", character: "Big Wren"}),
        "/bots/memory/kimchi?store=bot%3ABig%20Wren",
    );
});

void test("a compile error's offset as line and column", () => {
    assert.deepEqual(lineCol("abc\ndef\nghi", 0), {line: 1, col: 1});
    assert.deepEqual(lineCol("abc\ndef\nghi", 5), {line: 2, col: 2});
    assert.deepEqual(lineCol("abc\ndef", 99), {line: 2, col: 4});
});

void test("a watch's events: a full one replaces, others add, lines kept to the bound, a denial kept", () => {
    let w = watchEvent(NOTHING_WATCHED, {
        name: "wren",
        world: 1,
        tick: 10,
        full: true,
        state: "running",
        why: "",
        cpu: {turn: "ran", taken: 120, bucket: 9000},
        lines: [{kind: "game", from: "", text: "Welcome"}],
    });
    assert.equal(w.state, "running");
    assert.equal(w.cpu?.taken, 120);
    w = watchEvent(w, {name: "wren", world: 1, tick: 11, cpu: {turn: "satOut", taken: 0, bucket: 100}});
    assert.equal(w.state, "running");
    assert.equal(w.lines.length, 1);
    assert.equal(w.cpu?.turn, "satOut");
    w = watchEvent(w, {name: "wren", world: 1, tick: 12, state: "faulted", why: "TypeError: x"});
    assert.equal(w.why, "TypeError: x");
    assert.equal(w.cpu, null, "a bot no longer running holds no last turn");
    w = watchEvent(w, {name: "wren", world: 1, tick: 13, vars: {"scripts/a.ts#n": 3}});
    assert.deepEqual(w.vars, {"scripts/a.ts#n": 3});
    const many = Array.from({length: LINES_KEPT + 5}, (_, i) => ({kind: "public", from: "x", text: String(i)}));
    w = watchEvent(w, {name: "wren", world: 1, tick: 14, lines: many});
    assert.equal(w.lines.length, LINES_KEPT);
    assert.equal(w.lines.at(-1)?.text, String(LINES_KEPT + 4));
    w = watchEvent(w, {name: "wren", world: 1, tick: 15, full: true, state: "running", why: ""});
    assert.equal(w.lines.length, 0);
    assert.deepEqual(w.vars, {"scripts/a.ts#n": 3}, "a full part keeps the variables till asked again");
    assert.equal(
        watchEvent(w, {name: "wren", denied: true, why: "too many bots watched"}).denied,
        "too many bots watched",
    );
    assert.deepEqual(varName("scripts/a.ts#count"), {file: "scripts/a.ts", name: "count"});
});

void test("a value typed, by its kind; numbers strict", () => {
    assert.deepEqual(parseValue("num", "12.5"), {t: "num", v: 12.5});
    assert.deepEqual(parseValue("num", "-Infinity"), {t: "num", v: "-Infinity"});
    assert.equal(parseValue("num", "12abc"), null);
    assert.equal(parseValue("num", ""), null);
    assert.equal(parseValue("num", "1e999"), null);
    assert.deepEqual(parseValue("text", ""), {t: "text", v: ""});
    assert.deepEqual(parseValue("bool", "false"), {t: "bool", v: false});
    assert.equal(scalarText({t: "text", v: 'a"b'}), '"a\\"b"');
    assert.equal(scalarText({t: "def", kind: "item", id: 10}), "item(10)");
    assert.equal(scalarText({t: "num", v: -0}), "-0");
});

void test("the steps to a container's items, the edits on them, and refs found by id", () => {
    const tree: MemNode = {
        t: "obj",
        id: 1,
        items: [
            ["list", {t: "list", id: 2, items: [{t: "num", v: 1}]}],
            [
                "map",
                {
                    t: "map",
                    id: 3,
                    items: [
                        [
                            {t: "text", v: "k"},
                            {t: "ref", id: 2},
                        ],
                    ],
                },
            ],
            ["set", {t: "set", id: 4, items: [{t: "num", v: 7}]}],
            ["me", {t: "ref", id: 1}],
        ],
    };
    const [, list] = tree.items[0];
    const [, map] = tree.items[1];
    const [, set] = tree.items[2];
    assert.deepEqual(stepTo(tree, 0), {key: "list"});
    assert.deepEqual(stepTo(list, 0), {index: 0});
    assert.deepEqual(stepTo(map, 0), {entry: {t: "text", v: "k"}});
    assert.deepEqual(stepTo(set, 0), {entry: {t: "num", v: 7}});
    assert.deepEqual([...nodesById(tree).keys()], [1, 2, 3, 4]);
    assert.deepEqual(setEdit([{key: "a"}], {t: "list", id: 9, items: []}), {
        at: [{key: "a"}],
        set: {t: "list", items: []},
    });
    assert.deepEqual(addEdit([{key: "set"}], {t: "num", v: 3}), {at: [{key: "set"}], add: {t: "num", v: 3}});
    assert.equal(fullness(48, 64), 75);
    assert.equal(fullness(99, 0), 0);
});

void test("a bot's map follows it, marked; its panels the world's where its follow holds them", () => {
    assert.equal(
        followAddress(1, "Big Wren", {x: 120, z: 640}).toString(),
        "world=1&player=Big+Wren&follow=1&mark=1&x=120&z=640&zoom=40",
    );
    const saved: CharacterDetail = {
        account: "Wren",
        realm: "radium",
        skillCur: [1],
        skillMax: [1],
        skillXp: [0],
        combatLevel: 3,
        questPoints: 0,
        fatigue: 0,
        inventory: [{id: 10, amount: 5, noted: false, worn: false}],
        bank: [],
        worn: [],
        x: 1,
        y: 2,
    };
    assert.equal(liveDetail(saved, null), saved);
    const d = liveDetail(saved, {
        x: 100,
        y: 500,
        floor: 1,
        inventory: [{item: 1, amount: 1, worn: true}],
        skills: [{current: 5, max: 7, experience: 300}],
        equipment: null,
    });
    assert.equal(d.y, 1444);
    assert.deepEqual(d.skillCur, [5]);
    assert.deepEqual(d.worn, [{id: 1, amount: 1, noted: false, worn: true}]);
    assert.deepEqual(d.bank, []);

    // A tick that moved the bot alone: its panels' parts the same, so they are not drawn again.
    const inventory = [{item: 1, amount: 1, worn: true}];
    const skills = [{current: 5, max: 7, experience: 300}];
    const a = liveDetail(saved, {x: 100, y: 500, inventory, skills, equipment: null});
    const b = liveDetail(saved, {x: 101, y: 500, inventory, skills, equipment: null});
    assert.notEqual(a, b);
    assert.equal(a.inventory, b.inventory);
    assert.equal(a.worn, b.worn);
    assert.equal(a.skillCur, b.skillCur);
    const c = liveDetail(saved, {x: 101, y: 500, inventory: [{item: 2, amount: 1}], skills, equipment: null});
    assert.notEqual(c.inventory, b.inventory, "a new inventory record, a new part");
});

void test("the bot's map opens where its world shows it, waiting for that while it runs, else where it was saved", () => {
    const saved = {x: 216, y: 744};
    assert.deepEqual(mapOpensAt(saved, {x: 246, y: 574, floor: 0}, true), {x: 246, z: 574});
    assert.deepEqual(mapOpensAt(saved, {x: 246, y: 630, floor: 1}, false), {x: 246, z: 944 + 630}, "a floor's rows");
    assert.equal(mapOpensAt(saved, null, true), null, "its live place is still to come: not the saved place first");
    assert.equal(mapOpensAt(saved, {inventory: null}, true), null, "records with no place yet");
    assert.deepEqual(mapOpensAt(saved, null, false), {x: 216, z: 744}, "stopped: where it was saved");
    assert.equal(mapOpensAt(null, null, false), null);
});
