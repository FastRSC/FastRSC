// The custom client's options panel (docs/2026-12-09-map-client.md §13.4): drawUiTabOptions (orsc/mudclient.java:9311-9441)
// with authenticSettings off, with C_CUSTOM_UI off; line numbers are that file's. On a desktop it has the Social and
// General tabs; on touch it is the Android client's, which always draws this panel, with its Android tab (isAndroid,
// PacketHandler.java:1329-1341). The account is the website's, so the security rows are left out (websiteAccount,
// :14494); the page plays as the desktop client, not the browser one (F_BROWSER_CLIENT).
import {OPTION, OPTION_DEFAULTS} from "../own/client.ts";
import type {ClientFlags, GuiModel} from "./model.ts";
import {drawScrollingList3, list3State, type Pointer} from "./panel.ts";
import type {Frame} from "./screen.ts";
import {rgb} from "./surface.ts";

const CHOSEN = rgb(220, 220, 220);
const UNCHOSEN = rgb(160, 160, 160);

/** panelSettings' list (:17744-17745): font 1, a pixel between lines and two above each line's text. */
const LIST = {width: 195, height: 184, font: 1};

/** What the options panel shares with the rest of the client. */
export interface OptionsUi {
    /** C_SIDE_MENU_OVERLAY, which F2 toggles too (PC_Client orsc/ORSCApplet.java:785). */
    overlay: boolean;
    setOverlay(on: boolean): void;
    /** lastMouseButtonDown: the button last pressed, which nothing in play clears (ORSCApplet.java:604). */
    lastButton: number;
    /** reportAbuse_State 1, the form's text cleared (:10451-10456). */
    report(): void;
    /** isAndroid(): the page is driven by touch. */
    android: boolean;
    /** showUiTab 0: the tab closed. */
    closeTab(): void;
}

/** A row of the General tab's list: its text, and the id its click is told by (setListEntry's int). */
export interface SettingRow {
    text: string;
    id: number;
}

const onOff = (on: boolean): string => (on ? "@gre@On" : "@red@Off");

/** `words[value]`, or `otherwise` for a value past them. */
const wordFor = (words: readonly string[], value: number, otherwise: string): string =>
    value >= 0 && value < words.length ? words[value] : otherwise;

/** The options as the client holds them: packet 240's, else its own (orsc/Config.java:38-62, osConfig.java:11-20). */
export function optionBytes(model: Pick<GuiModel, "options">): readonly number[] {
    return model.options?.bytes ?? OPTION_DEFAULTS;
}

/** optionCameraModeAuto, optionMouseButtonOne and optionSoundDisabled, the client's own until sent (:584, :585, :71). */
function gameSettings(model: GuiModel): {cameraAuto: boolean; mouseOne: boolean; soundOff: boolean} {
    return {
        cameraAuto: (model.settings?.camera ?? 1) === 1,
        mouseOne: (model.settings?.mouse ?? 0) === 1,
        soundOff: (model.settings?.sound ?? 1) === 1,
    };
}

/**
 * drawGeneralSettingsOptions' list (:9662-10007) in order, the window not scaled up as the browser's is not, so without
 * the scaling rows (:9690-9767): `overlay` C_SIDE_MENU_OVERLAY, `combatStyle` the client's.
 */
