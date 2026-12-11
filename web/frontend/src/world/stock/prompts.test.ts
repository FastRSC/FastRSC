import assert from "node:assert/strict";
import {test} from "node:test";
import {AMOUNT_X, emptyModel, type Command, type GuiModel} from "./model.ts";
import {addToList, amountOf, Prompts, typed, withAmount} from "./prompts.ts";
import type {Frame} from "./screen.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 512;
const H = 346;

function model(over: Partial<GuiModel> = {}): GuiModel {
    return {
        ...emptyModel(() => null),
        inventory: [
            {id: 10, amount: 500, noted: false, wielded: false},
            {id: 20, amount: 1, noted: false, wielded: false},
            {id: 20, amount: 1, noted: false, wielded: false},
        ],
        bank: {items: [{id: 10, amount: 1000}], memory: false},
        ...over,
    };
}

function frameOf(m: GuiModel, x: number, y: number, click: number, sent: Command[]): Frame {
    return {
        s: new Surface(W, H, stockAssets().fonts),
        a: stockAssets(),
        model: m,
        host: {command: (c) => sent.push(c), num: String},
        pointer: {x, y, down: 0},
        click,
        menu: () => undefined,
    };
}

function typeAll(p: Prompts, text: string, m: GuiModel, sent: Command[]): void {
    for (const k of text) p.key(k, m, (c) => sent.push(c));
}

void test("a key types a character of the client's filter, up to the limit; Backspace takes one off", () => {
    assert.equal(typed("ab", "c", 20), "abc");
    assert.equal(typed("ab", "Backspace", 20), "a");
    assert.equal(typed("ab", "é", 20), "ab", "not in the filter");
    assert.equal(typed("ab", "Shift", 20), "ab");
    assert.equal(typed("abc", "d", 3), "abc");
    assert.equal(typed("", "£", 20), "£");
});

void test("the amount reads as the client reads it", () => {
    assert.equal(amountOf("25", 2147483647), 25);
    assert.equal(amountOf(" 7 ", 2147483647), 7);
    assert.equal(amountOf("", 2147483647), null);
    assert.equal(amountOf("99999999999", 2147483647), 2147483647, "its last ten digits, capped");
    assert.equal(amountOf("123456789012", 2147483647), 2147483647);
    assert.equal(amountOf("70000", 65535), 65535);
});

void test("the bank's amounts stop at what it holds, a deposit's at what the inventory holds", () => {
    const m = model();
    const take = withAmount({kind: "bank_withdraw", id: 10, amount: AMOUNT_X, noted: false}, "5000", m);
    assert.deepEqual(take, {kind: "bank_withdraw", id: 10, amount: 1000, noted: false});
    const put = withAmount({kind: "bank_deposit", id: 20, amount: AMOUNT_X, uncert: false}, "9", m);
    assert.deepEqual(put, {kind: "bank_deposit", id: 20, amount: 2, uncert: false});
    assert.deepEqual(withAmount({kind: "shop_buy", id: 1, amount: AMOUNT_X}, "100000", m), {
        kind: "shop_buy",
        id: 1,
        amount: 65535,
    });
    assert.deepEqual(withAmount({kind: "inv_drop_x", slot: 0, amount: AMOUNT_X}, "30", m), {
        kind: "inv_drop_x",
        slot: 0,
        amount: 30,
    });
});

void test("an X amount opens the prompt; typing digits and Enter sends the command with them", () => {
    const p = new Prompts();
    const m = model();
    const sent: Command[] = [];
    const f = frameOf(m, 0, 0, 0, sent);
    assert.equal(p.open({kind: "inv_drop", slot: 0}, f), false);
    assert.equal(p.open({kind: "inv_drop_x", slot: 0, amount: 5}, f), false, "a fixed amount is sent");
    assert.equal(p.open({kind: "inv_drop_x", slot: 0, amount: AMOUNT_X}, f), true);
    assert.deepEqual(p.prompt?.kind === "amount" ? p.prompt.lines : null, [
        "Enter number of items to drop and press enter",
    ]);
    typeAll(p, "1a2", m, sent);
    assert.equal(p.input, "12", "digits only");
    p.key("Enter", m, (c) => sent.push(c));
    assert.deepEqual(sent, [{kind: "inv_drop_x", slot: 0, amount: 12}]);
    assert.equal(p.prompt, null);
});

void test("Enter on an empty amount does nothing, except the bank's, which closes unsent", () => {
    const p = new Prompts();
    const m = model();
    const sent: Command[] = [];
    const f = frameOf(m, 0, 0, 0, sent);
    p.open({kind: "trade_offer", slot: 0, amount: AMOUNT_X}, f);
    p.key("Enter", m, (c) => sent.push(c));
    assert.notEqual(p.prompt, null);
    p.open({kind: "bank_withdraw", id: 10, amount: AMOUNT_X, noted: false}, f);
    p.key("Enter", m, (c) => sent.push(c));
    assert.equal(p.prompt, null);
    assert.deepEqual(sent, []);
});

