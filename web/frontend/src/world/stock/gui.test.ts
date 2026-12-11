import assert from "node:assert/strict";
import {test} from "node:test";
import {bankValue, matches} from "./bank.ts";
import {INVENTORY_TAB, MAGIC_TAB, OPTIONS_TAB, STATS_TAB, StockGui, type GuiHost} from "./gui.ts";
import {AMOUNT_X, AUTHENTIC_FLAGS, emptyModel, type Command, type GuiModel, type ItemInfo} from "./model.ts";
import {customOptions, OPTION, OPTION_DEFAULTS} from "../own/client.ts";
import {ClientSide, encodeCommand} from "../play/encode.ts";
import {hex} from "../play/golden.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 765;
const H = 503;

const ITEMS: Record<number, ItemInfo> = {
    10: {name: "Coins", stackable: true, command: null, wearable: false, wield: false, basePrice: 1},
    1277: {name: "Bronze 2-handed Sword", stackable: false, command: null, wearable: true, wield: true, basePrice: 80},
    20: {name: "Bones", stackable: false, command: "Bury", wearable: false, wield: false, basePrice: 1},
    33: {name: "Air-Rune", stackable: true, command: null, wearable: false, wield: false, basePrice: 4},
};

function model(over: Partial<GuiModel> = {}): GuiModel {
    return {
        ...emptyModel((id) => ITEMS[id] ?? null),
        inventory: [
            {id: 10, amount: 1063, noted: false, wielded: false},
            {id: 1277, amount: 1, noted: false, wielded: true},
            {id: 20, amount: 1, noted: false, wielded: false},
        ],
        ...over,
    };
}

/** One frame with the pointer at `x`, `y` and `click` (1 left, 2 right), the commands it sent. */
function frame(gui: StockGui, m: GuiModel, x: number, y: number, click = 0): Command[] {
    const sent: Command[] = [];
    gui.pointer.x = x;
    gui.pointer.y = y;
    gui.click = click;
    gui.draw(new Surface(W, H, stockAssets().fonts), stockAssets(), m, {
        command: (c) => sent.push(c),
        num: String,
    });
    return sent;
}

/** The middle of inventory slot `i`. */
const slot = (i: number): [number, number] => [W - 248 + (i % 5) * 49 + 24, 36 + Math.trunc(i / 5) * 34 + 17];

void test("hovering a tab's icon opens its panel, and leaving the panel's box closes it", () => {
    const gui = new StockGui();
    const m = model();
    frame(gui, m, W - 20, 14);
    assert.equal(gui.showUiTab, INVENTORY_TAB);
    frame(gui, m, W - 120, 200);
    assert.equal(gui.showUiTab, INVENTORY_TAB, "inside the inventory's box");
    frame(gui, m, W - 300, 200);
    assert.equal(gui.showUiTab, 0);
    frame(gui, m, W - 20 - 66, 14);
    assert.equal(gui.showUiTab, STATS_TAB);
    frame(gui, m, W - 20 - 99, 14);
    assert.equal(gui.showUiTab, MAGIC_TAB, "another icon, the panel open");
    frame(gui, m, W - 100, 260);
    assert.equal(gui.showUiTab, 0, "below the magic panel's 240");
});

