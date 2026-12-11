import assert from "node:assert/strict";
import {test} from "node:test";
import {applyOption, customOptions, emptyClient, OPTION, OPTION_DEFAULTS} from "../own/client.ts";
import {ClientSide, encodeCommand} from "../play/encode.ts";
import {hex} from "../play/golden.ts";
import {androidRows, CustomSettings, generalRows, type OptionsUi} from "./customSettings.ts";
import {AUTHENTIC_FLAGS, emptyModel, type ClientFlags, type Command, type GuiModel} from "./model.ts";
import type {Frame} from "./screen.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 765;
const H = 503;

/** Kimchi's flags (deploy/kimchi.conf): every toggle but the custom UI and global chat. */
const KIMCHI: ClientFlags = {
    ...AUTHENTIC_FLAGS,
    authenticSettings: false,
    batchProgression: true,
    clans: true,
    sideMenuToggle: true,
    experienceDropsToggle: true,
    npcKillCounters: true,
    showRoofToggle: true,
    fogToggle: true,
    undergroundFlickerToggle: true,
    groundItemToggle: true,
    groundItemNames: true,
    autoMessageSwitchToggle: true,
    killFeed: true,
    combatStyleToggle: true,
    fightmodeSelectorToggle: true,
    experienceCounterToggle: true,
    inventoryCountToggle: true,
    hideLoginBox: true,
    floatingNametags: true,
    natureRuneProtection: true,
    globalFriend: true,
    playerCommands: true,
    parties: true,
};

/** Radium's (deploy/radium.conf): no clans, so no Nat Rune Alch Protection row however the realm protects. */
const RADIUM: ClientFlags = {
    ...AUTHENTIC_FLAGS,
    authenticSettings: false,
    groundItemNames: true,
    natureRuneProtection: true,
    globalFriend: true,
    playerCommands: true,
};

function model(flags: ClientFlags, over: Partial<GuiModel> = {}): GuiModel {
    return {...emptyModel(() => null, flags), ...over};
}

interface Ui extends OptionsUi {
    reports: number;
    closed: number;
}

/** The panel's link to the rest of the client: a desktop's, or with `android` the Android client's. */
function ui(android = false): Ui {
    const u: Ui = {
        overlay: false,
        setOverlay: (on) => {
            u.overlay = on;
        },
        lastButton: 1,
        reports: 0,
        report: () => {
            u.reports++;
        },
        android,
        closed: 0,
        closeTab: () => {
            u.closed++;
        },
    };
    return u;
}

/** Whether anything was drawn at `x`, `y`. */
function drawnAt(s: Surface, x: number, y: number): boolean {
    const rgba = new Uint8ClampedArray(W * H * 4);
    s.toRgba(rgba);
    return rgba[(y * W + x) * 4 + 3] !== 0;
}

/** Options as packet 240 sends them: the defaults, with `set`'s positions. */
function options(set: Partial<Record<keyof typeof OPTION, number>>): ReturnType<typeof customOptions> {
    const b = [...OPTION_DEFAULTS];
    for (const [name, v] of Object.entries(set)) b[OPTION[name as keyof typeof OPTION]] = v;
    return customOptions(b);
}

/** One frame with the pointer at `x`, `y` and `click`: what it sent, and the surface. */
function frame(
    p: CustomSettings,
    m: GuiModel,
    u: Ui,
    x: number,
    y: number,
    click = 0,
    wheel = 0,
): {sent: Command[]; s: Surface} {
    const sent: Command[] = [];
    const s = new Surface(W, H, stockAssets().fonts);
    const f: Frame = {
        s,
        a: stockAssets(),
        model: m,
        host: {command: (c) => sent.push(c), num: String},
        pointer: {x, y, down: 0, wheel},
        click,
        menu: () => undefined,
    };
    p.draw(f, true, u);
    return {sent, s};
}