void test("the prompt's withdrawal is remembered for the custom bank's menu", () => {
    const p = new Prompts();
    const m = model();
    const sent: Command[] = [];
    p.open({kind: "bank_withdraw", id: 10, amount: AMOUNT_X, noted: false}, frameOf(m, 0, 0, 0, sent));
    typeAll(p, "37", m, sent);
    p.key("Enter", m, (c) => sent.push(c));
    assert.equal(p.lastXAmount, 37);
    assert.deepEqual(sent, [{kind: "bank_withdraw", id: 10, amount: 37, noted: false}]);
});

void test("the amount box: centred, OK sends, Cancel and a click outside close it", () => {
    const m = model();
    const open = (): Prompts => {
        const p = new Prompts();
        p.open({kind: "shop_sell", id: 10, amount: AMOUNT_X}, frameOf(m, 0, 0, 0, []));
        p.input = "4";
        return p;
    };
    const p = open();
    const box = p.prompt?.kind === "amount" ? p.prompt : null;
    assert.ok(box !== null);
    assert.equal(box.width, 400);
    const s = new Surface(W, H, stockAssets().fonts);
    assert.equal(box.height, 15 + (s.fontHeight(1) + 2) * 2 + s.fontHeight(4));
    const xr = (W - box.width) / 2;
    const yr = Math.trunc((H - box.height) / 2);
    const okY = s.fontHeight(1) + 8 + yr + s.fontHeight(4) + 2 + (s.fontHeight(1) + 2);
    const at = (prompt: Prompts, x: number, y: number, click: number): Command[] => {
        const sent: Command[] = [];
        prompt.drawAmount(frameOf(m, x, y, click, sent));
        return sent;
    };
    assert.deepEqual(at(p, xr + 180, okY - 3, 2), [{kind: "shop_sell", id: 10, amount: 4}], "either button");
    assert.equal(p.prompt, null);
    const cancel = open();
    assert.deepEqual(at(cancel, xr + 220, okY - 3, 1), []);
    assert.equal(cancel.prompt, null);
    const inside = open();
    at(inside, xr + 20, yr + 10, 1);
    assert.notEqual(inside.prompt, null, "a click in the box elsewhere");
    at(inside, 5, 5, 2);
    assert.notEqual(inside.prompt, null, "a right click outside");
    at(inside, 5, 5, 1);
    assert.equal(inside.prompt, null);
});

void test("leaving the tutorial or the black hole asks in the amount box, its text unseen; OK or a typed Enter sends it", () => {
    const m = model();
    const s = new Surface(W, H, stockAssets().fonts);
    for (const kind of ["skip_tutorial", "exit_black_hole"] as const) {
        const p = new Prompts();
        assert.ok(p.open({kind, confirmed: false}, frameOf(m, 0, 0, 0, [])));
        const box = p.prompt?.kind === "amount" ? p.prompt : null;
        assert.ok(box !== null);
        assert.deepEqual(
            box.lines,
            kind === "skip_tutorial"
                ? ["Are you sure you wish to skip the tutorial", "and teleport to Lumbridge?"]
                : ["Are you sure you wish to exit the black hole", "and return to the Dwarven Mines?"],
        );
        assert.equal(box.focused, false);
        const sent: Command[] = [];
        typeAll(p, "ok1", m, sent);
        assert.equal(p.input, kind === "skip_tutorial" ? "ok1" : "1", "the black hole's takes digits alone");
        const typedFrame = frameOf(m, 0, 0, 0, []);
        p.drawAmount(typedFrame);
        const input = p.input;
        p.input = "";
        const emptyFrame = frameOf(m, 0, 0, 0, []);
        p.drawAmount(emptyFrame);
        p.input = input;
        assert.deepEqual(typedFrame.s.pixels, emptyFrame.s.pixels, "the text typed is not drawn");
        p.key("Enter", m, (c) => sent.push(c));
        assert.deepEqual(sent, [{kind, confirmed: true}]);
        assert.equal(p.prompt, null);
        // OK with nothing typed.
        p.open({kind, confirmed: false}, frameOf(m, 0, 0, 0, []));
        const xr = (W - box.width) / 2;
        const yr = Math.trunc((H - box.height) / 2);
        const okY = s.fontHeight(1) + 8 + yr + s.fontHeight(4) + 2 + 2 * (s.fontHeight(1) + 2);
        const ok: Command[] = [];
        p.drawAmount(frameOf(m, xr + 180, okY - 3, 1, ok));
        assert.deepEqual(ok, [{kind, confirmed: true}]);
        // Enter with nothing typed leaves it open.
        p.open({kind, confirmed: false}, frameOf(m, 0, 0, 0, []));
        const none: Command[] = [];
        p.key("Enter", m, (c) => none.push(c));
        assert.deepEqual(none, []);
        assert.notEqual(p.prompt, null);
    }
    assert.ok(
        !new Prompts().open({kind: "skip_tutorial", confirmed: true}, frameOf(m, 0, 0, 0, [])),
        "once confirmed, sent",
    );
});