void test("in a party, the party window's button is the GUI's, and its click is taken before the panels'", () => {
    const gui = new StockGui();
    const owner = {
        name: "Owner",
        rank: 0,
        online: 1,
        curHp: 10,
        maxHp: 10,
        level: 3,
        skull: 0,
        damaged: 0,
        total: 1,
        inCombat: 0,
        shareLoot: 0,
        shareExp: 0,
        expShared: "0",
    };
    const m = model({party: true, partyMembers: [owner], partyCount: 1});
    // partyWindowAt(765, 503): (765 - 175) / 20 = 29 across, 503 - 12 - 310 = 181 down; the button 20 across in it.
    assert.equal(gui.wantsPointer(W, 29 + 20 + 30, 181 + 7, m, H), true);
    assert.equal(gui.wantsPointer(W, 29 + 20 + 30, 181 + 7, model(), H), false, "out of a party");
    frame(gui, m, W - 20, 14);
    assert.equal(gui.showUiTab, INVENTORY_TAB);
    frame(gui, m, 29 + 20 + 30, 181 + 7, 1);
    assert.equal(gui.showUiTab, 0, "the button closes the open tab");
    assert.equal(gui.partySetup.visible, true, "and opens the party's setup");
    assert.equal(gui.partySetup.activePanel, 2, "a member's list, for one who does not lead");
    assert.equal(gui.wantsPointer(W, 10, 400, m, H), true, "the setup takes the pointer everywhere");
});

void test("putting the menu down leaves the panel under it open", () => {
    const gui = new StockGui();
    frame(gui, model(), W - 20, 14);
    gui.closeMenu();
    assert.equal(gui.showUiTab, INVENTORY_TAB);
    gui.closeAll();
    assert.equal(gui.showUiTab, 0);
});

void test("the pointer is the GUI's on the bar and an open panel, and the map's elsewhere", () => {
    const gui = new StockGui();
    const m = model();
    assert.equal(gui.wantsPointer(W, W - 100, 10, m), true);
    assert.equal(gui.wantsPointer(W, W - 100, 100, m), false);
    frame(gui, m, W - 20, 14);
    assert.equal(gui.wantsPointer(W, 10, 400, m), true, "an open panel closes as the pointer leaves");
    assert.equal(gui.wantsPointer(W, 10, 400, model({bank: {items: [], memory: true}})), true);
});

void test("a left click on an item takes its top option, by the client's priorities", () => {
    const gui = new StockGui();
    const m = model();
    frame(gui, m, W - 20, 14);
    assert.deepEqual(frame(gui, m, ...slot(1), 1), [{kind: "inv_unequip", slot: 1}]);
    assert.deepEqual(frame(gui, m, ...slot(2), 1), [{kind: "inv_command", slot: 2, command: 0}]);
    assert.deepEqual(frame(gui, m, ...slot(0), 1), [{kind: "inv_use", slot: 0}]);
});

void test("a right click opens the menu, whose line chosen sends its option", () => {
    const gui = new StockGui();
    const m = model();
    frame(gui, m, W - 20, 14);
    const [x, y] = slot(0);
    assert.deepEqual(frame(gui, m, x, y, 2), []);
    assert.equal(gui.anythingOpen(), true);
    // "Choose option", then Use, Drop, Examine, a line each of font 1's height and one.
    assert.deepEqual(frame(gui, m, x, y - 7 + 2 * 15 + 3, 1), [{kind: "inv_drop", slot: 0}]);
});

void test("a duel menu's entry that the client sends nothing for closes the menu and sends nothing", () => {
    const gui = new StockGui();
    const duel = {
        stage: "offer" as const,
        withName: "Zezima",
        theirs: [],
        mine: [],
        rules: [false, false, false, false],
        accepted: false,
        otherAccepted: false,
    };
    const worn = (inventory: GuiModel["inventory"]): GuiModel =>
        model({
            flags: {...emptyModel(() => null).flags, equipmentTab: true},
            equipment: new Map([[4, {id: 1277, amount: 1}]]),
            inventory,
            duel,
        });
    // The duel's equipment toggle, then the first worn item, at the dialog's place on this screen (148, 114).
    frame(gui, worn([]), 148 + 360, 114 + 245, 1);
    const [x, y] = [148 + 217 + 24, 114 + 31 + 16];
    assert.deepEqual(frame(gui, worn([]), x, y, 2), []);
    assert.deepEqual(frame(gui, worn([]), x, y, 1), [], "no unworn copy held");
    assert.equal(gui.menuBox(new Surface(W, H, stockAssets().fonts)), null);
    const copy = [{id: 1277, amount: 1, noted: false, wielded: false}];
    frame(gui, worn(copy), x, y, 2);
    assert.deepEqual(frame(gui, worn(copy), x, y, 1), [{kind: "duel_offer_equipment", index: 0, amount: 1}]);
});