/** The General tab, open. */
function general(m: GuiModel, u: Ui): CustomSettings {
    const p = new CustomSettings();
    frame(p, m, u, W - 199 + 150, 36 + 12, 1);
    assert.equal(p.tab, 1);
    return p;
}

/**
 * The list's line `i` from the top as drawn (Panel.renderScrollingList3): font 1's 14-pixel lines a pixel apart from y
 * 76, the first's baseline at 76 + 11 + 6, its text two above that; this is a point the line's hover takes.
 */
const lineY = (i: number): number => 76 + 11 + 6 + i * 15 - 4;

/**
 * A click on line `i` as a player makes it: the pointer moves there, then presses, the list taking a frame to see the
 * pointer (handleMouse after drawPanel, orsc/mudclient.java:9383).
 */
function clickLine(p: CustomSettings, m: GuiModel, u: Ui, i: number): Command[] {
    frame(p, m, u, W - 190, lineY(i));
    return frame(p, m, u, W - 190, lineY(i), 1).sent;
}

const bytes = (m: GuiModel, cs: Command[]): string[] =>
    cs.map((c) => hex(encodeCommand(c, {model: m, side: new ClientSide()})) ?? "nothing");

void test("the General tab lists Kimchi's options in the client's order, with its words for each value", () => {
    const m = model(KIMCHI);
    assert.deepEqual(
        generalRows(KIMCHI, m, false, 0).map((r) => [r.text, r.id]),
        [
            ["@whi@Camera angle mode - @gre@Auto", 0],
            ["@whi@Sound effects - @red@off", 2],
            ["@whi@Mouse buttons - @gre@Two", 1],
            ["@whi@Batch Progress Bar - @red@Off", 24],
            ["@whi@Experience Drops - @red@Off", 25],
            ["@whi@Total NPC Killcounter - @red@Off", 38],
            ["@whi@Last NPC Killcounter - @red@Off", 44],
            ["@whi@Hide Roofs - @red@Off", 26],
            ["@whi@Fog - @red@Off", 27],
            ["@whi@Hide Underground Flicker - @red@Off", 42],
            ["@whi@Ground Items - @gre@Show ALL", 8],
            ["@whi@Ground Item Names - @red@Off", 45],
            ["@whi@Auto Message Switch - @red@Off", 9],
            ["@whi@Side Menu - @red@Off", 10],
            ["@whi@Kill Feed - @red@Off", 11],
            ["@whi@Combat Style - @yel@Controlled", 12],
            ["@whi@Fightmode Selector - @yel@In Combat", 13],
            ["@whi@Experience Counter - @yel@Recent", 14],
            ["@whi@Inventory Count - @red@Off", 15],
            ["@whi@Hide Login Box - @red@No", 20],
            ["@whi@Name and Clan Tag - @red@Off", 16],
            ["@whi@Clan Invitation - @red@Block", 17],
            ["@whi@Party Invitation - @gre@Receive", 19],
            ["@whi@Nat Rune Alch Protection - @gre@On", 47],
            ["@whi@Report Abuse", 18],
        ],
    );
    const sent = [...OPTION_DEFAULTS];
    for (const p of [OPTION.hideFog, OPTION.clanInvite, OPTION.partyInvite]) sent[p] = 1;
    sent[OPTION.natureRuneProtection] = 0;
    sent[OPTION.groundItems] = 4;
    sent[OPTION.fightMenu] = 2;
    const texts = generalRows(KIMCHI, model(KIMCHI, {options: customOptions(sent)}), true, 3).map((r) => r.text);
    for (const t of [
        "@whi@Fog - @gre@On",
        "@whi@Ground Items - @or1@No Ashes",
        "@whi@Side Menu - @gre@On",
        "@whi@Combat Style - @gre@Defensive",
        "@whi@Fightmode Selector - @gre@Always",
        "@whi@Clan Invitation - @gre@Receive",
        "@whi@Party Invitation - @red@Block",
        "@whi@Nat Rune Alch Protection - @red@Off",
    ]) {
        assert.ok(texts.includes(t), t);
    }
    assert.deepEqual(
        generalRows(RADIUM, model(RADIUM), false, 0).map((r) => r.id),
        [0, 2, 1, 45],
        "Radium: the game settings and ground item names",
    );
});