void test("the friend box sends the name typed; Escape closes it", () => {
    const p = new Prompts();
    const m = model({self: "Me Myself"});
    const sent: Command[] = [];
    const f = frameOf(m, 0, 0, 0, sent);
    assert.equal(p.open({kind: "friend_add"}, f), true);
    p.key("Enter", m, (c) => sent.push(c));
    assert.notEqual(p.prompt, null, "nothing typed");
    typeAll(p, "Zezima ", m, sent);
    p.key("Enter", m, (c) => sent.push(c));
    assert.deepEqual(sent, [{kind: "friend_add_name", name: "Zezima"}]);
    p.open({kind: "ignore_add"}, f);
    typeAll(p, "x", m, sent);
    p.key("Escape", m, (c) => sent.push(c));
    assert.equal(p.prompt, null);
    assert.equal(sent.length, 1);
});

void test("the friend and ignore boxes skip the character's own name, and wait for the client to know it", () => {
    const p = new Prompts();
    const sent: Command[] = [];
    const unknown = model();
    p.open({kind: "friend_add"}, frameOf(unknown, 0, 0, 0, sent));
    typeAll(p, "Zezima", unknown, sent);
    p.key("Enter", unknown, (c) => sent.push(c));
    assert.equal(p.prompt?.kind, "friend", "no name of its own yet: the box stays");
    const known = model({self: "Me Myself"});
    for (const kind of ["friend_add", "ignore_add"] as const) {
        p.open({kind}, frameOf(known, 0, 0, 0, sent));
        typeAll(p, " me_myself", known, sent);
        p.key("Enter", known, (c) => sent.push(c));
        assert.equal(p.prompt, null);
    }
    assert.deepEqual(sent, [], "its own name, by its key");
});

void test("a name for a list is refused as addFriend and addIgnore refuse it, by a name or a former one", () => {
    const m = model({
        self: "Me",
        friends: [{name: "Bob", online: true, world: 1, formerName: "Robert"}],
        ignores: [{name: "Spammer", formerName: "Spam"}],
    });
    assert.deepEqual(addToList("friend", "Alice", m), {kind: "friend_add_name", name: "Alice"});
    assert.equal(addToList("friend", "bob", m), "bob is already on your friend list.");
    assert.equal(addToList("friend", "Spammer", m), "Please remove Spammer from your ignore list first.");
    assert.equal(addToList("friend", "ME", m), "You can't add yourself to your own friend list.");
    assert.deepEqual(addToList("ignore", "Alice", m), {kind: "ignore_add_name", name: "Alice"});
    assert.equal(addToList("ignore", "spammer", m), "spammer is already on your ignore list");
    assert.equal(addToList("ignore", "Bob", m), "Please remove Bob from your friends list first");
    assert.equal(addToList("ignore", "me", m), "You can't add yourself to your ignore list");
    assert.equal(addToList("friend", "robert", m), "robert is already on your friend list.", "a former name");
    assert.equal(addToList("friend", "spam", m), "Please remove spam from your ignore list first.");
    assert.equal(addToList("ignore", "Spam", m), "Spam is already on your ignore list");
    assert.equal(addToList("ignore", "Robert", m), "Please remove Robert from your friends list first");
    assert.equal(addToList("friend", "  ", m), null, "no key");
    const full = {...m, friends: Array.from({length: 200}, (_, i) => ({name: `f${i}`, online: false, world: null}))};
    assert.equal(addToList("friend", "Alice", full), "Friend list is full");
    const ignores = Array.from({length: 100}, (_, i) => ({name: `i${i}`}));
    assert.equal(addToList("ignore", "Alice", {...m, ignores}), "Ignore list full");
});

void test("a friend's line opens the message box, which sends the message to them", () => {
    const p = new Prompts();
    const m = model();
    const sent: Command[] = [];
    p.open({kind: "message", name: "Global$"}, frameOf(m, 0, 0, 0, sent));
    typeAll(p, "hello all", m, sent);
    p.key("Enter", m, (c) => sent.push(c));
    assert.deepEqual(sent, [{kind: "private_message", name: "Global$", text: "hello all"}]);
    assert.equal(p.prompt, null);
});

void test("any click closes a social box", () => {
    const p = new Prompts();
    const m = model();
    p.open({kind: "friend_add"}, frameOf(m, 0, 0, 0, []));
    p.drawSocial(frameOf(m, 10, 10, 0, []), false);
    assert.notEqual(p.prompt, null);
    p.drawSocial(frameOf(m, W / 2, H / 2, 2, []), false);
    assert.equal(p.prompt, null);
});