void test("the bank's search matches every word in an item's name, and its value sums base prices", () => {
    assert.equal(matches(ITEMS[33], "rune"), true);
    assert.equal(matches(ITEMS[33], "air  RUNE"), true);
    assert.equal(matches(ITEMS[33], "fire rune"), false);
    assert.equal(matches(ITEMS[10], ""), true);
    assert.equal(
        bankValue(model(), [
            {id: 10, amount: 500},
            {id: 33, amount: 25},
            {id: 999, amount: 3},
        ]),
        600,
    );
});

/** A host that keeps what it is sent, and the chat tabs chosen. */
function keeping(): {host: GuiHost; sent: Command[]; tabs: string[]} {
    const sent: Command[] = [];
    const tabs: string[] = [];
    return {host: {command: (c) => sent.push(c), num: String, chatTab: (t) => tabs.push(t)}, sent, tabs};
}

void test("playing, Drop X asks for the amount first and drops what is typed", () => {
    const gui = new StockGui();
    gui.playing = true;
    const m = model({flags: {...AUTHENTIC_FLAGS, dropX: true}});
    frame(gui, m, W - 20, 14);
    const [x, y] = slot(0);
    frame(gui, m, x, y, 2);
    // Use, Drop, Drop X: the third line.
    assert.deepEqual(frame(gui, m, x, y - 7 + 3 * 15 + 3, 1), [], "the prompt in the command's place");
    assert.equal(gui.prompts.prompt?.kind, "amount");
    const {host, sent} = keeping();
    const s = new Surface(W, H, stockAssets().fonts);
    for (const k of ["2", "0", "Enter"]) assert.equal(gui.typePlaying(k, s, stockAssets(), m, host), true);
    assert.deepEqual(sent, [{kind: "inv_drop_x", slot: 0, amount: 20}]);
});

void test("watching, an X amount is passed on as it is", () => {
    const gui = new StockGui();
    const m = model({flags: {...AUTHENTIC_FLAGS, dropX: true}});
    frame(gui, m, W - 20, 14);
    const [x, y] = slot(0);
    frame(gui, m, x, y, 2);
    assert.deepEqual(frame(gui, m, x, y - 7 + 3 * 15 + 3, 1), [{kind: "inv_drop_x", slot: 0, amount: AMOUNT_X}]);
    assert.equal(gui.prompts.prompt, null);
});

void test("playing, the option menu takes any click and closes as it is answered, until another comes", () => {
    const gui = new StockGui();
    gui.playing = true;
    const m = model({menu: ["Yes", "No"]});
    assert.equal(gui.wantsPointer(W, 400, 300, m, H), true);
    assert.deepEqual(frame(gui, m, 10, 8, 1), [{kind: "answer", option: 0}]);
    assert.equal(gui.wantsPointer(W, 400, 300, m, H), false);
    assert.deepEqual(frame(gui, m, 10, 8, 1), [], "hidden");
    assert.deepEqual(frame(gui, model({menu: ["Yes", "No"]}), 400, 300, 1), [{kind: "answer", option: -1}]);
});

void test("playing, keys type into the chat line and Enter sends it; a tab's click is passed on", () => {
    const gui = new StockGui();
    gui.playing = true;
    const m = model();
    const {host, sent, tabs} = keeping();
    const s = new Surface(W, H, stockAssets().fonts);
    for (const k of ["h", "i", "Enter"]) assert.equal(gui.typePlaying(k, s, stockAssets(), m, host), true);
    assert.equal(gui.typePlaying("ArrowLeft", s, stockAssets(), m, host), false);
    assert.deepEqual(sent, [{kind: "chat", text: "hi"}]);
    gui.pointer.x = W / 2 - 256 + 150;
    gui.pointer.y = H - 10;
    gui.click = 1;
    gui.draw(s, stockAssets(), m, host);
    assert.deepEqual(tabs, ["chat"]);
    assert.equal(gui.wantsPointer(W, 10, H - 5, m, H), true);
    gui.playing = false;
    assert.equal(gui.wantsPointer(W, 10, H - 5, m, H), false, "watching");
});