export function generalRows(flags: ClientFlags, model: GuiModel, overlay: boolean, combatStyle: number): SettingRow[] {
    const o = optionBytes(model);
    const on = (position: number) => o[position] === 1;
    const {cameraAuto, mouseOne, soundOff} = gameSettings(model);
    const rows: SettingRow[] = [];
    const row = (text: string, id: number) => rows.push({text: `@whi@${text}`, id});
    row(`Camera angle mode - ${cameraAuto ? "@gre@Auto" : "@red@Manual"}`, 0);
    if (flags.membersWorld) row(`Sound effects - ${soundOff ? "@red@off" : "@gre@on"}`, 2);
    row(`Mouse buttons - ${mouseOne ? "@red@One" : "@gre@Two"}`, 1);
    if (flags.customUi) row(`Custom UI - ${onOff(on(OPTION.customUi))}`, 39);
    if (flags.batchProgression) row(`Batch Progress Bar - ${onOff(on(OPTION.batchProgressBar))}`, 24);
    if (flags.experienceDropsToggle) row(`Experience Drops - ${onOff(on(OPTION.experienceDrops))}`, 25);
    if (flags.npcKillCounters) {
        row(`Total NPC Killcounter - ${onOff(on(OPTION.totalKills))}`, 38);
        row(`Last NPC Killcounter - ${onOff(on(OPTION.recentKills))}`, 44);
    }
    if (flags.showRoofToggle) row(`Hide Roofs - ${onOff(on(OPTION.hideRoofs))}`, 26);
    if (flags.fogToggle) row(`Fog - ${onOff(on(OPTION.hideFog))}`, 27);
    if (flags.undergroundFlickerToggle) {
        row(`Hide Underground Flicker - ${onOff(on(OPTION.hideUndergroundFlicker))}`, 42);
    }
    if (flags.groundItemToggle) {
        const words = ["@gre@Show ALL", "@red@Hide ALL", "@gr1@Only Bones", "@ora@No Bones"];
        row(`Ground Items - ${wordFor(words, o[OPTION.groundItems], "@or1@No Ashes")}`, 8);
    }
    if (flags.groundItemNames) row(`Ground Item Names - ${onOff(on(OPTION.groundItemNames))}`, 45);
    if (flags.autoMessageSwitchToggle) row(`Auto Message Switch - ${onOff(on(OPTION.messageTabSwitch))}`, 9);
    if (flags.sideMenuToggle) row(`Side Menu - ${onOff(overlay)}`, 10);
    if (flags.killFeed) row(`Kill Feed - ${onOff(on(OPTION.killFeed))}`, 11);
    if (flags.combatStyleToggle) {
        const style = wordFor(["@yel@Controlled", "@red@Aggressive", "@ora@Accurate"], combatStyle, "@gre@Defensive");
        row(`Combat Style - ${style}`, 12);
    }
    if (flags.fightmodeSelectorToggle) {
        row(
            `Fightmode Selector - ${wordFor(["@red@Never", "@yel@In Combat"], o[OPTION.fightMenu], "@gre@Always")}`,
            13,
        );
    }
    if (flags.experienceCounterToggle) {
        const shown = wordFor(["@red@Never", "@yel@Recent"], o[OPTION.experienceCounter], "@gre@Always");
        row(`Experience Counter - ${shown}`, 14);
    }
    if (flags.inventoryCountToggle) row(`Inventory Count - ${onOff(on(OPTION.inventoryCount))}`, 15);
    if (flags.hideLoginBox) row(`Hide Login Box - ${on(OPTION.hideLoginBox) ? "@gre@Yes" : "@red@No"}`, 20);
    if (flags.clans) {
        if (flags.floatingNametags) row(`Name and Clan Tag - ${onOff(on(OPTION.nameClanTag))}`, 16);
        row(`Clan Invitation - ${on(OPTION.clanInvite) ? "@gre@Receive" : "@red@Block"}`, 17);
        row(`Party Invitation - ${on(OPTION.partyInvite) ? "@red@Block" : "@gre@Receive"}`, 19);
        row(`Nat Rune Alch Protection - ${onOff(on(OPTION.natureRuneProtection))}`, 47);
        row("Report Abuse", 18);
    }
    return rows;
}

/**
 * drawAndroidSettingsOptions' list (:10025-10159), the Android client's osConfig as packet 240 sets it: a value with
 * no words leaves its row out, as the client's chains of ifs do.
 */
export function androidRows(model: Pick<GuiModel, "options">): string[] {
    const o = optionBytes(model);
    const rows: string[] = [];
    const row = (name: string, shown: string) => {
        if (shown !== "") rows.push(`@whi@${name} - ${shown}`);
    };
    row(
        "Show Status Bar",
        wordFor(["@gre@Icons & Text", "@gr1@Icons", "@yel@Text", "@red@None"], o[OPTION.statusBar], ""),
    );
    const press = o[OPTION.longPress];
    const pressColour =
        press < 3 ? "@red@" : press < 5 ? "@lre@" : press < 9 ? "@gre@" : press < 11 ? "@lre@" : "@red@";
    row("Hold-time for Menu", `${pressColour}${press}`);
    const size = o[OPTION.fontSize];
    if (size <= 7) row("Font Size", `${size < 3 ? "@lre@" : size < 5 ? "@gre@" : size < 7 ? "@lre@" : "@red@"}${size}`);
    row("Hold and Choose", o[OPTION.holdAndChoose] === 1 ? "@gre@On" : "@red@Off");
    const mode = (position: number) => wordFor(["@red@Unset", "@yel@Normal", "@gre@Invert"], o[position], "");
    row("Swipe to Scroll", mode(OPTION.swipeScroll));
    row("Swipe to Zoom", mode(OPTION.swipeZoom));
    row("Swipe to Rotate", mode(OPTION.swipeRotate));
    row("Volume buttons", wordFor(["@red@Rotate", "@yel@Zoom", "@gre@Volume"], o[OPTION.volumeFunction], ""));
    return rows;
}

