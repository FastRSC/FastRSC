import assert from "node:assert/strict";
import {test} from "node:test";
import {CHAT, ChatBox, formatMessage, GAME, lineMenu, messageLine, PRIVATE_RECEIVE, QUEST} from "./chatBox.ts";
import {AUTHENTIC_FLAGS, type ChatMessage, type ClientOptions, type Command} from "./model.ts";
import {customOptions, OPTION_DEFAULTS} from "../own/client.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";
import {inWilderness} from "./wilderness.ts";

const W = 512;
const H = 346;

function typeAll(box: ChatBox, text: string, sent: Command[], urls: string[] = [], flags = AUTHENTIC_FLAGS): void {
    for (const k of text) box.key(k, flags, {command: (c) => sent.push(c), openUrl: (u) => urls.push(u)});
}

function enter(box: ChatBox, sent: Command[], urls: string[] = [], flags = AUTHENTIC_FLAGS): void {
    box.key("Enter", flags, {command: (c) => sent.push(c), openUrl: (u) => urls.push(u)});
}

function line(type: number, text: string, over: Partial<ChatMessage> = {}): ChatMessage {
    return {type, text, sender: null, colour: null, crown: 0, formerName: null, ...over};
}

function chat(name: string, text: string, crown = 0): ChatMessage {
    return line(CHAT, text, {sender: name, formerName: name, crown});
}

function surface(): Surface {
    const s = new Surface(W, H, stockAssets().fonts);
    s.crowns = [0, 1, 2, 3, 4].map((i) => stockAssets().gui(`crowns:${i}`));
    return s;
}

function lit(s: Surface, x0: number, y0: number, x1: number, y1: number): number {
    let n = 0;
    for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) if (s.cover[y * W + x] !== 0) n++;
    return n;
}

const pointer = (x: number, y: number, down = 0) => ({x, y, down});

void test("messages read as StringUtil.formatMessage writes them", () => {
    assert.equal(formatMessage("Hi", null, 0, "@whi@"), "@whi@Hi");
    assert.equal(formatMessage("Hi", "Bob", 4, "@yel@"), "@yel@Bob: @yel@Hi");
    assert.equal(formatMessage("Hi", "Bob", 1, "@cya@"), "@cya@Bob@cya@ tells you: Hi");
    assert.equal(formatMessage("Hi", "Global$Bob", 1, "@cya@"), "@cya@Bob@cya@ tells [everyone]: Hi");
    assert.equal(formatMessage("Hi", "Global$", 2, "@cya@"), "@cya@You tell [everyone]@cya@: Hi");
    assert.equal(formatMessage("", "Bob", 6, "@whi@"), "@whi@Bob@whi@ wishes to trade with you.");
    const m = line(QUEST, "Quest done");
    assert.equal(messageLine(m), "@whi@@whi@Quest done");
    assert.equal(messageLine({...m, colour: "@gre@"}), "@gre@@gre@Quest done");
});

void test("Enter sends the line as chat, a :: line too; repeats are kept once", () => {
    const box = new ChatBox();
    const sent: Command[] = [];
    enter(box, sent);
    assert.deepEqual(sent, [], "nothing typed");
    typeAll(box, "hello", sent);
    enter(box, sent);
    typeAll(box, "::onlinelist", sent);
    enter(box, sent);
    typeAll(box, "::ONLINELIST", sent);
    enter(box, sent);
    assert.deepEqual(sent, [
        {kind: "chat", text: "hello"},
        {kind: "chat", text: "::onlinelist"},
        {kind: "chat", text: "::ONLINELIST"},
    ]);
    assert.equal(box.text, "");
    box.key("PageUp", AUTHENTIC_FLAGS, {command: () => undefined});
    assert.equal(box.text, "::onlinelist", "the repeat was not kept");
    box.key("PageUp", AUTHENTIC_FLAGS, {command: () => undefined});
    assert.equal(box.text, "hello");
    box.key("PageUp", AUTHENTIC_FLAGS, {command: () => undefined});
    assert.equal(box.text, "hello", "the first line stays");
    box.key("PageDown", AUTHENTIC_FLAGS, {command: () => undefined});
    assert.equal(box.text, "::onlinelist");
    box.key("PageDown", AUTHENTIC_FLAGS, {command: () => undefined});
    assert.equal(box.text, "::onlinelist", "the last line stays");
});

