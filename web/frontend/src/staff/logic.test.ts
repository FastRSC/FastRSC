import assert from "node:assert/strict";
import {test} from "node:test";
import {
    auditHref,
    charactersHref,
    customMinutes,
    dayMs,
    detailText,
    durations,
    forGood,
    ipDurations,
    givableGroups,
    loginsHref,
    maySanction,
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
    const f = {issuer: "Kestrel", account: "", action: "staff_read", from: "2026-11-30", to: ""};
    assert.equal(auditHref(f), "/staff/audit?issuer=Kestrel&action=staff_read&from=2026-11-30");
    assert.deepEqual(readAudit("?issuer=Kestrel&action=staff_read&from=2026-11-30"), f);
    assert.deepEqual(readAudit("?from=yesterday&x=1"), NO_FILTER);
    assert.equal(auditHref(NO_FILTER), "/staff/audit");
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

void test("the lists' addresses: the realm always, a name only where one is typed", () => {
    assert.equal(charactersHref("radium", ""), "/staff/characters?realm=radium");
    assert.equal(charactersHref("radium", " Cob Stone "), "/staff/characters?realm=radium&q=Cob+Stone");
    assert.equal(loginsHref("  "), "/staff/logins");
    assert.equal(loginsHref("wren"), "/staff/logins?q=wren");
});

void test("a player's address: by account or handle, the realm where one is named", () => {
    assert.equal(playerHref({account: "Cob Stone"}, null), "/staff/p/Cob%20Stone");
    assert.equal(playerHref({account: "Wren"}, "kimchi"), "/staff/p/Wren?realm=kimchi");
    assert.equal(playerHref({user: "k3v9q2xa"}, "radium"), "/staff/u/k3v9q2xa?realm=radium");
});