void test("a click on each of the General tab's lines sends what the client sends for it", () => {
    const m = model(KIMCHI, {combatStyle: 0});
    const u = ui();
    const p = general(m, u);
    // Each line's packet, the list scrolled to the end past the first 12.
    const sent: string[][] = [];
    for (let i = 0; i < 12; i++) sent.push(bytes(m, clickLine(p, m, u, i)));
    // The wheel scrolls by the list's size less 12 at most (Panel.scrollMethodCustomList).
    frame(p, m, u, 0, 0, 0, 20);
    for (let i = 0; i < 13; i++) sent.push(bytes(m, clickLine(p, m, u, i)));
    assert.deepEqual(sent, [
        ["00036f0000"], // camera to manual
        ["00036f0200"], // sound effects on
        ["00036f0101"], // one mouse button
        ["00036f1801"], // batch progress bar
        ["00036f1901"], // experience drops
        ["00036f2601"], // total kills
        ["00036f2c01"], // last NPC's kills
        ["00036f1a01"], // hide roofs
        ["00036f1b01"], // fog
        ["00036f2a01"], // underground flicker
        ["00036f1c01"], // ground items: hide all
        ["00036f2d01"], // ground item names
        // Scrolled by 13: line 0 is the list's 14th, Side Menu.
        ["00036f1e01"],
        ["00036f1f01"], // kill feed
        ["00021d01"], // combat style: aggressive, packet 29
        ["00036f2002"], // fight mode selector: always
        ["00036f2102"], // experience counter: always
        ["00036f2201"], // inventory count
        ["00036f2801"], // hide login box
        ["00036f2301"], // name and clan tag
        ["00036f0b00"], // clan invitations received: the client's setting inverted
        ["00036f2401"], // party invitations blocked: the client's own setting
        ["00036f2e00"], // nature rune protection off
        [], // Report Abuse opens the form
        [], // below the list's last line
    ]);
    assert.equal(u.reports, 1);
    assert.equal(u.overlay, true, "the side menu is F2's overlay");
});

void test("the tabs switch on a left click in their row, and the logout row logs out on both", () => {
    const m = model(KIMCHI);
    const u = ui();
    const p = new CustomSettings();
    assert.deepEqual(frame(p, m, u, W - 199 + 50, 50, 1).sent, []);
    assert.equal(p.tab, 0, "Social is open first");
    frame(p, m, u, W - 199 + 100, 50, 2);
    assert.equal(p.tab, 0, "a right click does not switch");
    frame(p, m, u, W - 199 + 98, 50, 1);
    assert.equal(p.tab, 1);
    assert.deepEqual(frame(p, m, u, W - 100, 288, 1).sent, [{kind: "logout"}]);
    frame(p, m, u, W - 199 + 97, 50, 1);
    assert.equal(p.tab, 0);
    assert.deepEqual(frame(p, m, u, W - 100, 288, 1).sent, [{kind: "logout"}]);
    assert.deepEqual(frame(p, m, u, W - 5, 288, 1).sent, [], "the rows' hit boxes end 184 pixels in");
});