void test("playing and asleep, the keys type the word and Enter sends it", () => {
    const gui = new StockGui();
    gui.playing = true;
    const m = model({sleep: {fatigue: 40, wrong: false, image: null}});
    const {host, sent} = keeping();
    const s = new Surface(W, H, stockAssets().fonts);
    gui.draw(s, stockAssets(), m, host);
    for (const k of ["a", "b", "Enter"]) gui.typePlaying(k, s, stockAssets(), m, host);
    assert.deepEqual(sent, [{kind: "sleep_word", word: "ab"}]);
    assert.equal(gui.wantsPointer(W, 300, 200, m, H), true);
});

void test("playing in a fight, the combat style menu is over the scene", () => {
    const gui = new StockGui();
    gui.playing = true;
    const m = model({combat: true, combatStyle: 0});
    assert.equal(gui.wantsPointer(W, 50, 60, m, H), true);
    assert.deepEqual(frame(gui, m, 50, 60, 1), [{kind: "combat_style", style: 1}]);
});

void test("playing, B and / type into the chat line; watching, B is the bank's memory and / its search", () => {
    const gui = new StockGui();
    gui.playing = true;
    const {host, sent} = keeping();
    const s = new Surface(W, H, stockAssets().fonts);
    const banking = model({bank: {items: [], memory: false}});
    let memory = 0;
    assert.equal(
        gui.pageKey("B", s, stockAssets(), model(), host, () => memory++),
        true,
    );
    assert.equal(
        gui.pageKey("/", s, stockAssets(), banking, host, () => memory++),
        true,
    );
    assert.equal(
        gui.pageKey("b", s, stockAssets(), banking, host, () => memory++),
        true,
    );
    assert.equal(gui.chat.text, "B/b");
    assert.equal(memory, 0);
    assert.equal(gui.bankSearchFocused, false);
    assert.deepEqual(sent, []);
    gui.playing = false;
    assert.equal(
        gui.pageKey("b", s, stockAssets(), model(), host, () => memory++),
        true,
    );
    assert.equal(memory, 1);
    assert.equal(
        gui.pageKey("/", s, stockAssets(), banking, host, () => memory++),
        true,
    );
    assert.equal(gui.bankSearchFocused, true);
});

void test("playing, a right click on a player's chat line opens its menu, whose Report abuse opens the form", () => {
    const gui = new StockGui();
    gui.playing = true;
    gui.now = 1000;
    const {host, sent} = keeping();
    const s = new Surface(W, H, stockAssets().fonts);
    gui.draw(s, stockAssets(), model({self: "Me"}), host);
    const bob = {type: 4, text: "hello", sender: "Bob", colour: null, crown: 0, formerName: "Bob"};
    const m = model({self: "Me", messages: [bob]});
    gui.draw(s, stockAssets(), m, host);
    const y = H - 12 - 20;
    assert.equal(gui.takesLineClick(s, 20, y, m), true);
    assert.equal(gui.takesLineClick(s, 20, y, model({self: "Bob", messages: [bob]})), false, "its own line");
    gui.pointer.x = 20;
    gui.pointer.y = y;
    gui.click = 2;
    gui.draw(s, stockAssets(), m, host);
    const box = gui.menuBox(s);
    assert.notEqual(box, null);
    // Add friend, Add ignore, Report abuse: the third line, 15 apart under the title.
    gui.pointer.x = (box?.x ?? 0) + 15;
    gui.pointer.y = (box?.y ?? 0) + 10 - 3 + 15 * 4;
    gui.click = 1;
    gui.draw(s, stockAssets(), m, host);
    assert.deepEqual(sent, []);
    assert.equal(gui.report.state, 1);
    assert.equal(gui.report.input, "Bob");
    assert.equal(gui.wantsPointer(W, 5, 5, m, H), true);
    assert.equal(gui.typePlaying("x", s, stockAssets(), m, host), true);
    assert.equal(gui.report.input, "Bobx", "the form's keys, not the chat line's");
    assert.equal(gui.chat.text, "");
});