/**
 * handleAndroidSettingsClicks (:10644-10733): by the line clicked, its place in the list, packet 111 with the setting's
 * byte index and its next value. The ninth, the Android inventory, is never listed.
 */
function androidOption(model: Pick<GuiModel, "options">, line: number): {index: number; value: number} | null {
    const o = optionBytes(model);
    const next = (position: number, values: number) => (o[position] + 1) % values;
    const flip = (position: number) => (o[position] === 1 ? 0 : 1);
    switch (line) {
        case 0:
            return {index: 43, value: next(OPTION.statusBar, 4)};
        case 1:
            return {index: 19, value: o[OPTION.longPress] + 1 === 13 ? 1 : o[OPTION.longPress] + 1};
        case 2:
            return {index: 20, value: o[OPTION.fontSize] + 1 === 8 ? 1 : o[OPTION.fontSize] + 1};
        case 3:
            return {index: 21, value: flip(OPTION.holdAndChoose)};
        case 4:
            return {index: 18, value: next(OPTION.swipeScroll, 3)};
        case 5:
            return {index: 22, value: next(OPTION.swipeZoom, 3)};
        case 6:
            return {index: 17, value: next(OPTION.swipeRotate, 3)};
        case 7:
            return {index: 16, value: next(OPTION.volumeFunction, 3)};
        case 8:
            return {index: 37, value: flip(OPTION.androidInventory)};
        default:
            return null;
    }
}

/**
 * The Social and General tabs (drawCustomSettingsBox, :9474-9491), and on touch the Android tab beside them
 * (drawAndroidSettingsBox, :9446-9471): the Social tab's privacy rows and the General and Android tabs' lists of
 * options, each click sending what the client sends (handleSocialSettingsClicks, :10489-10641;
 * handleGeneralSettingsClicks, :10167-10486; handleAndroidSettingsClicks, :10644-10741).
 */
export class CustomSettings {
    /** settingTab (:514): 0 Social, 1 General, 2 Android. */
    tab = 0;
    private readonly list = list3State();
    /** The General tab's rows as last drawn (controlListEntryString and controlListEntryCrown). */
    private rows: SettingRow[] = [];
    /** controlSelectedListIndex: the row under the panel's mouse as last drawn, -1 for none. */
    private selected = -1;
    /** partyInviteBlockSetting (:587): the client's own, which the server never sends. */
    private partyBlock = false;
    /** The style a click chose, until the server says another (combatStyle, :423, set as it is sent). */
    private chosenStyle: {style: number; over: number | null} | null = null;