void test("the Social tab's rows take clicks a little below where they are drawn, as the client's do", () => {
    const m = model(KIMCHI, {privacy: {chat: 0, private: 1, trade: 2, duel: 0}});
    const u = ui();
    const p = new CustomSettings();
    const at = (y: number): string[] => bytes(m, frame(p, m, u, W - 100, y, 1).sent);
    // Drawn at 161, 176, 191, 206, 221 (drawSocialSettingsOptions); taken at 163, 178, 193, 208, 223.
    assert.deepEqual(at(163), ["00054001010200"]);
    assert.deepEqual(at(178), ["00054000020200"]);
    assert.deepEqual(at(193), ["00036f2901"], "global messages off: byte index 41");
    assert.deepEqual(at(208), ["00054000010000"]);
    assert.deepEqual(at(223), ["00054000010201"]);
    assert.deepEqual(at(150), [], "the privacy header");
    assert.deepEqual(frame(p, m, u, W - 100, 246, 1).sent, [{kind: "chat", text: "::onlinelist"}]);
    assert.deepEqual(bytes(m, [{kind: "chat", text: "::onlinelist"}]), ["000c266f6e6c696e656c6973740a"]);
});

void test("the General tab draws each line's value in its colour on the line's band, the list scrolled by the wheel", () => {
    const m = model(KIMCHI);
    const u = ui();
    const p = general(m, u);
    /** The colours drawn on line `i`'s band, right of its words' start. */
    const colours = (s: Surface, i: number): Set<number> => {
        const seen = new Set<number>();
        for (let y = lineY(i) - 10; y < lineY(i) + 2; y++) {
            for (let x = W - 196; x < W - 20; x++) seen.add(s.pixels[y * W + x]);
        }
        return seen;
    };
    const {s} = frame(p, m, u, 0, 0);
    assert.ok(colours(s, 0).has(0x00ff00), "Camera angle mode - Auto, in green");
    assert.ok(!colours(s, 0).has(0xff0000));
    assert.ok(colours(s, 1).has(0xff0000), "Sound effects - off, in red");
    assert.ok(colours(s, 2).has(0x00ff00), "Mouse buttons - Two, in green");
    assert.ok(colours(s, 10).has(0x00ff00), "Ground Items - Show ALL, in green");
    assert.ok(colours(s, 11).has(0xff0000), "Ground Item Names - Off, in red");
    const scrolled = frame(p, m, u, 0, 0, 0, 20).s;
    assert.ok(colours(scrolled, 10).has(0x00ff00), "Nat Rune Alch Protection - On, in green, scrolled to the end");
    assert.ok(!colours(scrolled, 11).has(0x00ff00) && !colours(scrolled, 11).has(0xff0000), "Report Abuse, white");
});

void test("on touch the tabs are the Android client's three, switched only by a click on another", () => {
    for (const flags of [KIMCHI, RADIUM]) {
        const m = model(flags);
        const u = ui(true);
        const p = new CustomSettings();
        const tabAt = (rx: number) => {
            frame(p, m, u, W - 199 + rx, 36 + 24, 1);
            return p.tab;
        };
        assert.deepEqual([tabAt(65), tabAt(66), tabAt(131), tabAt(132), tabAt(195), tabAt(0)], [0, 1, 1, 2, 2, 0]);
        frame(p, m, u, W - 199 + 100, 36 + 25, 1);
        assert.equal(p.tab, 0, "below the row");
    }
    // The Android tab's list keeps its scroll on a click on its own tab, which a desktop's resets.
    const m = model(KIMCHI);
    const u = ui(true);
    const p = new CustomSettings();
    frame(p, m, u, W - 199 + 100, 50, 1);
    frame(p, m, u, 0, 0);
    frame(p, m, u, 0, 0, 0, 20);
    frame(p, m, u, W - 199 + 100, 50, 1);
    assert.deepEqual(bytes(m, clickLine(p, m, u, 0)), ["00036f1e01"], "still scrolled to Side Menu");
    // No tab is filled as chosen: the row's left box is the top box's grey alone.
    const {s} = frame(p, m, u, 0, 0);
    const desktop = frame(new CustomSettings(), m, ui(), 0, 0).s;
    assert.notDeepEqual(
        s.pixels.slice(40 * W + W - 190, 40 * W + W - 180),
        desktop.pixels.slice(40 * W + W - 190, 40 * W + W - 180),
    );
});

