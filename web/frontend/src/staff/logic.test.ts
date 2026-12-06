import assert from "node:assert/strict";
import {test} from "node:test";
import type {IpHeld, PlayerAccount, PlayerCharacter} from "./api.ts";
import {
    ACCOUNTS_FIRST,
    ACTIONS_FIRST,
    auditHref,
    characterColumns,
    CHARACTERS_FIRST,
    charactersHref,
    HELD_FIRST,
    ipKey,
    readSort,
    sortAccounts,
    sortCache,
    sortHeld,
    sortKills,
    sortQuests,
    customMinutes,
    dayMs,
    detailText,
    durations,
    forGood,
    ipDurations,
    givableGroups,
    loginsHref,
    maySanction,
    offlineHref,
    playerHref,
    NO_FILTER,
    readAudit,
    until,
} from "./logic.ts";

void test("a staff read's line: its operation and arguments, then its counts; no session, no address", () => {
    assert.equal(
        detailText({
            action: "staff_read",
            detail: {op: "search", args: {q: "Wren", limit: 25}, rows: 2, session: "abc", peer: "10.0.0.1"},
        }),
        "search · q Wren · limit 25 · rows 2",
    );
    assert.equal(detailText({action: "ban", detail: {minutes: 60, by: "Kestrel"}}), "minutes 60 · by Kestrel");
    assert.equal(detailText({action: "x", detail: null}), "");
    assert.equal(detailText({action: "x", detail: {list: [1, 2], none: null}}), "list [1,2] · none —");
});

void test("the audit's filters through its address, unknown and malformed ones dropped", () => {
    assert.deepEqual(readAudit(""), NO_FILTER);
    const f = {issuer: "Kestrel", account: "", actions: ["staff_read"], routine: false, from: "2026-11-30", to: ""};
    assert.equal(auditHref(f), "/staff/audit?issuer=Kestrel&from=2026-11-30&action=staff_read");
    assert.deepEqual(readAudit("?issuer=Kestrel&action=staff_read&from=2026-11-30"), f);
    const two = {...NO_FILTER, actions: ["ban", "staff_log 3"]};
    assert.equal(auditHref(two), "/staff/audit?action=ban&action=staff_log+3");
    assert.deepEqual(readAudit("?action=ban&action=staff_log+3&action=ban&action="), two, "each once, none empty");
    assert.deepEqual(readAudit("?action=a%2Cb").actions, ["a,b"], "a value is never split");
    assert.deepEqual(readAudit("?from=yesterday&x=1"), NO_FILTER);
    assert.equal(auditHref(NO_FILTER), "/staff/audit");
    const routine = {...NO_FILTER, routine: true};
    assert.equal(auditHref(routine), "/staff/audit?routine=1", "views and sign-ins asked for");
    assert.deepEqual(readAudit("?routine=1"), routine);
    assert.deepEqual(readAudit("?routine=yes"), NO_FILTER);
});

void test("a day's bounds are UTC, the end the next day's start", () => {
    assert.equal(dayMs("2026-11-30"), Date.UTC(2026, 10, 30));
    assert.equal(dayMs("2026-11-30", true), Date.UTC(2026, 11, 1));
    assert.equal(dayMs(""), null);
});

void test("a sanction's end: for good, until a time, or none once past", () => {
    assert.deepEqual(until(-1, 100), {forGood: true, at: 0});
    assert.deepEqual(until(500, 100), {forGood: false, at: 500});
    assert.equal(until(0, 100), null);
    assert.equal(until(50, 100), null);
});

void test("the groups given: below the viewer's own, and only to a user below it", () => {
    assert.deepEqual(
        givableGroups(1, 10).map((g) => g.id),
        [2, 3, 5, 7, 8, 9, 10],
    );
    assert.deepEqual(givableGroups(1, 1), []);
    assert.deepEqual(givableGroups(3, 2), []);
    assert.deepEqual(
        givableGroups(0, 1).map((g) => g.id),
        [1, 2, 3, 5, 7, 8, 9, 10],
    );
});

void test("a ban's or mute's lengths: for good and past a week only from Moderator up", () => {
    assert.deepEqual(
        durations(3).map((d) => d.minutes),
        [60, 1440, 10080, 43200, -1],
    );
    assert.deepEqual(
        durations(8).map((d) => d.minutes),
        [60, 1440, 10080],
    );
});

void test("an IP ban's or mute's lengths: for good and past a day only from Admin up", () => {
    assert.deepEqual(
        ipDurations(1).map((d) => d.minutes),
        [60, 1440, 10080, 43200, -1],
    );
    assert.deepEqual(
        ipDurations(2).map((d) => d.minutes),
        [60, 1440],
    );
});

void test("a length past ten years is for good", () => {
    assert.equal(forGood(5_256_000), 5_256_000);
    assert.equal(forGood(5_256_001), -1);
    assert.equal(forGood(null), null);
});

