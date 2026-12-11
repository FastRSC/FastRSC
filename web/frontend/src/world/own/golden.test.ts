import {test} from "node:test";
import assert from "node:assert/strict";
import {readdirSync, readFileSync} from "node:fs";
import {
    type ClientState,
    type Exchange,
    type ItemLookup,
    type Offered,
    PRIVATE_RECEIVE,
    PRIVATE_SEND,
} from "./client.ts";
import {decoderOf} from "./streams.ts";
import {readSeed} from "./seed.ts";
import {type OwnView, VIEW_CUSTOM} from "./view.ts";

/**
 * Each family's golden stream (the server's `OwnStreamGoldenTest` writes them): the seed read is the view the server
 * held, and each tick's bytes decoded leave the view it held after that tick, and say what its updates said: every
 * line in its words (115's in its word list), whose side of a dialogue it is and whom an NPC speaks to, bubbles, damage,
 * projectiles and teleport bubbles, and nothing more.
 */

const GOLDEN = new URL("./golden/", import.meta.url);

interface GoldenView {
    self: number[];
    players: {at: number[]; name: string | null}[];
    npcs: number[][];
    items: number[][];
    scenery: number[][];
    boundaries: number[][];
}

interface Golden {
    version: number;
    family: string;
    seed: string;
    seedView: GoldenView;
    /** The server's view of the client state (its `ViewJson.client`). */
    seedClient: Record<string, unknown>;
    /** By id: whether the item stacks, whether it is worn. */
    items: Partial<Record<string, [boolean, boolean]>>;
    ticks: {bytes: string; view: GoldenView; client: Record<string, unknown>; events: (string | number)[][]}[];
}

function lookup(items: Golden["items"]): ItemLookup {
    return (id) => {
        const d = items[String(id)];
        if (!d) throw new Error(`the golden file has no definition of item ${id}`);
        return {stackable: d[0], wearable: d[1]};
    };
}

const flag = (b: boolean) => (b ? 1 : 0);
const isPrivate = (m: {type: number | null}) => m.type === PRIVATE_RECEIVE || m.type === PRIVATE_SEND;
const offered = (o: Offered[]) => o.map((i) => [i.id, i.amount, flag(i.noted)]);

function byName<T>(rows: readonly T[], name: (t: T) => string): T[] {
    return rows.slice().sort((a, b) => {
        const x = name(a).toLowerCase();
        const y = name(b).toLowerCase();
        return x < y ? -1 : x > y ? 1 : 0;
    });
}

/** The client state in the shape `ViewJson.client` writes. */
function clientJson(c: ClientState): Record<string, unknown> {
    const exchange = (e: Exchange | null, duel: boolean) =>
        e && {
            stage: e.stage,
            with: e.with,
            withName: e.withName,
            theirs: offered(e.theirs),
            mine: e.mine && offered(e.mine),
            ...(duel ? {rules: (e.rules ?? []).map(flag)} : {}),
            accepted: e.accepted,
            otherAccepted: e.otherAccepted,
        };
    return {
        inventory: c.inventory.map((i) => [i.id, i.amount, flag(i.wielded), flag(i.noted)]),
        equipment: sorted([...c.equipment].map(([slot, w]) => [slot, w.id, w.amount])),
        equipmentStats: c.equipmentStats,
        stats: c.stats,
        questPoints: c.questPoints,
        quests: c.quests ? c.quests.map((q) => [q.id, q.stage, q.name, flag(q.complete)]) : null,
        prayers: c.prayers ? c.prayers.map(flag) : null,
        fatigue: c.fatigue,
        combatStyle: c.combatStyle,
        settings: c.settings && [c.settings.camera, c.settings.mouse, c.settings.sound],
        privacy: c.privacy && [c.privacy.chat, c.privacy.private, c.privacy.trade, c.privacy.duel, c.privacy.hidden],
        friends: byName(c.friends, (f) => f.name).map((f) => [f.name, flag(f.online)]),
        ignores: byName(c.ignores, (i) => i.name).map((i) => i.name),
        bank: c.bank.open
            ? {open: true, max: c.bank.max, items: c.bank.items.map((i) => [i.id, i.amount])}
            : {open: false},
        presets: c.presets
            ? c.presets.map((p) => ({
                  inventory: p.inventory.flatMap((i, slot) => (i ? [[slot, i.id, i.amount, flag(i.noted)]] : [])),
                  equipment: p.equipment.flatMap((w, slot) => (w ? [[slot, w.id, w.amount]] : [])),
              }))
            : null,
        shop: c.shop.open
            ? {
                  open: true,
                  general: c.shop.general,
                  sell: c.shop.sellModifier,
                  buy: c.shop.buyModifier,
                  sensitivity: c.shop.sensitivity,
                  items: c.shop.items.map((i) => [i.id, i.amount, i.base]),
              }
            : {open: false},
        trade: exchange(c.trade, false),
        duel: exchange(c.duel, true),
        menu: c.menu,
        sleep: c.sleep,
        messages: c.messages.map((m) => [m.type, m.text, m.sender]),
        private: c.shown.filter(isPrivate).map((m) => [m.type, m.text, m.sender]),
        kills: c.kills && [c.kills.total, c.kills.lastNpc, c.kills.recent],
        tutorial: c.tutorial,
        blackHole: c.blackHole,
        party: c.party,
        box: c.box && [c.box.text, flag(c.box.big)],
        deaths: c.deaths,
        loggedOut: c.loggedOut,
        cantLogout: c.cantLogout,
    };
}

/** A name as `ChatLine.name` folds it. */
const fold = (n: string) =>
    n
        .toLowerCase()
        .replace(/[^a-z0-9]/g, " ")
        .trim();

const bytes = (b64: string) => new Uint8Array(Buffer.from(b64, "base64"));