void test("playing, the clan-less fifth tab opens the report form, and a list name refused says why", () => {
    const gui = new StockGui();
    gui.playing = true;
    const {host, sent, tabs} = keeping();
    frame(gui, model(), W / 2 - 256 + 450, H - 10, 1);
    assert.equal(gui.report.state, 1);
    assert.equal(gui.report.input, "");
    assert.deepEqual(tabs, []);
    const s = new Surface(W, H, stockAssets().fonts);
    const m = model({self: "Me", friends: [{name: "Bob", online: true, world: 1}]});
    gui.report.state = 0;
    gui.draw(s, stockAssets(), m, host);
    gui.prompts.open({kind: "friend_add"}, {s});
    for (const k of ["b", "o", "b", "Enter"]) gui.typePlaying(k, s, stockAssets(), m, host);
    assert.deepEqual(sent, [], "already a friend");
    gui.prompts.open({kind: "ignore_add"}, {s});
    for (const k of ["A", "l", "Enter"]) gui.typePlaying(k, s, stockAssets(), m, host);
    assert.deepEqual(sent, [{kind: "ignore_add_name", name: "Al"}]);
});

void test("playing, F2's side menu overlay shows hits and prayer where the realm has it", () => {
    const gui = new StockGui();
    gui.playing = true;
    const options = {...customOptions([...OPTION_DEFAULTS]), sideMenu: true, totalKills: true};
    const stats = {current: Array<number>(18).fill(5), base: Array<number>(18).fill(7), xp: Array<number>(18).fill(0)};
    const m = model({flags: {...AUTHENTIC_FLAGS, sideMenuToggle: true}, options, stats});
    const lit = (): number => {
        const s = new Surface(W, H, stockAssets().fonts);
        gui.draw(s, stockAssets(), m, keeping().host);
        let n = 0;
        for (let y = 118; y < 165; y++) for (let x = 7; x < 120; x++) if (s.cover[y * W + x] !== 0) n++;
        return n;
    };
    assert.ok(lit() > 0, "on as the server set it");
    gui.overlay = false;
    assert.equal(lit(), 0, "F2 turned it off");
    gui.overlay = true;
    gui.playing = false;
    assert.equal(lit(), 0, "watching");
});

void test("playing near the wilderness, its warning is over the screens and tabs and takes every click", () => {
    const gui = new StockGui();
    gui.playing = true;
    const middle = (H - 12) / 2;
    // 3 rows short of the wilderness, the bank open.
    const near = model({at: {x: 200, z: 430}, bank: {items: [], memory: false}});
    assert.deepEqual(frame(gui, near, W / 2, middle, 1), [], "the bank under it takes no click");
    assert.equal(gui.wildWarning.state, 1);
    assert.equal(gui.wantsPointer(W, 5, 5, near, H), true);
    frame(gui, near, W - 20, 14);
    assert.equal(gui.showUiTab, 0, "no tabs");
    frame(gui, near, W / 2, middle + 70, 1);
    assert.equal(gui.wildWarning.state, 2, "closed");
    frame(gui, model({at: {x: 200, z: 432}}), W / 2, middle);
    assert.equal(gui.wildWarning.state, 2, "once a session");
    const watching = new StockGui();
    frame(watching, near, W / 2, middle);
    assert.equal(watching.wildWarning.state, 0, "watching, the character's own client has it");
});