void test("a custom length: a whole number of minutes, at least one", () => {
    assert.equal(customMinutes(" 90 "), 90);
    assert.equal(customMinutes("0"), null);
    assert.equal(customMinutes("-1"), null);
    assert.equal(customMinutes("1.5"), null);
    assert.equal(customMinutes(""), null);
});

void test("a player, or a staff rank below the viewer's, may be banned or muted", () => {
    assert.equal(maySanction(8, 10), true);
    assert.equal(maySanction(8, 9), true);
    assert.equal(maySanction(8, 8), false);
    assert.equal(maySanction(8, 7), false);
    assert.equal(maySanction(3, 8), true);
    assert.equal(maySanction(3, 2), false);
    assert.equal(maySanction(0, 10), true);
});

void test("the lists' addresses: the realm always, a name only where one is typed, online only where on", () => {
    assert.equal(charactersHref("radium", ""), "/staff/characters?realm=radium");
    assert.equal(charactersHref("radium", " Cob Stone "), "/staff/characters?realm=radium&q=Cob+Stone");
    assert.equal(charactersHref("radium", "", CHARACTERS_FIRST, false), "/staff/characters?realm=radium");
    assert.equal(
        charactersHref("radium", "cob", {by: "world", desc: false}, true),
        "/staff/characters?realm=radium&q=cob&online=1&sort=world&desc=false",
    );
    assert.equal(loginsHref("  "), "/staff/logins");
    assert.equal(loginsHref("wren"), "/staff/logins?q=wren");
});

void test("a player's address: by account or handle, the realm where one is named", () => {
    assert.equal(playerHref({account: "Cob Stone"}, null), "/staff/p/Cob%20Stone");
    assert.equal(playerHref({account: "Wren"}, "kimchi"), "/staff/p/Wren?realm=kimchi");
    assert.equal(playerHref({user: "k3v9q2xa"}, "radium"), "/staff/u/k3v9q2xa?realm=radium");
});

void test("a table's order in its address: left out while it is the table's first, else its column and way", () => {
    assert.equal(charactersHref("radium", "", CHARACTERS_FIRST), "/staff/characters?realm=radium");
    assert.equal(
        charactersHref("radium", "cob", {by: "combat", desc: true}),
        "/staff/characters?realm=radium&q=cob&sort=combat&desc=true",
    );
    assert.equal(
        charactersHref("radium", "", {by: "created", desc: false}),
        "/staff/characters?realm=radium&sort=created&desc=false",
    );
    assert.equal(loginsHref("", {by: "provider", desc: false}), "/staff/logins?sort=provider&desc=false");
    assert.equal(auditHref(NO_FILTER, {by: "world", desc: false}), "/staff/audit?sort=world&desc=false");
    assert.equal(auditHref(NO_FILTER, ACTIONS_FIRST), "/staff/audit");

    const columns = characterColumns(false);
    assert.deepEqual(readSort("?realm=radium&sort=combat&desc=false", columns, CHARACTERS_FIRST), {
        by: "combat",
        desc: false,
    });
    assert.deepEqual(
        readSort("?sort=combat", columns, CHARACTERS_FIRST),
        {by: "combat", desc: true},
        "the column's first way",
    );
    assert.deepEqual(readSort("?sort=account&desc=maybe", columns, CHARACTERS_FIRST), {by: "account", desc: false});
    assert.deepEqual(readSort("?sort=ip&desc=true", columns, CHARACTERS_FIRST), CHARACTERS_FIRST, "a column not shown");
    assert.deepEqual(readSort("", columns, CHARACTERS_FIRST), CHARACTERS_FIRST);
});

void test("an address's key orders as inet does: IPv4 first, then IPv6, each by value; text that is none is null", () => {
    const hosts = ["2001:db8::1", "10.0.0.10", "::1", "10.0.0.9", "2001:db8:0:0:0:0:0:2", "1.2.3.4"];
    assert.deepEqual(
        [...hosts].sort((a, b) => (ipKey(a) ?? "").localeCompare(ipKey(b) ?? "")),
        ["1.2.3.4", "10.0.0.9", "10.0.0.10", "::1", "2001:db8::1", "2001:db8:0:0:0:0:0:2"],
    );
    assert.equal(ipKey("2001:DB8::1"), ipKey("2001:db8:0:0:0:0:0:1"));
    for (const none of [null, "unknown", "300.1.1.1", "1::2::3", "1:2:3"])
        assert.equal(ipKey(none), null, String(none));
});

const character = (c: Partial<PlayerCharacter>): PlayerCharacter => ({
    realm: "radium",
    totalLevel: 30,
    combatLevel: 3,
    questPoints: 0,
    online: null,
    lastSeenMs: 0,
    lastWorld: null,
    x: null,
    y: null,
    lastIp: null,
    ...c,
});

const account = (name: string, c: Partial<PlayerCharacter> | null) => {
    const a: PlayerAccount = {name, createdMs: 0, creationIp: null, formerNames: [], characters: []};
    return {a, c: c == null ? null : character(c)};
};