    draw(f: Frame, mustDrawMenu: boolean, ui: OptionsUi): void {
        const {s, a, model, pointer} = f;
        const baseX = s.width - 199;
        const width = 196;
        this.wheel(pointer, s.fontHeight(LIST.font));
        if (this.chosenStyle !== null && this.chosenStyle.over !== model.combatStyle) this.chosenStyle = null;
        s.drawSprite(a.gui("GUI:6"), baseX - 49, 3);
        const top = 36 + 25;
        // A desktop has no Android tab: one left open on touch shows neither tab's options.
        if (!ui.android && this.tab === 2) this.tab = 0;
        if (ui.android) {
            const last = model.tutorial || model.blackHole ? 55 : 40;
            s.drawBoxAlpha(baseX, 36, width, 25, rgb(181, 181, 181), 160);
            s.drawBoxAlpha(baseX, 61, width, 105, rgb(201, 201, 201), 160);
            s.drawBoxAlpha(baseX, 166, width, 95, rgb(181, 181, 181), 160);
            s.drawBoxAlpha(baseX, 261, width, last, rgb(201, 201, 201), 160);
            const third = Math.trunc(width / 3);
            s.drawLineHoriz(baseX, 24 + top - 25, width, 0);
            s.drawLineVert(baseX + third, top - 25, 0, 24);
            s.drawLineVert(baseX + 2 * third + 1, top - 25, 0, 24);
            s.drawStringCentered("Social", width / 4 + baseX - 16, 16 + top - 25, 0, 4);
            s.drawStringCentered("General", baseX + width / 4 + third - 16, 16 + top - 25, 0, 4);
            s.drawStringCentered("Android", baseX + width / 4 + Math.trunc((2 * width) / 3) - 15, 16 + top - 25, 0, 4);
        } else {
            s.drawBoxAlpha(baseX, top - 25, width / 2, 24, this.tab === 0 ? CHOSEN : UNCHOSEN, 128);
            s.drawBoxAlpha(width / 2 + baseX, top - 25, width / 2, 24, this.tab === 1 ? CHOSEN : UNCHOSEN, 128);
            s.drawLineHoriz(baseX, 24 + top - 25, width, 0);
            s.drawLineVert(baseX + width / 2, top - 25, 0, 24);
            s.drawStringCentered("Social", width / 4 + baseX, 16 + top - 25, 0, 4);
            s.drawStringCentered("General", baseX + width / 4 + width / 2, 16 + top - 25, 0, 4);
            s.drawBoxAlpha(baseX, top, width, 200, rgb(181, 181, 181), 160);
            s.drawBoxAlpha(baseX, top + 200, width, 40, rgb(201, 201, 201), 160);
        }
        const x = 3 + baseX;
        const y = top + 15;
        if (this.tab === 0) this.drawSocial(f, baseX, width, x, y);
        if (this.tab === 1) this.drawGeneral(f, baseX, width, x, y, ui);
        if (this.tab === 2) this.drawAndroid(f, baseX, width, x, y);

        if (!mustDrawMenu) return;
        const rx = pointer.x - baseX;
        const ry = pointer.y - 36;
        if (!(rx >= 0 && ry >= 0 && rx < 196 && ry < 295)) return;
        // panelSettings.handleMouse (:9383), then the tabs' row (:9384-9405), the Android client's resetting the list
        // only as the tab changes.
        this.list.mouse = {x: pointer.x, y: pointer.y, down: pointer.down};
        if (ui.lastButton !== 0) this.list.lastDown = ui.lastButton;
        if (ui.android && ry <= 24 && f.click === 1) {
            const tab = rx < 66 ? 0 : rx <= 131 ? 1 : 2;
            if (tab !== this.tab) {
                this.tab = tab;
                this.resetList();
            }
        } else if (!ui.android && ry <= 24 && f.click === 1) {
            if (rx < 98 && this.tab === 1) this.tab = 0;
            else if (rx >= 98 && this.tab === 0) this.tab = 1;
            this.resetList();
        }
        const clickX = s.width - 199 + 3;
        const clickY = 30 + 36;
        if (this.tab === 1) this.generalClicks(f, ui, 184, clickX);
        if (this.tab === 0) this.socialClicks(f, ui, 184, clickX, clickY);
        if (this.tab === 2) this.androidClicks(f, 184, clickX, clickY);
        f.click = 0;
    }

    /** Panel.resetList: the list at its top, no line under the mouse. */
    private resetList(): void {
        this.list.scroll = 0;
        this.selected = -1;
    }

    /** The General tab's rows, as they would be drawn now. */
    generalRows(model: GuiModel, overlay: boolean): SettingRow[] {
        return generalRows(model.flags, model, overlay, this.combatStyle(model));
    }

    private combatStyle(model: GuiModel): number {
        return this.chosenStyle?.style ?? model.combatStyle ?? optionBytes(model)[OPTION.combatStyle];
    }

    /** runScroll (:18628-18638): the wheel scrolls the list while the tab is open, wherever the pointer is. */
    private wheel(pointer: Pointer, lineHeight: number): void {
        const turns = pointer.wheel ?? 0;
        pointer.wheel = 0;
        for (let n = Math.abs(turns); n > 0; n--) this.scrollBy(Math.sign(turns), lineHeight);
    }