void test("in the wilderness the skull and level are drawn, playing or watching", () => {
    const skulled = (playing: boolean, z: number): number => {
        const gui = new StockGui();
        gui.playing = playing;
        const s = new Surface(W, H, stockAssets().fonts);
        gui.draw(s, stockAssets(), model({at: {x: 200, z}}), keeping().host);
        let n = 0;
        for (let y = H - 12 - 56; y < H - 12 - 30; y++) for (let x = W - 59; x < W - 30; x++) n += s.cover[y * W + x];
        return n;
    };
    assert.ok(skulled(true, 400) > 0);
    assert.ok(skulled(false, 400) > 0);
    assert.equal(skulled(false, 500), 0);
});

void test("Examine on a noted item says its note's or certificate's description, where the item has a note", () => {
    const said: string[] = [];
    const examine = (slotIndex: number, m: GuiModel): void => {
        const gui = new StockGui();
        gui.playing = true;
        gui.chat.local = (text) => said.push(text);
        frame(gui, m, W - 20, 14);
        frame(gui, m, ...slot(slotIndex), 2);
        const line = gui.menuLines(new Surface(W, H, stockAssets().fonts)).find((e) => e.label === "Examine");
        assert.notEqual(line, undefined);
        frame(gui, m, line?.x ?? 0, line?.y ?? 0, 1);
    };
    const inventory = [
        {id: 20, amount: 3, noted: true, wielded: false},
        {id: 10, amount: 5, noted: true, wielded: false},
    ];
    examine(0, model({inventory}));
    examine(0, model({inventory, flags: {...AUTHENTIC_FLAGS, certAsNotes: true}}));
    // Coins are stackable: no note type, so their own description (ItemDef.java:153-155).
    examine(1, model({inventory}));
    const coins = stockAssets().defs.itemDescriptions[10];
    assert.notEqual(coins, "");
    assert.deepEqual(said, [
        "Each certificate exchangable at any bank for the equivalent item",
        "Swap this note at any bank for the equivalent item.",
        coins,
    ]);
});

void test("playing on touch in the tutorial, the Android options' Skip the tutorial asks, the tab closed, and OK sends 84", () => {
    const gui = new StockGui();
    gui.playing = true;
    gui.touch = true;
    const m = model({tutorial: true});
    frame(gui, m, W - 20 - 165, 14);
    assert.equal(gui.showUiTab, OPTIONS_TAB);
    assert.deepEqual(frame(gui, m, W - 100, 257, 1), []);
    assert.equal(gui.showUiTab, 0);
    const prompt = gui.prompts.prompt?.kind === "amount" ? gui.prompts.prompt : null;
    assert.ok(prompt !== null);
    const s = new Surface(W, H, stockAssets().fonts);
    const xr = (W - prompt.width) / 2;
    const yr = Math.trunc((H - prompt.height) / 2);
    const okY = s.fontHeight(1) + 8 + yr + s.fontHeight(4) + 2 + 2 * (s.fontHeight(1) + 2);
    frame(gui, m, xr + 180, okY - 3);
    const sent = frame(gui, m, xr + 180, okY - 3, 1);
    assert.deepEqual(sent, [{kind: "skip_tutorial", confirmed: true}]);
    assert.deepEqual(
        sent.map((c) => hex(encodeCommand(c, {model: m, side: new ClientSide()}))),
        ["000154"],
    );
});

void test("on touch the menu's font is C_MENU_SIZE as the options set it", () => {
    const gui = new StockGui();
    const bytes = [...OPTION_DEFAULTS];
    bytes[OPTION.fontSize] = 5;
    const m = model({options: customOptions(bytes)});
    frame(gui, m, 0, 0);
    assert.equal(gui.menuFont, 1, "a mouse's is 1");
    gui.touch = true;
    assert.equal(gui.menuFont, 5);
    frame(gui, model(), 0, 0);
    assert.equal(gui.menuFont, 3, "the Android client's own before packet 240");
});