void test("a player's accounts: by a column, a tie by name, empties last its first way; reversed the whole order", () => {
    const rows = [
        account("Cob", {combatLevel: 20, online: {world: 2, worldName: "Radium 2"}, lastSeenMs: 5}),
        account("Ash", {combatLevel: 40, lastWorld: 1, lastSeenMs: 9}),
        account("bay", null),
        account("Dew", {combatLevel: 20, lastWorld: 3, lastSeenMs: 7, lastIp: "10.0.0.9"}),
        account("Elm", {
            combatLevel: 40,
            online: {world: 1, worldName: "Radium 1"},
            lastSeenMs: 1,
            lastIp: "10.0.0.10",
        }),
    ];
    const names = (sort: Parameters<typeof sortAccounts>[1]) => sortAccounts(rows, sort).map((r) => r.a.name);
    assert.deepEqual(names(ACCOUNTS_FIRST), ["Ash", "bay", "Cob", "Dew", "Elm"], "names without case");
    assert.deepEqual(
        names({by: "combat", desc: true}),
        ["Elm", "Ash", "Dew", "Cob", "bay"],
        "a tie's names the same way",
    );
    assert.deepEqual(names({by: "combat", desc: false}), ["bay", "Cob", "Dew", "Ash", "Elm"]);
    assert.deepEqual(
        names({by: "world", desc: false}),
        ["Elm", "Cob", "Ash", "Dew", "bay"],
        "online, then last world, then none",
    );
    assert.deepEqual(names({by: "world", desc: true}), ["bay", "Dew", "Ash", "Cob", "Elm"]);
    assert.deepEqual(names({by: "seen", desc: true}), ["Elm", "Cob", "Ash", "Dew", "bay"], "online the latest");
    assert.deepEqual(names({by: "ip", desc: false}), ["Dew", "Elm", "Ash", "bay", "Cob"]);
});

void test("the hosts held: by address, a hidden one last; by end, for good the latest; a tie by the order they came in", () => {
    const rows: IpHeld[] = [
        {host: "10.0.0.10", until: 5},
        {host: null, until: -1},
        {host: "10.0.0.9", until: 5},
        {host: "::1", until: 9},
    ];
    const hosts = (sort: Parameters<typeof sortHeld>[1]) => sortHeld(rows, sort).map((r) => r.host);
    assert.deepEqual(hosts(HELD_FIRST), ["10.0.0.9", "10.0.0.10", "::1", null]);
    assert.deepEqual(hosts({by: "ip", desc: true}), [null, "::1", "10.0.0.10", "10.0.0.9"]);
    assert.deepEqual(hosts({by: "until", desc: true}), [null, "::1", "10.0.0.9", "10.0.0.10"]);
    assert.deepEqual(hosts({by: "until", desc: false}), ["10.0.0.10", "10.0.0.9", "::1", null]);
});

void test("a character's saved tables: quests done first by stage, a cache's numbers as numbers, kills the most first", () => {
    const quests = [
        {name: "Imp Catcher", questPoints: 1, stage: 0},
        {name: "Cook's Assistant", questPoints: 1, stage: -1},
        {name: "Dragon Slayer", questPoints: 2, stage: 3},
    ];
    assert.deepEqual(
        sortQuests(quests, {by: "quest", desc: false}).map((q) => q.name),
        ["Cook's Assistant", "Dragon Slayer", "Imp Catcher"],
    );
    assert.deepEqual(
        sortQuests(quests, {by: "stage", desc: true}).map((q) => q.name),
        ["Cook's Assistant", "Dragon Slayer", "Imp Catcher"],
    );
    const cache = [
        {key: "b", type: "int", value: "10"},
        {key: "a", type: "int", value: "9"},
        {key: "c", type: "string", value: "x"},
    ];
    assert.deepEqual(
        sortCache(cache, {by: "value", desc: false}).map((c) => c.key),
        ["a", "b", "c"],
    );
    const names = new Map([
        [1, "Rat"],
        [2, "Goblin"],
    ]);
    const name = (npc: number) => names.get(npc) ?? "";
    assert.deepEqual(
        sortKills(
            [
                {npc: 1, count: 5},
                {npc: 2, count: 9},
            ],
            {by: "kills", desc: true},
            name,
        ).map((k) => k.npc),
        [2, 1],
    );
    assert.deepEqual(
        sortKills(
            [
                {npc: 1, count: 5},
                {npc: 2, count: 9},
            ],
            {by: "npc", desc: false},
            name,
        ).map((k) => k.npc),
        [2, 1],
    );
});

void test("an offline character's map names its tile, offline, and the look its ghost is drawn with where known", () => {
    const at = {x: 120, z: 648};
    const look = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";
    const q = new URLSearchParams(offlineHref(2, "Near", at, look).split("?")[1]);
    assert.deepEqual(
        [q.get("world"), q.get("player"), q.get("x"), q.get("z"), q.get("offline")],
        ["2", "Near", "120", "648", "1"],
    );
    assert.equal(q.get("look"), look);
    assert.equal(new URLSearchParams(offlineHref(2, "Near", at, null).split("?")[1]).has("look"), false);
});
