import assert from "node:assert/strict";
import {test} from "node:test";
import type {Command} from "./model.ts";
import {muteRank, ReportAbuse, reportTypeAt} from "./reportAbuse.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 512;
const H = 346;

void test("the mute line by group: none for a player, Suggest mute for a player moderator, Mute player for staff", () => {
    assert.equal(muteRank(10), 0, "a player");
    assert.equal(muteRank(null), 0, "unknown, as a player");
    assert.equal(muteRank(8), 1, "a player moderator");
    assert.equal(muteRank(9), 1, "a tester");
    assert.equal(muteRank(7), 1, "an event host");
    assert.equal(muteRank(3), 2, "a moderator");
    assert.equal(muteRank(0), 2, "the owner");
});

void test("the rules' options by place: three columns of 6, 5 and 3, the first row 30 high", () => {
    assert.equal(reportTypeAt(40, 150).type, 1);
    assert.equal(reportTypeAt(40, 170).type, 1, "the first row's second line");
    assert.equal(reportTypeAt(40, 180).type, 2);
    assert.equal(reportTypeAt(200, 245).type, 11, "the respect column's last");
    assert.equal(reportTypeAt(200, 265).type, 0, "no sixth in it");
    assert.equal(reportTypeAt(340, 205).type, 14);
    assert.equal(reportTypeAt(340, 225).type, 0);
    assert.equal(reportTypeAt(180, 150).type, 0, "between columns");
    assert.equal(reportTypeAt(40, 300).rowsEnd, 288, "below the rows the loop's y has run on");
});

function frame(r: ReportAbuse, x: number, y: number, click: number, rank = 0): {sent: Command[]; left: number} {
    const sent: Command[] = [];
    const left = r.draw(new Surface(W, H, stockAssets().fonts), x, y, click, rank, (c) => sent.push(c));
    return {sent, left};
}

void test("the name typed and Enter lead to the rules, whose option sends the report with the mute", () => {
    const r = new ReportAbuse();
    r.open("");
    for (const k of "Zezima ") r.key(k);
    r.key("Enter");
    assert.equal(r.state, 1);
    frame(r, 0, 0, 0);
    assert.equal(r.state, 2, "the name taken the next frame");
    assert.equal(r.name, "Zezima");
    assert.deepEqual(frame(r, 40, 180, 0).sent, [], "hovered");
    assert.deepEqual(frame(r, 40, 180, 1).sent, [{kind: "report_abuse", name: "Zezima", reason: 2, mute: false}]);
    assert.equal(r.state, 0);
});

void test("the name box: a staff member's mute line toggles; Cancel and a click outside close it", () => {
    const r = new ReportAbuse();
    r.open("Bob");
    assert.equal(r.input, "Bob", "a line's menu names the player");
    const fh1 = new Surface(W, H, stockAssets().fonts).fontHeight(1);
    const fh4 = new Surface(W, H, stockAssets().fonts).fontHeight(4);
    const height = 5 + fh1 + 70;
    const y = Math.trunc((H - 12 - height) / 2);
    const muteY = fh1 + fh4 + 8 + y + fh1 + 2 + 2;
    frame(r, W / 2, muteY - 2, 1, 2);
    assert.equal(r.mute, true);
    const okY = muteY + 10 + fh1;
    frame(r, W / 2 + 20, okY - 2, 1, 2);
    assert.equal(r.state, 0, "Cancel");
    r.open("");
    assert.equal(frame(r, 5, 5, 2, 0).left, 2, "a right click outside is left");
    assert.equal(r.state, 1);
    frame(r, 5, 5, 1, 0);
    assert.equal(r.state, 0);
});

void test("the rules: a click outside the box or on its cancel line closes it unsent", () => {
    const r = new ReportAbuse();
    r.open("Bob");
    r.key("Enter");
    frame(r, 0, 0, 0);
    assert.equal(r.state, 2);
    assert.deepEqual(frame(r, 250, 100, 1).sent, [], "inside, on no option");
    assert.equal(r.state, 2);
    assert.deepEqual(frame(r, 10, 10, 1).sent, []);
    assert.equal(r.state, 0);
    r.open("Bob");
    r.key("Enter");
    frame(r, 0, 0, 0);
    // Between the columns the rows' loop never runs, so the cancel line's test is at y 171.
    assert.deepEqual(frame(r, 180, 165, 1).sent, []);
    assert.equal(r.state, 0);
});