const sorted = (rows: number[][]) =>
    rows.slice().sort((a, b) => {
        for (let i = 0; i < Math.min(a.length, b.length); i++) if (a[i] !== b[i]) return a[i] - b[i];
        return a.length - b.length;
    });

function check(v: OwnView, want: GoldenView, where: string): void {
    assert.deepEqual([v.self.index, v.self.x, v.self.y, v.self.sprite], want.self, `${where}: the client itself`);
    assert.deepEqual(
        v.players.map((p) => [p.index, p.x, p.y, p.sprite]),
        want.players.map((p) => p.at),
        `${where}: the players`,
    );
    for (const p of want.players) {
        if (p.name == null) continue;
        const look = v.lookOf(p.at[0]);
        assert.equal(look && fold(look.name), fold(p.name), `${where}: player ${p.at[0]}'s name`);
    }
    assert.deepEqual(
        v.npcs.map((n) => [n.index, n.x, n.y, n.sprite, n.id]),
        want.npcs,
        `${where}: the NPCs`,
    );
    assert.deepEqual(sorted(v.items.map((t) => [t.x, t.y, t.id])), want.items, `${where}: the ground items`);
    const custom = v.layout.view === VIEW_CUSTOM;
    assert.deepEqual(
        sorted([...v.scenery.values()].map((t) => (custom ? [t.x, t.y, t.id, t.dir ?? -1] : [t.x, t.y, t.id]))),
        want.scenery,
        `${where}: the scenery`,
    );
    assert.deepEqual(
        sorted([...v.boundaries.values()].map((t) => [t.x, t.y, t.id, t.dir ?? -1])),
        want.boundaries,
        `${where}: the boundaries`,
    );
}

function said(v: OwnView, e: (string | number)[], where: string): void {
    const [kind, index] = e as [string, number];
    const npc = kind.startsWith("npc");
    const marks = (npc ? v.npcMarks : v.playerMarks).get(index);
    switch (kind) {
        case "chat":
        case "npcChat": {
            const line = v.lines.find((l) => l.npc === npc && l.index === index);
            assert.ok(line, `${where}: ${kind} of ${index}`);
            assert.equal(line.text, e[2], `${where}: ${kind} of ${index}`);
            if (npc) assert.equal(line.to, e[3], `${where}: whom NPC ${index} speaks to`);
            else assert.equal(line.kind, e[3], `${where}: ${kind} of ${index}'s kind`);
            assert.equal(marks?.chat?.tick, v.tick);
            break;
        }
        case "shot":
            assert.ok(
                v.shots.some(
                    (s) =>
                        s.fromNpc === (e[1] === 1) &&
                        s.from === e[2] &&
                        s.toNpc === (e[3] === 1) &&
                        s.to === e[4] &&
                        s.sprite === e[5],
                ),
                `${where}: ${JSON.stringify(e)} among ${JSON.stringify(v.shots)}`,
            );
            break;
        case "teleport":
            assert.ok(
                v.teleports.some((b) => b.grab === (e[1] === 1) && b.x === e[2] && b.y === e[3]),
                `${where}: ${JSON.stringify(e)} among ${JSON.stringify(v.teleports)}`,
            );
            break;
        case "bubble":
            assert.deepEqual(marks?.bubble, {id: e[2], tick: v.tick}, `${where}: bubble of ${index}`);
            break;
        case "damage":
        case "npcDamage":
            assert.deepEqual(marks?.damage, {amount: e[2], tick: v.tick}, `${where}: ${kind} of ${index}`);
            assert.deepEqual(marks.hits, {hits: e[3], max: e[4]}, `${where}: ${kind} of ${index}'s hits`);
            break;
        default:
            assert.fail(`${where}: no event ${kind}`);
    }
}

const files = readdirSync(GOLDEN).filter((f) => f.endsWith(".json"));

const seeds = files.map((f) => readSeed(bytes((JSON.parse(readFileSync(new URL(f, GOLDEN), "utf8")) as Golden).seed)));

void test("there is a golden stream for each view encoding and each family", () => {
    assert.deepEqual([...new Set(seeds.map((v) => v.layout.view))].sort(), [0, 1, 2, 3]);
    assert.deepEqual(
        [...new Set(seeds.map((v) => v.family))].sort((a, b) => a - b),
        Array.from({length: 13}, (_, i) => i),
    );
    assert.ok(
        seeds.some((v) => v.family === 0 && v.notes),
        "a custom stream with bank notes",
    );
});

for (const file of files) {
    void test(`the ${file.replace(".json", "")} golden stream decodes to the server's views`, () => {
        const g = JSON.parse(readFileSync(new URL(file, GOLDEN), "utf8")) as Golden;
        const v = readSeed(bytes(g.seed), lookup(g.items));
        assert.equal(v.version, g.version);
        check(v, g.seedView, "the seed");
        assert.deepEqual(clientJson(v.client), g.seedClient, "the seed's client state");
        const decoder = decoderOf(v.layout.view);
        g.ticks.forEach((t, i) => {
            v.apply(bytes(t.bytes), decoder);
            check(v, t.view, `tick ${i + 1}`);
            assert.deepEqual(clientJson(v.client), t.client, `tick ${i + 1}: the client state`);
            for (const e of t.events) said(v, e, `tick ${i + 1}`);
            const count = (k: string) => t.events.filter((e) => e[0] === k).length;
            assert.equal(v.shots.length, count("shot"), `tick ${i + 1}: the projectiles`);
            assert.equal(v.teleports.length, count("teleport"), `tick ${i + 1}: the teleport bubbles`);
            assert.equal(v.lines.length, count("chat") + count("npcChat"), `tick ${i + 1}: the lines`);
        });
    });
}