void test("::wiki with words opens the wiki's search and sends nothing; ::overlay toggles the overlay where it can", () => {
    const box = new ChatBox();
    const sent: Command[] = [];
    const urls: string[] = [];
    typeAll(box, "::wiki dragon axe", sent);
    enter(box, sent, urls);
    typeAll(box, "::wiki", sent);
    enter(box, sent, urls);
    assert.deepEqual(urls, ["https://classic.runescape.wiki/w/Special:Search?search=dragon+axe"]);
    assert.equal(sent.length, 0);
    let overlays = 0;
    const host = {command: (c: Command) => sent.push(c), overlay: () => overlays++};
    for (const k of "::overlay") box.key(k, AUTHENTIC_FLAGS, host);
    box.key("Enter", {...AUTHENTIC_FLAGS, sideMenuToggle: true}, host);
    assert.equal(overlays, 1);
    assert.equal(sent.length, 0);
    typeAll(box, "::overlay", sent);
    enter(box, sent, urls);
    assert.deepEqual(sent, [{kind: "chat", text: "::overlay"}]);
});

void test("the line holds 80 characters", () => {
    const box = new ChatBox();
    typeAll(box, "x".repeat(90), []);
    assert.equal(box.text.length, 80);
});

void test("the tabs' row: each tab's span, the clan's only with clans, Report Abuse without", () => {
    const box = new ChatBox();
    const s = surface();
    const left = W / 2 - 256;
    const y = H - 12;
    assert.equal(box.click(s, left + 50, y - 10, AUTHENTIC_FLAGS), null, "above the row");
    assert.equal(box.click(s, left + 150, y, AUTHENTIC_FLAGS), "chat");
    assert.equal(box.tab, "chat");
    assert.equal(box.click(s, left + 250, y, AUTHENTIC_FLAGS), "quest");
    assert.equal(box.click(s, left + 350, y, AUTHENTIC_FLAGS), "private");
    assert.equal(box.click(s, left + 450, y, AUTHENTIC_FLAGS), "report");
    assert.equal(box.tab, "private");
    assert.equal(box.click(s, left + 450, y, {...AUTHENTIC_FLAGS, clans: true}), "clan");
    assert.equal(box.click(s, left + 50, y, AUTHENTIC_FLAGS), "all");
    assert.equal(box.click(s, left + 100, y, AUTHENTIC_FLAGS), null, "between two");
});

void test("the All tab shows a line that came after the box for 6 s, the ones before never", () => {
    const box = new ChatBox();
    const old = line(GAME, "Welcome");
    const fresh = line(GAME, "You get some ore");
    box.note([old], 0, null);
    box.note([old, fresh], 1000, null);
    const shown = (now: number): number => {
        const s = surface();
        box.drawLines(s, now, false);
        // Above the input line, whose baseline is at H - 18.
        return lit(s, 0, 0, W, H - 31);
    };
    assert.ok(shown(2000) > 0);
    assert.equal(box.animating(2000), true);
    assert.equal(shown(7001), 0);
    assert.equal(box.animating(7001), false);
});

void test("a line for another tab flashes that tab's label; with C_MESSAGE_TAB_SWITCH a game line goes back to All", () => {
    const box = new ChatBox();
    box.note([], 0, null);
    const s = surface();
    box.click(s, W / 2 - 256 + 150, H - 12, AUTHENTIC_FLAGS);
    box.note([line(PRIVATE_RECEIVE, "hi", {sender: "Bob"})], 100, null);
    assert.equal(box.animating(100 + 199 * 20), true);
    assert.equal(box.animating(100 + 200 * 20), false);
    const options: ClientOptions = {...customOptions([...OPTION_DEFAULTS]), messageTabSwitch: true};
    box.note([line(PRIVATE_RECEIVE, "again", {sender: "Bob"})], 5000, options);
    assert.equal(box.tab, "all", "a private line, not on Private");
    box.click(s, W / 2 - 256 + 350, H - 12, AUTHENTIC_FLAGS);
    box.note([line(PRIVATE_RECEIVE, "more", {sender: "Bob"})], 6000, options);
    assert.equal(box.tab, "private");
    box.note([line(GAME, "ore")], 7000, options);
    assert.equal(box.tab, "all");
});