    /** Panel.scrollMethodCustomList (:1337-1352) with a difference of 1, by the list's size as last drawn. */
    private scrollBy(i: number, lineHeight: number): void {
        const limit = this.rows.length - Math.trunc(LIST.height / lineHeight) + 1;
        const scroll = this.list.scroll;
        const diff = Math.abs(limit - scroll);
        if (scroll > limit) return;
        if (i > 0) this.list.scroll += diff < i ? diff : i;
        else if (i < 0 && scroll > 0) this.list.scroll += scroll < -i ? -scroll : i;
    }

    /** drawSocialSettingsOptions (:9494-9659). */
    private drawSocial(f: Frame, baseX: number, boxWidth: number, x: number, y0: number): void {
        const {s, model, pointer} = f;
        const flags = model.flags;
        const privacy = model.privacy;
        const o = optionBytes(model);
        const hovered = (rowY: number) =>
            pointer.x > x && pointer.x < x + boxWidth && pointer.y > rowY - 12 && pointer.y < rowY + 4;
        // The security header and three rows, not drawn.
        let y = y0 + 5 + 15 * 3;
        y += 20;
        s.drawString("Privacy settings", 3 + baseX, y, 0, 1);
        y += 15;
        s.drawString(`Allow chat messages: ${blockWords(privacy?.chat ?? 0)}`, 3 + baseX, y, 0xffffff, 1);
        y += 15;
        const priv = privacy?.private ?? 0;
        const privWords = priv === 0 ? "@gre@<on>" : priv === 1 ? "@yel@<friends>" : "@red@<off>";
        s.drawString(`Allow private messages: ${privWords}`, 3 + baseX, y, 0xffffff, 1);
        if (flags.globalFriend && !flags.globalChat) {
            y += 15;
            const blocked = o[OPTION.blockGlobalFriend] === 1;
            s.drawString(`Allow global messages: ${blocked ? "@red@<off>" : "@gre@<on>"}`, 3 + baseX, y, 0xffffff, 1);
        } else if (flags.globalChat && !flags.globalFriend) {
            y += 15;
            const hidden = wordFor(
                ["", "@gre@None", "@red@All", "@or1@Pking", "@ora@General"],
                o[OPTION.blockGlobal],
                "",
            );
            if (hidden !== "") s.drawString(`Hide global messages: ${hidden}`, 3 + baseX, y, 0xffffff, 1);
        }
        y += 15;
        s.drawString(`Allow trade requests: ${blockWords(privacy?.trade ?? 0)}`, 3 + baseX, y, 0xffffff, 1);
        y += 15;
        if (flags.membersWorld) {
            s.drawString(`Allow duel requests: ${blockWords(privacy?.duel ?? 0)}`, 3 + baseX, y, 0xffffff, 1);
        }
        if (!model.tutorial) {
            y += 25;
            if (flags.playerCommands) {
                s.drawString("Display online list", baseX + 3, y, hovered(y) ? 0xffff00 : 0xffffff, 1);
            }
        }
        if (model.party) {
            y += 14;
            s.drawString("Leave Party", baseX + 3, y, hovered(y) ? 0xffff00 : 0xffffff, 1);
        }
        const leave = model.tutorial ? "Skip the tutorial" : model.blackHole ? "Exit the black hole" : null;
        if (leave !== null) {
            const leaveY = 256;
            s.drawString(leave, x, leaveY, hovered(leaveY) ? 0xffff00 : 0xffffff, 1);
        }
        this.drawLogout(f, baseX, boxWidth, x);
    }

    /** drawAndroidSettingsOptions (:10025-10163). */
    private drawAndroid(f: Frame, baseX: number, boxWidth: number, x: number, y: number): void {
        const {s, a, model} = f;
        s.drawString("Android options", 3 + baseX, y, 0, 1);
        this.rows = androidRows(model).map((text, id) => ({text, id}));
        this.drawLogout(f, baseX, boxWidth, x);
        const box = {x: baseX + 1, y: 24 + 36 + 16, ...LIST};
        const entries = this.rows.map((r) => r.text);
        this.selected = drawScrollingList3(s, box, 1, 2, entries, this.list, a.gui("GUIutil:0"), a.gui("GUIutil:1"));
    }