void test("the Android tab lists the app's settings as packet 240 set them, a click on each sending the client's packet 111", () => {
    assert.deepEqual(androidRows(model(KIMCHI)), [
        "@whi@Show Status Bar - @gre@Icons & Text",
        "@whi@Hold-time for Menu - @gre@5",
        "@whi@Font Size - @gre@3",
        "@whi@Hold and Choose - @gre@On",
        "@whi@Swipe to Scroll - @yel@Normal",
        "@whi@Swipe to Zoom - @yel@Normal",
        "@whi@Swipe to Rotate - @yel@Normal",
        "@whi@Volume buttons - @red@Rotate",
    ]);
    const words = (set: Partial<Record<keyof typeof OPTION, number>>) =>
        androidRows(model(KIMCHI, {options: options(set)}));
    assert.equal(words({statusBar: 3})[0], "@whi@Show Status Bar - @red@None");
    assert.equal(words({statusBar: 4}).length, 7, "a status bar with no words has no row");
    assert.deepEqual(
        [2, 3, 8, 9, 10, 11, 12].map((v) => words({longPress: v})[1]),
        [2, 3, 8, 9, 10, 11, 12].map(
            (v, i) =>
                `@whi@Hold-time for Menu - ${["@red@", "@lre@", "@gre@", "@lre@", "@lre@", "@red@", "@red@"][i]}${v}`,
        ),
    );
    assert.deepEqual(
        [1, 4, 5, 7].map((v) => words({fontSize: v})[2]),
        ["@lre@1", "@gre@4", "@lre@5", "@red@7"].map((w) => `@whi@Font Size - ${w}`),
    );
    const flipped = words({holdAndChoose: 0, swipeScroll: 2, swipeZoom: 0, swipeRotate: 2, volumeFunction: 2});
    assert.deepEqual(flipped.slice(3), [
        "@whi@Hold and Choose - @red@Off",
        "@whi@Swipe to Scroll - @gre@Invert",
        "@whi@Swipe to Zoom - @red@Unset",
        "@whi@Swipe to Rotate - @gre@Invert",
        "@whi@Volume buttons - @gre@Volume",
    ]);

    const m = model(RADIUM);
    const u = ui(true);
    const p = new CustomSettings();
    frame(p, m, u, W - 199 + 150, 50, 1);
    assert.equal(p.tab, 2);
    const sent: string[][] = [];
    for (let i = 0; i < 9; i++) sent.push(bytes(m, clickLine(p, m, u, i)));
    assert.deepEqual(sent, [
        ["00036f2b01"], // status bar: icons, byte index 43
        ["00036f1306"], // hold-time 6, 19
        ["00036f1404"], // font size 4, 20
        ["00036f1500"], // hold and choose off, 21
        ["00036f1202"], // swipe to scroll inverted, 18
        ["00036f1602"], // swipe to zoom inverted, 22
        ["00036f1102"], // swipe to rotate inverted, 17
        ["00036f1001"], // volume buttons zoom, 16
        [], // below the list's last line
    ]);
    const wrapped = model(RADIUM, {options: options({longPress: 12, fontSize: 7})});
    assert.deepEqual(
        bytes(wrapped, clickLine(p, wrapped, u, 1)),
        ["00036f1301"],
        "the hold-time goes round from 12 to 1",
    );
    assert.deepEqual(bytes(wrapped, clickLine(p, wrapped, u, 2)), ["00036f1401"], "the font size from 7 to 1");
    // The logout's box from y 277 to 293 (66 + 223), the list seeing the pointer leave a frame later.
    frame(p, m, u, W - 100, 278);
    assert.deepEqual(frame(p, m, u, W - 100, 278, 1).sent, [{kind: "logout"}]);
    assert.deepEqual(frame(p, m, u, W - 100, 293, 1).sent, []);
});