void test("the Chat tab's list: its lines with their crowns, the last 20, scrolled to its end as they come", () => {
    const box = new ChatBox();
    box.note([], 0, null);
    const s = surface();
    box.click(s, W / 2 - 256 + 150, H - 12, AUTHENTIC_FLAGS);
    const up = stockAssets().gui("GUIutil:0");
    const down = stockAssets().gui("GUIutil:1");
    const lines = Array.from({length: 25}, (_, i) => chat("Bob", `line ${i}`));
    box.note(lines, 10, null);
    assert.equal(box.scrollable(), true);
    s.clear();
    box.drawList(s, pointer(-1, -1), 0, up, down);
    // The box from y H - 77, 56 high: its scrollbar at the right, 12 wide.
    assert.ok(lit(s, W - 17, H - 77, W - 5, H - 21) > 0, "the scrollbar");
    // The newest line is the last of the four it shows: the 25th, the oldest five gone.
    const lineHeight = s.fontHeight(1);
    const fits = Math.trunc(56 / lineHeight);
    const first = H - 77 + Math.trunc((lineHeight * 5) / 6) + Math.trunc((56 - lineHeight * fits) / 2);
    const lastY = first + (fits - 1) * (lineHeight - 2);
    const at = (y: number) => box.listLineAt(s, 20, y - 3);
    assert.equal(at(lastY)?.line, messageLine(lines[24]));
    assert.equal(at(first)?.line, messageLine(lines[24 - fits + 1]));
    // The wheel up scrolls it back a line, past one line doubled.
    box.wheel(s, -1);
    s.clear();
    box.drawList(s, pointer(-1, -1), 0, up, down);
    assert.equal(at(lastY)?.line, messageLine(lines[23]));
    box.wheel(s, -2);
    s.clear();
    box.drawList(s, pointer(-1, -1), 0, up, down);
    assert.equal(at(lastY)?.line, messageLine(lines[19]));
    // Not at its end, a new line leaves the scroll where it is.
    box.note([chat("Bob", "new")], 20, null);
    s.clear();
    box.drawList(s, pointer(-1, -1), 0, up, down);
    assert.equal(at(lastY)?.line, messageLine(lines[20]), "the oldest dropped under it");
    // A right click on a line answers its names.
    assert.deepEqual(box.drawList(s, pointer(20, lastY - 3), 2, up, down)?.formerName, "Bob");
});

void test("a line's crown is drawn before it, the line after it", () => {
    const rightmost = (s: Surface): number => {
        for (let x = W - 1; x >= 0; x--) if (lit(s, x, 0, x + 1, H) > 0) return x;
        return -1;
    };
    const plain = surface();
    const crowned = surface();
    plain.drawColoredString(10, 50, "@yel@Bob: hi", 1, 0xffffff);
    crowned.drawColoredString(10, 50, "@yel@Bob: hi", 1, 0xffffff, (2 << 24) | 0xffffff);
    const crown = crowned.crowns[1];
    assert.ok(crown.width > 0);
    assert.equal(rightmost(crowned), rightmost(plain) + crown.width + 5);
    assert.ok(lit(crowned, 10, 50 - crown.height, 10 + crown.width, 50) > 0, "the crown");
});

void test("a line's menu: none in the wilderness or for oneself; Message for a friend online, else add or ignore", () => {
    const c = {
        self: "Me",
        friends: [{name: "Bob", online: true, world: 1}],
        ignores: [{name: "Spam"}],
        at: {x: 120, z: 648},
    };
    const labels = (name: string) => lineMenu(name, name, c)?.map((e) => e.label) ?? null;
    assert.deepEqual(labels("bob"), ["Message", "Report abuse"]);
    assert.deepEqual(lineMenu("Bob", "@red@Bob", c)?.[0], {
        label: "Message",
        actor: "@whi@@red@Bob",
        priority: 2830,
        command: {kind: "message", name: "Bob"},
    });
    assert.deepEqual(labels("Alice"), ["Add friend", "Add ignore", "Report abuse"]);
    assert.deepEqual(labels("spam"), ["Report abuse"]);
    assert.equal(labels("me"), null);
    assert.equal(labels(""), null);
    assert.deepEqual(lineMenu("Alice", "Alice", c)?.[2].command, {kind: "report", name: "Alice"});
    const offline = {...c, friends: [{name: "Bob", online: false, world: null}]};
    assert.deepEqual(
        lineMenu("Bob", "Bob", offline)?.map((e) => e.label),
        ["Report abuse"],
    );
    assert.equal(inWilderness(220, 400), true);
    assert.equal(inWilderness(120, 648), false);
    assert.equal(lineMenu("Alice", "Alice", {...c, at: {x: 220, z: 400}}), null);
});

void test("the All tab's chat line under a click names its player", () => {
    const box = new ChatBox();
    box.note([], 0, null);
    box.note([chat("Bob", "hello"), line(GAME, "Welcome")], 10, null);
    const s = surface();
    // The newest, the game line, at the foot; the chat line above it.
    assert.equal(box.allLineAt(s, 20, H - 12 - 18 - 2, 20), null, "a game line has no menu");
    assert.deepEqual(box.allLineAt(s, 20, H - 12 - 30 - 2, 20), {sender: "Bob", formerName: "Bob"});
    assert.equal(box.allLineAt(s, 20, H - 12 - 30 - 2, 7000), null, "gone");
});