    /** drawGeneralSettingsOptions (:9662-10021). */
    private drawGeneral(f: Frame, baseX: number, boxWidth: number, x: number, y: number, ui: OptionsUi): void {
        const {s, a, model} = f;
        this.rows = this.generalRows(model, ui.overlay);
        s.drawString("Game options", 3 + baseX, y, 0, 1);
        this.drawLogout(f, baseX, boxWidth, x);
        const box = {x: baseX + 1, y: 24 + 36 + 16, ...LIST};
        const entries = this.rows.map((r) => r.text);
        this.selected = drawScrollingList3(s, box, 1, 2, entries, this.list, a.gui("GUIutil:0"), a.gui("GUIutil:1"));
    }

    /** Both tabs' foot (:9642-9658, :10004-10019). */
    private drawLogout(f: Frame, baseX: number, boxWidth: number, x: number): void {
        const {s, pointer} = f;
        let y = 275;
        s.drawString("Always logout when you finish", x, y, 0, 1);
        y += 15;
        const hover = x < pointer.x && x + boxWidth > pointer.x && y - 12 < pointer.y && pointer.y < 4 + y;
        s.drawString("Click here to logout", baseX + 3, y, hover ? 0xffff00 : 0xffffff, 1);
    }

    /** handleGeneralSettingsClicks (:10167-10486), the scaling buttons aside as their rows are. */
    private generalClicks(f: Frame, ui: OptionsUi, width: number, x: number): void {
        const {model, host, pointer} = f;
        if (f.click === 1) {
            const flags = model.flags;
            const o = optionBytes(model);
            const id = this.selected >= 0 ? this.rows[this.selected].id : -1;
            const flip = (position: number, index: number) =>
                host.command({kind: "option", index, value: o[position] === 1 ? 0 : 1});
            const cycle = (position: number, index: number, values: number) =>
                host.command({kind: "option", index, value: (o[position] + 1) % values});
            const {cameraAuto, mouseOne, soundOff} = gameSettings(model);
            if (id === 0) host.command({kind: "setting", setting: "camera", value: cameraAuto ? 0 : 1});
            if (flags.membersWorld && id === 2) {
                host.command({kind: "setting", setting: "sound", value: soundOff ? 0 : 1});
            }
            if (id === 1) host.command({kind: "setting", setting: "mouse", value: mouseOne ? 0 : 1});
            if (flags.customUi && id === 39) flip(OPTION.customUi, 39);
            if (id === 26 && flags.showRoofToggle) flip(OPTION.hideRoofs, 26);
            if (id === 27 && flags.fogToggle) flip(OPTION.hideFog, 27);
            if (id === 42 && flags.undergroundFlickerToggle) flip(OPTION.hideUndergroundFlicker, 42);
            if (id === 8 && flags.groundItemToggle) cycle(OPTION.groundItems, 28, 5);
            if (id === 9 && flags.autoMessageSwitchToggle) flip(OPTION.messageTabSwitch, 29);
            if (id === 10 && flags.sideMenuToggle) {
                const overlay = !ui.overlay;
                ui.setOverlay(overlay);
                host.command({kind: "option", index: 30, value: overlay ? 1 : 0});
            }
            if (id === 11 && flags.killFeed) flip(OPTION.killFeed, 31);
            if (id === 12 && flags.combatStyleToggle) {
                const style = (this.combatStyle(model) + 1) % 4;
                this.chosenStyle = {style, over: model.combatStyle};
                host.command({kind: "combat_style", style});
            }
            if (id === 13 && flags.fightmodeSelectorToggle) cycle(OPTION.fightMenu, 32, 3);
            if (id === 14 && flags.experienceCounterToggle) cycle(OPTION.experienceCounter, 33, 3);
            if (id === 15 && flags.inventoryCountToggle) flip(OPTION.inventoryCount, 34);
            if (id === 20 && flags.hideLoginBox) flip(OPTION.hideLoginBox, 40);
            if (id === 45 && flags.groundItemNames) flip(OPTION.groundItemNames, 45);
            if (flags.batchProgression && id === 24) flip(OPTION.batchProgressBar, 24);
            if (id === 25 && flags.experienceDropsToggle) flip(OPTION.experienceDrops, 25);
            if (flags.npcKillCounters) {
                if (id === 38) flip(OPTION.totalKills, 38);
                if (id === 44) flip(OPTION.recentKills, 44);
            }
            if (flags.clans) {
                if (flags.floatingNametags && id === 16) flip(OPTION.nameClanTag, 35);
                // The clan setting goes as the client's, inverted.
                if (id === 17) host.command({kind: "option", index: 11, value: o[OPTION.clanInvite] === 1 ? 1 : 0});
                if (id === 18) ui.report();
                if (id === 19) {
                    this.partyBlock = !this.partyBlock;
                    host.command({kind: "option", index: 36, value: this.partyBlock ? 1 : 0});
                }
            }
            if (id === 47 && flags.natureRuneProtection) flip(OPTION.natureRuneProtection, 46);
        }
        const y = 275 + 15;
        if (pointer.x > x && width + x > pointer.x && pointer.y > y - 12 && pointer.y < y + 4 && f.click === 1) {
            host.command({kind: "logout"});
        }
    }