void test("the Social tab leaves the tutorial or the black hole and the party, and hides the online list in the tutorial", () => {
    const at = (m: GuiModel, y: number, android = false) => {
        const u = ui(android);
        const sent = frame(new CustomSettings(), m, u, W - 100, y, 1).sent;
        return {sent, closed: u.closed};
    };
    const online = {kind: "chat", text: "::onlinelist"};
    const leaveParty = {kind: "chat", text: "::leaveparty"};
    // After the duel row's box at 223: the online list's 25 below, the party's 14 below that (:10590-10607).
    const party = model(KIMCHI, {party: true});
    assert.deepEqual(at(party, 246).sent, [online]);
    assert.deepEqual(at(party, 260).sent, [leaveParty]);
    assert.deepEqual(bytes(party, [leaveParty as Command]), ["000c266c6561766570617274790a"]);
    assert.deepEqual(at(model(RADIUM, {party: true}), 260).sent, [], "no parties on the realm");
    // In the tutorial no online list: the party's row follows the duel's.
    const tutorial = model(KIMCHI, {party: true, tutorial: true});
    assert.deepEqual(at(tutorial, 236).sent, [leaveParty]);
    assert.deepEqual(at(tutorial, 257), {sent: [{kind: "skip_tutorial", confirmed: false}], closed: 1});
    const blackHole = model(KIMCHI, {blackHole: true});
    assert.deepEqual(at(blackHole, 257, true), {sent: [{kind: "exit_black_hole", confirmed: false}], closed: 1});
    assert.deepEqual(
        at(blackHole, 250).sent,
        [online, {kind: "exit_black_hole", confirmed: false}],
        "the boxes overlap",
    );

    // Drawn: the row at 256, yellow under the pointer; on touch the last box 55 high.
    const yellowIn = (s: Surface) => {
        for (let y = 246; y < 258; y++)
            for (let x = W - 196; x < W - 100; x++) if (s.pixels[y * W + x] === 0xffff00) return true;
        return false;
    };
    assert.ok(yellowIn(frame(new CustomSettings(), tutorial, ui(), W - 100, 252).s));
    assert.ok(!yellowIn(frame(new CustomSettings(), tutorial, ui(), W - 100, 200).s));
    assert.ok(drawnAt(frame(new CustomSettings(), tutorial, ui(true), 0, 0).s, W - 100, 310));
    assert.ok(!drawnAt(frame(new CustomSettings(), model(KIMCHI), ui(true), 0, 0).s, W - 100, 310));
    assert.ok(!drawnAt(frame(new CustomSettings(), tutorial, ui(), 0, 0).s, W - 100, 310), "a desktop's boxes stay");
});

void test("an option the client sends is its own at once, the server sending none back", () => {
    const c = emptyClient();
    c.options = customOptions([...OPTION_DEFAULTS]);
    c.settings = {camera: 1, mouse: 0, sound: 1, natureRuneProtection: true};
    const options = c.options;
    applyOption(c, 27, 1);
    assert.equal(c.options, options, "in place");
    assert.equal(c.options.hideFog, true);
    applyOption(c, 11, 0);
    assert.equal(c.options.bytes[OPTION.clanInvite], 1);
    applyOption(c, 36, 1);
    applyOption(c, 36, 0);
    applyOption(c, 36, 1);
    assert.equal(c.options.bytes[OPTION.partyInvite], 1, "C_PARTY_INV flips each time");
    applyOption(c, 46, 0);
    assert.equal(c.settings.natureRuneProtection, false);
    applyOption(c, 9, 3);
    assert.equal(c.options.bytes[OPTION.blockGlobal], 3);
    applyOption(c, 20, 6);
    applyOption(c, 43, 2);
    assert.deepEqual(
        [c.options.bytes[OPTION.fontSize], c.options.bytes[OPTION.statusBar]],
        [6, 2],
        "the Android tab's",
    );
});
