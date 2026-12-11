import assert from "node:assert/strict";
import {test} from "node:test";
import type {PartyMember} from "../own/client.ts";
import type {StockAssets} from "./assets.ts";
import {StockGui} from "./gui.ts";
import {emptyModel, type Command, type GuiModel} from "./model.ts";
import {type Sprite, Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 765;
const H = 503;
/** The interface's corner on a 765 × 503 game: ((765 - 408) / 2, (491 - 221) / 2). */
const X = 178;
const Y = 135;
/** The party window's Party button: ((765 - 175) / 20 + 20, 491 - 310), 75 × 15. */
const BUTTON = {x: 29 + 20 + 30, y: 181 + 7};

function member(name: string, rank = 0): PartyMember {
    return {
        name,
        rank,
        online: 1,
        curHp: 10,
        maxHp: 10,
        level: 3,
        skull: 0,
        damaged: 0,
        total: 2,
        inCombat: 0,
        shareLoot: 0,
        shareExp: 0,
        expShared: "0",
    };
}

/** A crown of one colour for the leader's mark in the party window. */
const CROWN: Sprite = {
    width: 7,
    height: 7,
    requiresShift: false,
    xShift: 0,
    yShift: 0,
    boxWidth: 7,
    boxHeight: 7,
    pixels: new Int32Array(49).fill(0xffd700),
};

function assets(): StockAssets {
    const a = stockAssets();
    return {...a, gui: (location) => (location === "crowns:1" ? CROWN : a.gui(location))};
}

function model(over: Partial<GuiModel> = {}): GuiModel {
    return {...emptyModel(() => null), self: "Wren", ...over};
}

/** In a party of two led by Leader, as Wren sees it. */
function inParty(over: Partial<GuiModel> = {}): GuiModel {
    return model({
        party: true,
        partyMembers: [member("Leader", 1), member("Wren")],
        partyCount: 2,
        partyAllowed: [true, true],
        partySettings: [1, 1, 1],
        ...over,
    });
}

function playing(): StockGui {
    const gui = new StockGui();
    gui.playing = true;
    return gui;
}

/** One frame with the pointer at `x`, `y`, the button held and `click`; the commands it sent. */
function frame(gui: StockGui, m: GuiModel, x: number, y: number, click = 0): Command[] {
    const sent: Command[] = [];
    gui.pointer.x = x;
    gui.pointer.y = y;
    gui.pointer.down = click;
    gui.click = click;
    gui.draw(new Surface(W, H, stockAssets().fonts), assets(), m, {command: (c) => sent.push(c), num: String});
    return sent;
}

function keys(gui: StockGui, m: GuiModel, ...typed: string[]): Command[] {
    const sent: Command[] = [];
    const s = new Surface(W, H, stockAssets().fonts);
    for (const k of typed) gui.typePlaying(k, s, assets(), m, {command: (c) => sent.push(c), num: String});
    return sent;
}

void test("a party flow: the invitation accepted, the party's setup opened from its window, and left", () => {
    const gui = playing();
    const invited = model({partyInvitation: {by: "Leader", party: "", count: 1}});
    frame(gui, invited, 0, 0);
    assert.equal(gui.partySetup.visible, true, "an invitation opens the box");
    assert.equal(gui.partySetup.activeInterface, 2);
    assert.equal(gui.wantsPointer(W, 10, 10, invited, H), true, "which takes the pointer from the world");
    assert.deepEqual(frame(gui, invited, X + 55 + 71, Y + 110 + 14, 1), [{kind: "party_accept"}], "Accept");
    assert.equal(gui.partySetup.visible, false);

    // Invite Player, where a member may invite, lies over Party Options and takes its click first (:301-326).
    const joined = inParty({partyInvitation: invited.partyInvitation, partyAllowed: [true, false]});
    frame(gui, joined, 0, 0);
    assert.equal(gui.partySetup.visible, false, "the same invitation does not open it again");
    frame(gui, joined, BUTTON.x, BUTTON.y, 1);
    assert.equal(gui.partySetup.visible, true, "the window's Party button opens the setup");
    assert.equal(gui.partySetup.activePanel, 2, "on the members' list, as Wren does not lead");
    frame(gui, joined, X + 280 + 62, Y + 18 + 11, 1);
    assert.equal(gui.partySetup.activePanel, 4, "Party Options");
    assert.deepEqual(frame(gui, joined, X + 235 + 73, Y + 54 + 14, 1), [{kind: "chat", text: "::leaveparty"}]);
    assert.equal(gui.partySetup.visible, false, "Leave Party closes it");
});

void test("the invitation's Decline declines, and Ignore for 2.5 min ignores the inviter for a while then declines", () => {
    const gui = playing();
    const invited = model({partyInvitation: {by: "Leader", party: "Pals", count: 1}});
    frame(gui, invited, 0, 0);
    assert.deepEqual(frame(gui, invited, X + 211 + 71, Y + 110 + 14, 1), [{kind: "party_decline"}]);
    const again = model({partyInvitation: {by: "Leader", party: "Pals", count: 2}});
    frame(gui, again, 0, 0);
    assert.equal(gui.partySetup.visible, true, "the next invitation opens it again");
    assert.deepEqual(frame(gui, again, X + 133 + 71, Y + 40 + 14, 1), [
        {kind: "ignore_delayed", name: "Leader"},
        {kind: "party_decline"},
    ]);
    const friend = model({
        partyInvitation: {by: "Leader", party: "", count: 3},
        friends: [{name: "Leader", online: true, world: null}],
    });
    frame(gui, friend, 0, 0);
    assert.deepEqual(
        frame(gui, friend, X + 133 + 71, Y + 40 + 14, 1),
        [{kind: "party_decline"}],
        "a friend not ignored",
    );
});

void test("out of a party the setup asks for a name and a tag, typed with Tab between them, and Submit makes it", () => {
    const gui = playing();
    // A party window shows only in a party: the setup opens here as the button opens it (Party.java:114-119).
    const m = model();
    gui.partySetup.open(m);
    frame(gui, m, 0, 0);
    assert.equal(gui.partySetup.focus, 2, "the name's box has the focus");
    assert.deepEqual(keys(gui, m, "R", "a", "i", "d", "e", "r", "s", "Tab", "R", "D", "X", "Y", "Z", "!"), []);
    assert.equal(gui.partySetup.nameField.text, "Raiders");
    assert.equal(gui.partySetup.tagField.text, "RDXYZ", "five at most");
    assert.deepEqual(frame(gui, m, X + 132 + 71, Y + 196 + 14, 1), [
        {kind: "party_create", name: "Raiders", tag: "RDXYZ"},
    ]);
    assert.equal(gui.partySetup.nameField.text, "", "cleared once sent");
    assert.equal(gui.partySetup.visible, true, "the setup stays open");
    assert.deepEqual(frame(gui, m, X + 3 + 62, Y + 18 + 11, 1), [{kind: "party_search"}], "Party Search");
    assert.equal(gui.partySetup.activePanel, 3);
    frame(gui, model({partiesFound: [{id: 4, members: 2, canJoin: 0, points: 10, rank: 1}]}), 0, 0);
    assert.deepEqual(frame(gui, m, X + 4 + 200, Y + 96 + 10, 1), [], "nothing found to choose");
    frame(gui, m, X + 204, Y + 236 + 12, 1);
    assert.equal(gui.partySetup.visible, false, "the footer closes it");
});

void test("the leader's setup: Share Loot, Invite to Party's prompt, and a setting chosen from its right-click menu", () => {
    const gui = playing();
    const m = inParty({partyLeader: true, partyMembers: [member("Wren", 1), member("Leader")]});
    frame(gui, m, BUTTON.x, BUTTON.y, 1);
    assert.equal(gui.partySetup.activePanel, 1, "the setup, for its leader");
    assert.deepEqual(frame(gui, m, X + 9 + 92, Y + 59 + 16, 1), [{kind: "chat", text: "::shareloot"}]);
    assert.deepEqual(frame(gui, m, X + 235 + 73, Y + 54 + 14, 1), [], "Invite to Party asks for the name");
    assert.equal(gui.prompts.prompt?.kind, "amount");
    assert.deepEqual(keys(gui, m, "Z", "e", "z", "Enter"), [{kind: "party_invite_name", name: "Zez"}]);
    // Who can kick: the right button opens its menu at the pointer less half the interface's x, 7 up.
    const at = {x: X + 9 + 92, y: Y + 96 + 16};
    assert.deepEqual(frame(gui, m, at.x, at.y, 2), []);
    const menu = {x: at.x - X / 2, y: at.y - 7};
    // The title's line, then Anyone, Owner, General+, 15 apart.
    assert.deepEqual(frame(gui, m, menu.x + 10, menu.y + 12 + 15 * 3 + 2, 1), [
        {kind: "party_setting", setting: 0, state: 2},
    ]);
});

void test("a member chosen on the list is kicked once its prompt is confirmed, and ranked from the leader's menu", () => {
    const gui = playing();
    const m = inParty({partyLeader: true, partyMembers: [member("Wren", 1), member("Leader")]});
    frame(gui, m, BUTTON.x, BUTTON.y, 1);
    frame(gui, m, X + 3 + 62, Y + 18 + 11, 1);
    assert.equal(gui.partySetup.activePanel, 2, "Partymates");
    assert.deepEqual(frame(gui, m, X + 100, Y + 82 + 21 + 5, 1), [], "the second row chosen");
    assert.equal(gui.partySetup.selectedMate, 1);
    frame(gui, m, X + 4 + 250 + 65, Y + 194 + 14, 1);
    assert.equal(gui.prompts.prompt?.kind, "amount", "Kick user asks first");
    assert.deepEqual(keys(gui, m, "y", "Enter"), [{kind: "party_kick", name: "Leader"}]);
    const at = {x: X + 25 + 65, y: Y + 195 + 13};
    frame(gui, m, at.x, at.y, 2);
    const menu = {x: at.x - 10, y: at.y - 7};
    assert.deepEqual(
        frame(gui, m, menu.x + 10, menu.y + 12 + 15 * 2 + 2, 1),
        [{kind: "party_rank", name: "Leader", rank: 2}],
        "General",
    );
    frame(gui, m, at.x, at.y, 2);
    assert.deepEqual(frame(gui, m, menu.x + 10, menu.y + 12 + 15 * 3 + 2, 1), [], "Delegate leadership asks first");
    assert.deepEqual(keys(gui, m, "y", "Enter"), [{kind: "party_rank", name: "Leader", rank: 1}]);
});