    /** handleAndroidSettingsClicks (:10644-10741): the line under the mouse as last drawn, then the logout. */
    private androidClicks(f: Frame, width: number, x: number, y0: number): void {
        const {model, host, pointer} = f;
        if (f.click !== 1) return;
        const option = androidOption(model, this.selected);
        if (option !== null) host.command({kind: "option", ...option});
        const y = y0 + 223;
        if (pointer.x > x && width + x > pointer.x && pointer.y > y - 12 && pointer.y < y + 4) {
            host.command({kind: "logout"});
        }
    }

    /** handleSocialSettingsClicks (:10489-10641): the rows' boxes fall a little below the rows as drawn. */
    private socialClicks(f: Frame, ui: OptionsUi, width: number, x: number, y0: number): void {
        const {model, host, pointer} = f;
        if (f.click !== 1) return;
        const flags = model.flags;
        const o = optionBytes(model);
        const privacy = model.privacy ?? {chat: 0, private: 0, trade: 0, duel: 0};
        const on = (rowY: number) =>
            pointer.x > x && pointer.x < x + width && pointer.y > rowY - 12 && pointer.y < rowY + 4;
        // The security rows (:10493-10514), not taken.
        let y = y0 + 2 * 15 + 5 + 15 + 15;
        y += 17;
        y += 15;
        if (on(y)) host.command({kind: "privacy", setting: "chat", value: (privacy.chat + 1) % 3});
        y += 15;
        if (on(y)) host.command({kind: "privacy", setting: "private", value: (privacy.private + 1) % 3});
        if (flags.globalFriend && !flags.globalChat) {
            y += 15;
            if (on(y)) host.command({kind: "option", index: 41, value: o[OPTION.blockGlobalFriend] === 1 ? 0 : 1});
        }
        if (flags.globalChat && !flags.globalFriend) {
            y += 15;
            if (on(y))
                host.command({
                    kind: "option",
                    index: 9,
                    value: (o[OPTION.blockGlobal] >= 4 ? 0 : o[OPTION.blockGlobal]) + 1,
                });
        }
        y += 15;
        if (on(y)) host.command({kind: "privacy", setting: "trade", value: (privacy.trade + 1) % 3});
        y += 15;
        if (flags.membersWorld && on(y)) {
            host.command({kind: "privacy", setting: "duel", value: ((privacy.duel ?? 0) + 1) % 3});
        }
        if (flags.playerCommands && !model.tutorial) {
            y += 25;
            if (pointer.x > x && pointer.x < x + width && y - 18 < pointer.y && pointer.y < y + 7) {
                host.command({kind: "chat", text: "::onlinelist"});
            }
        }
        if (flags.parties && model.party) {
            y += 14;
            if (pointer.x > x && pointer.x < x + width && y - 5 < pointer.y && pointer.y < y + 10) {
                host.command({kind: "chat", text: "::leaveparty"});
            }
        }
        // The prompt asks first, and the tab closes, C_CUSTOM_UI being off (:10610-10630).
        if ((model.tutorial || model.blackHole) && on(255)) {
            host.command({kind: model.tutorial ? "skip_tutorial" : "exit_black_hole", confirmed: false});
            ui.closeTab();
        }
        y = 290;
        if (pointer.x > x && width + x > pointer.x && pointer.y > y - 12 && pointer.y < y + 4) {
            host.command({kind: "logout"});
        }
    }
}

/** The chat, trade and duel rows' words (:9541-9546): 2 off, 1 friends, any other on. */
function blockWords(v: number): string {
    return v === 2 ? "@red@<off>" : v === 1 ? "@yel@<friends>" : "@gre@<on>";
}
