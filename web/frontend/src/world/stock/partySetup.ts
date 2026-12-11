// The party's setup and its invitation box (Client_Base com/openrsc/interfaces/misc/party/PartyInterface.java and
// Party.java at 273e630b6): opened by the party window's button (Party.showPartySetupInterface, Party.java:114-127) and
// by an invitation (initializeInvite, :886-895), drawn in place of the screens after the bank's (mudclient.java:7535-7536).
// Line numbers are PartyInterface.java's unless a comment names another file.
import type {PartyFound, PartyMember} from "../own/client.ts";
import {drawWrappedCenteredString} from "./dialogs.ts";
import {scrollbar, type ListScroll} from "./panel.ts";
import {INPUT_CHARS, type PartyPromptCommand} from "./prompts.ts";
import type {Frame} from "./screen.ts";
import type {Surface} from "./surface.ts";

const WIDTH = 408;
const HEIGHT = 246 - 25;
const MATE_TABLE = ["Username", "Rank", "HP", "Cb Lvl", "XP Shared"];
/** Party.partyByName and partySettingOptions (Party.java:26-27). */
const RANK_NAMES = ["None", "Owner", "General"];
const SETTING_NAMES = ["Anyone", "Owner", "General+"];
/** PartyResult.partySearchSettings (:926). */
const SEARCH_SETTINGS = ["@gr2@Anyone can join", "@yel@Invite only", "@red@Closed"];
/** rightClickMenu (:59): font 1, titled. */
const MENU_TITLE = "@ora@Choose Option";
const MENU_FONT = 1;
/** The panel's text boxes by their place among its controls, the two lists first (:61-66), which Tab steps through. */
const CONTROLS = 5;
const NAME_FIELD = 2;
const TAG_FIELD = 3;
const SEARCH_FIELD = 4;

/** What the interface asks of the rest of the client. */
export interface PartyUi {
    /** An input box is open (inputX_Action is not ACT_0), so the lists' rows take no hover or click. */
    promptOpen: boolean;
    /** showItemModX for the party's prompts: `focused` draws the text typed. */
    prompt(lines: readonly string[], command: PartyPromptCommand, focused: boolean): void;
    /** showUiTab = 0. */
    closeTab(): void;
    /** The Android client's words: Tap where the PC client's say Click (Config.isAndroid). */
    touch: boolean;
}

/** What the interface reads of the client's party (Party.java). */
export interface PartyModel {
    party: boolean;
    partyLeader: boolean;
    partyMembers: readonly PartyMember[];
    partyCount: number;
    partySettings: readonly number[];
    partyAllowed: readonly boolean[];
    partiesFound: readonly PartyFound[];
    partyInvitation: {by: string; party: string; count: number} | null;
}

type MenuAction = "promote" | "allow_kick" | "allow_invite";

interface TextEntry {
    text: string;
    visible: boolean;
    centred: boolean;
    maxSize: number;
    /** controlUseAlternativeColour: white text, else black. */
    white: boolean;
    x: number;
    y: number;
    width: number;
    height: number;
}

interface List2 extends ListScroll {
    visible: boolean;
    /** controlListCurrentSize. */
    size: number;
    x: number;
    y: number;
    width: number;
    height: number;
}

function list2(): List2 {
    return {scroll: 0, dragging: false, visible: true, size: 0, x: 0, y: 0, width: 0, height: 0};
}

function entry(centred: boolean, maxSize: number, white: boolean): TextEntry {
    return {text: "", visible: true, centred, maxSize, white, x: 0, y: 0, width: 0, height: 0};
}

/** A name of `names` by the client's index, empty past its ends. */
function named(names: readonly string[], i: number): string {
    return i >= 0 && i < names.length ? names[i] : "";
}

/** GraphicsController.drawShadowText (orsc/graphics/two/GraphicsController.java:2209-2221). */
function drawShadowText(s: Surface, text: string, x: number, y: number, colour: number, font: number, centre: boolean) {
    let tx = x;
    let ty = y;
    if (centre) {
        tx -= Math.trunc(s.stringWidth(font, text) / 2);
        ty += Math.trunc(s.fontHeight(font) / 2);
    }
    s.drawString(text, tx - 1, ty, 0x0f0f0f, font);
    s.drawString(text, tx, ty - 1, 0x0f0f0f, font);
    s.drawString(text, tx, ty, colour, font);
}

export class PartySetup {
    visible = false;
    /** partyActiveInterface: 1 the settings, 2 the invitation. */
    activeInterface = 1;
    /** partyActivePanel: 1 the setup, 2 the members, 3 the search, 4 the options. */
    activePanel = 1;
    selectedMate = -1;
    selectedInSearch = -1;
    invitationBy = "";
    /** The partySetupPanel's controls and its focus (a control's index, -1 for none). */
    private readonly guiList = list2();
    private readonly searchList = list2();
    readonly nameField = entry(true, 16, true);
    readonly tagField = entry(true, 5, true);
    readonly searchField = entry(false, 16, false);
    focus = -1;
    /** The panel's mouse as handleMouse last took it (Panel.handleMouse, Panel.java:550-591). */
    private mouse = {x: 0, y: 0, down: 0};
    private lastDown = 0;
    /** rightClickMenu and where it is; menu_visible. */
    private menu: {x: number; y: number; action: MenuAction; labels: readonly string[]} | null = null;
    private menuVisible = false;
    /** readPartys, as sorted by the last frame (Collections.sort, :366). */
    private parties: PartyFound[] = [];
    private partiesFrom: readonly PartyFound[] | null = null;
    private invitationSeen = 0;

    private field(control: number): TextEntry | null {
        if (control === NAME_FIELD) return this.nameField;
        if (control === TAG_FIELD) return this.tagField;
        if (control === SEARCH_FIELD) return this.searchField;
        return null;
    }

    /** Party.showPartySetupInterface (Party.java:114-127): the setup, else a member's list; the name box focused out of a party. */
    open(model: PartyModel): void {
        this.visible = true;
        if (!model.party) {
            this.focus = NAME_FIELD;
            this.activePanel = 1;
        } else {
            this.focus = -1;
            this.activePanel = model.partyLeader ? 1 : 2;
        }
    }

    /** initializeInvite (:886-895): each invitation packet 116 brings opens the invitation box. */
    note(model: PartyModel): void {
        const invitation = model.partyInvitation;
        const count = invitation?.count ?? 0;
        if (count === this.invitationSeen) return;
        this.invitationSeen = count;
        if (invitation === null) return;
        this.invitationBy = invitation.by;
        this.visible = true;
        this.activeInterface = 2;
    }

    /** Panel.handleMouse (Panel.java:550-591), each frame: where the mouse is, the button held and the one pressed. */
    handleMouse(x: number, y: number, down: number, pressed: number): void {
        this.mouse = {x, y, down};
        if (pressed !== 0) this.lastDown = pressed;
    }

    /**
     * runScroll (mudclient.java:18667-18673): the wheel scrolls the search's list on the search, else the members' list.
     */
    wheel(by: number): void {
        this.scrollMethodList(this.activePanel === 3 ? this.searchList : this.guiList, by);
    }

    /**
     * A key (mudclient.java:12619-12623, keyDown :901-909): while a box of the panel has the focus the interface takes
     * every key, typing it only into a shown box of the settings (Panel.keyPress, Panel.java:635-673).
     */
    key(key: string): boolean {
        if (!this.visible) return false;
        const focused = this.field(this.focus);
        if (focused === null) return false;
        if (this.activeInterface !== 1 || !focused.visible) return true;
        const length = focused.text.length;
        if (key === "Backspace" && length > 0) focused.text = focused.text.substring(0, length - 1);
        if (key.length === 1 && length < focused.maxSize && INPUT_CHARS.includes(key)) focused.text += key;
        if (key === "Tab") {
            do {
                this.focus = (this.focus + 1) % CONTROLS;
            } while (this.field(this.focus)?.visible !== true);
        }
        return true;
    }

    /** onRender (:81-92), in place of the screens drawn after the bank's. */
    draw(f: Frame, ui: PartyUi, model: PartyModel): void {
        const {s} = f;
        const x = Math.trunc((s.width - WIDTH) / 2);
        const y = Math.trunc((s.height - 12 - HEIGHT) / 2);
        this.reposition(x, y, model);
        if (this.activeInterface === 1) this.drawMain(f, ui, model, x, y);
        else if (this.activeInterface === 2) this.drawInvite(f, x, y);
    }

    /** reposition (:69-79). */
    private reposition(x: number, y: number, model: PartyModel): void {
        const narrow = this.selectedMate !== -1 && model.partyAllowed[0];
        Object.assign(this.guiList, {x: x + 97, y: y + 49 + 34, width: 307, height: narrow ? 83 : 146});
        Object.assign(this.searchList, {x: x + 100, y: y + 95, width: 307, height: 141});
        Object.assign(this.nameField, {x: x + 201, y: y + 102, width: 174, height: 18});
        Object.assign(this.tagField, {x: x + 201, y: y + 174, width: 174, height: 18});
        Object.assign(this.searchField, {x: x + 95, y: y + 61, width: 174, height: 18});
    }

    private on(f: Frame, x: number, y: number, width: number, height: number): boolean {
        const {x: mx, y: my} = f.pointer;
        return mx >= x && my >= y && mx <= x + width && my <= y + height;
    }

    /** drawPartyMain (:261-359). */
    private drawMain(f: Frame, ui: PartyUi, model: PartyModel, x: number, y: number): void {
        const {s} = f;
        this.guiList.visible = false;
        this.searchList.visible = false;
        this.nameField.visible = false;
        this.tagField.visible = false;
        this.searchField.visible = false;
        s.drawBox(x, y, WIDTH, 15, 0x957357);
        s.drawBoxAlpha(x, y + 15, WIDTH, HEIGHT, 0x1d1711, 192);
        s.drawBoxBorder(x - 1, WIDTH + 2, y - 1, HEIGHT + 42, 0x5f5147);
        s.drawStringCentered("Party Settings", WIDTH / 2 + x, y + 12, 0xe5d8c0, 1);
        s.drawLineHoriz(x, y + 43, WIDTH, 0x6e5d4e);
        const leader = model.partyLeader;
        if (!model.party) {
            this.drawButton(f, x + 3, y + 18, 125, 22, "Party Search", this.activePanel === 3, () => {
                this.activePanel = 3;
                this.resetAll();
                f.host.command({kind: "party_search"});
            });
        } else {
            this.drawButton(f, x + 3, y + 18, 125, 22, "Partymates", this.activePanel === 2, () => {
                this.activePanel = 2;
                this.resetAll();
            });
            this.drawButton(f, x + 3 + (leader ? 256 : 128), y + 18, 146, 22, "Party Stats / Challenges", false, () => {
                this.visible = false;
            });
            if (model.partyAllowed[1] && !leader) {
                this.drawSubmitButton(f, x + 280, y + 18, 125, 22, 15, 1, "Invite Player", false, () =>
                    this.invite(ui),
                );
            }
        }
        if (!model.party || leader) {
            this.drawButton(f, x + 131, y + 18, 125, 22, "Party Setup", this.activePanel === 1, () => {
                this.activePanel = 1;
            });
        } else {
            this.drawButton(f, x + 280, y + 18, 125, 22, "Party Options", this.activePanel === 4, () => {
                this.activePanel = 4;
            });
        }
        if (this.activePanel === 1) this.drawSetup(f, ui, model, x, y);
        else if (this.activePanel === 2) {
            if (model.party) this.drawMates(f, ui, model, x, y);
            else this.activePanel = 1;
        } else if (this.activePanel === 3) {
            if (!model.party) this.drawSearch(f, ui, model, x, y);
        } else if (this.activePanel === 4) this.drawSetup2(f, model, x, y);
        const close = ui.touch ? "Tap here to close" : "Click left mouse button to close";
        this.drawCloseButton(f, x, y + 236, 408, 25, close, () => {
            this.visible = false;
        });
        if (this.menuVisible) this.drawRightClickMenu(f, ui, model);
    }

    /** The prompt of InputXPrompt.partyInvite (InputXPrompt.java:28), the open tab closed (:302-307, :572-577). */
    private invite(ui: PartyUi): void {
        ui.prompt(
            ["Enter the username of the player you want to invite to your party"],
            {kind: "party_invite_name", name: ""},
            true,
        );
        ui.closeTab();
    }

    /** drawPartyMates (:94-220). */
    private drawMates(f: Frame, ui: PartyUi, model: PartyModel, x: number, y: number): void {
        const {s, pointer} = f;
        this.guiList.size = 0;
        this.guiList.visible = true;
        const members: readonly (PartyMember | undefined)[] = model.partyMembers;
        const narrow = this.selectedMate !== -1 && model.partyAllowed[0];
        const newX = x + 4;
        let newY = y + 82;
        let tableBox = x + 5;
        if (narrow) {
            s.drawBoxAlpha(x + 3, y + 60, 402, 109, 0x1d1915, 192);
            s.drawBoxBorder(x + 3, 402, y + 59, 109, 0x5f5147);
        } else {
            s.drawBoxAlpha(x + 3, y + 60, 402, 172, 0x1d1915, 192);
            s.drawBoxBorder(x + 3, 402, y + 59, 172, 0x5f5147);
        }
        for (let i = 0; i < 5; i++) {
            if (i === 0) {
                s.drawBoxAlpha(tableBox, y + 61, 134, 20, 0x432c26, 192);
                s.drawBoxBorder(tableBox, 134, y + 61, 20, 0x4c4445);
                s.drawString(MATE_TABLE[i], tableBox + 4, y + 75, 0xf1f1f1, 1);
            } else {
                s.drawBoxAlpha(tableBox + 135, y + 61, 65, 20, 0x432c26, 192);
                s.drawBoxBorder(tableBox + 135, 65, y + 61, 20, 0x4c4445);
                s.drawString(MATE_TABLE[i], tableBox + 4 + 135, y + 75, 0xf1f1f1, 1);
                tableBox += 66;
            }
        }
        let colour = 0x232220;
        const start = this.guiList.scroll;
        const end = start + (narrow ? 3 : 6);
        let showing = 0;
        for (let i = -1; i < model.partyCount; i++) {
            showing = i + 1;
            if (i >= 500) break;
            this.guiList.size = Math.max(this.guiList.size, i + 2);
            if (i < start || i > end) continue;
            if (model.partyAllowed[0]) {
                const over =
                    pointer.x >= newX &&
                    pointer.y >= newY &&
                    pointer.x <= newX + 384 &&
                    pointer.y <= newY - 5 + 22 &&
                    !ui.promptOpen;
                if (over) {
                    s.drawBoxAlpha(newX + 1, newY, 398, 21, 0x202f39, 192);
                    if (f.click === 1) {
                        this.selectedMate = i;
                        f.click = 0;
                    }
                } else {
                    s.drawBoxAlpha(newX + 1, newY, 398, 21, this.selectedMate === i ? 0x202f39 : colour, 192);
                }
            }
            colour = i % 2 === 0 ? 0x1c1b19 : 0x232220;
            const m = members[i];
            s.drawBoxBorder(newX, 400, newY, 22, 0x343434);
            s.drawColoredString(newX + 3, newY + 16, m?.name ?? "", 2, 0xffffff);
            s.drawColoredString(newX + 3 + 137, newY + 16, named(RANK_NAMES, m?.rank ?? 0), 2, 0xffffff);
            s.drawColoredString(newX + 3 + 135 + 67, newY + 16, `${m?.curHp ?? 0}/${m?.maxHp ?? 0}`, 2, 0xffffff);
            s.drawColoredString(newX + 3 + 135 + 67 + 67, newY + 16, String(m?.level ?? 0), 2, 0xffffff);
            s.drawColoredString(newX + 3 + 135 + 67 * 3, newY + 16, m?.expShared ?? "0", 2, 0xffffff);
            newY += 21;
        }
        const first = members.at(0);
        s.drawString(`Total partymates: (${showing} / 5)`, newX, y + 55, 0xefb063, 0);
        const loot = (first?.shareLoot ?? 0) === 0 ? "Share Loot: @red@OFF" : "Share Loot: @gre@ON";
        s.drawString(loot, newX + 175, y + 55, 0xefb063, 0);
        const exp = (first?.shareExp ?? 0) === 0 ? "Share Exp: @red@OFF" : "Share Exp: @gre@ON";
        s.drawString(exp, newX + 310, y + 55, 0xefb063, 0);
        if (narrow) {
            const name = members.at(this.selectedMate)?.name ?? "";
            s.drawString(`Settings for: ${name}`, newX, y + 180, 0xb39684, 0);
            this.drawSubmitButton(f, newX + 250, y + 194, 130, 28, 18, 1, "Kick user", false, () => {
                ui.prompt([`Are you sure you want to kick ${name} from party?`], {kind: "party_kick", name}, false);
            });
            if (model.partyLeader) {
                this.drawSelectButton(f, x + 25, y + 195, 130, 26, 14, 8, 1, 0, "Rank user", "(right-click)", () => {
                    this.openMenu(f.pointer.x - 10, f.pointer.y - 7, "promote", [
                        "None",
                        "General",
                        "Delegate leadership",
                    ]);
                });
            }
        }
        this.drawPanel(f);
    }

    /** drawInvite (:222-259). */
    private drawInvite(f: Frame, x: number, y: number): void {
        const {s} = f;
        this.guiList.visible = false;
        this.searchList.visible = false;
        const boxWidth = WIDTH - 88;
        s.drawBox(x + 44, y - 10, boxWidth, 20, 0x957357);
        s.drawBoxAlpha(x + 44, y + 10, boxWidth, 138, 0x1d1915, 192);
        s.drawBoxBorder(x + 44, boxWidth, y - 10, 158, 0x5f5147);
        s.drawStringCentered("Party Invitation!", WIDTH / 2 + x, y + 5, 0xe5d8c0, 1);
        s.drawStringCentered(this.invitationBy, WIDTH / 2 + x, y + 28, 0xf1f1f1, 1);
        s.drawStringCentered("Would you like to join this party?", WIDTH / 2 + x, y + 90, 0xf1f1f1, 1);
        const by = this.invitationBy;
        this.drawSubmitButton(f, x + 133, y + 40, 142, 28, 18, 1, "Ignore for 2.5 min", false, () => {
            f.host.command({kind: "ignore_delayed", name: by});
            this.answer(f, "party_decline");
        });
        this.drawSubmitButton(f, x + 55, y + 110, 142, 28, 18, 1, "Accept", false, () =>
            this.answer(f, "party_accept"),
        );
        this.drawSubmitButton(f, x + 211, y + 110, 142, 28, 18, 1, "Decline", false, () =>
            this.answer(f, "party_decline"),
        );
    }

    /** sendPartyAccept and sendPartyDecline (:843-859), then setVisible(false). */
    private answer(f: Frame, kind: "party_accept" | "party_decline"): void {
        f.host.command({kind});
        this.resetAll();
        this.visible = false;
    }

    /** drawPartySearch (:361-495). */
    private drawSearch(f: Frame, ui: PartyUi, model: PartyModel, x: number, y: number): void {
        const {s, pointer} = f;
        this.searchList.size = 0;
        this.searchList.visible = true;
        this.searchField.visible = true;
        if (model.partiesFound !== this.partiesFrom) {
            this.partiesFrom = model.partiesFound;
            this.parties = [...model.partiesFound];
        }
        // A party found carries no name or tag (addParty, :915-917), which the client's filter dereferences (:368-373)
        // and its run loop dies of; here each is drawn as empty (docs/2026-12-09-map-client.md §13.4).
        this.parties.sort((a, b) => (a.points === b.points ? 0 : a.points > b.points ? -1 : 1));
        const term = this.searchField.text;
        const filtered = this.parties.filter(() => "".includes(term.toLowerCase()));
        const newX = x + 4;
        let newY = y + 96;
        const rightX = newX + 355;
        const chosen = this.selectedInSearch !== -1 ? filtered.at(this.selectedInSearch) : undefined;
        if (this.selectedInSearch !== -1) {
            this.focus = -1;
            this.searchField.visible = false;
            const line = () => s.drawLineHoriz(newX, newY - 27, 400, 0x4c4638);
            const row = (label: string, value: string) => {
                newY += 21;
                drawShadowText(s, label, newX + 2, newY - 32, 0xb5dc4f, 1, false);
                s.drawStringCentered(value, rightX, newY - 32, 0xf1f1f1, 1);
                line();
            };
            drawShadowText(s, " <  >", x + 7, newY - 32, 0xfbfbf9, 5, false);
            s.drawLineHoriz(newX, newY - 25, 400, 0x4c4638);
            row("Global Rank:", `#${chosen?.rank ?? 0}`);
            row("Total Points:", String(chosen?.points ?? 0));
            row("Total Members:", `${chosen?.members ?? 0}/15`);
            row("Matches Won:", "0");
            row("Matches Lost:", "0");
            row("Type:", named(SEARCH_SETTINGS, chosen?.canJoin ?? 0));
            this.drawSubmitButton(f, x + 7, newY - 20, 394, 28, 18, 1, "Send Party Request", false, () => undefined);
        } else {
            s.drawString("Search partys:", x + 10, y + 65, 0xb5dc4f, 2);
            this.drawSearchButton(f, x + 90, y + 48, 200, 28, () => {
                this.focus = SEARCH_FIELD;
            });
            s.drawString("Party Points:", x + 330, y + 90, 0xb5dc4f, 0);
            this.drawSubmitButton(f, x + 295, y + 50, 103, 24, 17, 1, "Reset search", false, () => {
                this.focus = SEARCH_FIELD;
                this.searchField.text = "";
            });
            let colour = 0xc2c8c3;
            const start = this.searchList.scroll;
            const end = start + 3;
            const shown = term.length > 0 ? `"${term.toLowerCase()}"` : "ALL";
            for (let i = -1; i < filtered.length; i++) {
                if (i >= 500) break;
                s.drawString(
                    `Displaying search results For: ${shown} (${filtered.length})`,
                    x + 5,
                    y + 90,
                    0xf1f1f1,
                    0,
                );
                this.searchList.size = Math.max(this.searchList.size, i + 2);
                if (i < start || i > end) continue;
                const found = filtered[i];
                const over =
                    pointer.x >= newX &&
                    pointer.y >= newY &&
                    pointer.x <= newX + 389 &&
                    pointer.y <= newY + 32 &&
                    !ui.promptOpen;
                if (over) {
                    s.drawBoxAlpha(newX + 1, newY, 388, 31, 0x90e05b, 192);
                    if (f.click === 1) {
                        this.selectedInSearch = i;
                        f.click = 0;
                    }
                } else {
                    s.drawBoxAlpha(newX + 1, newY, 388, 31, this.selectedInSearch === i ? 0x90e05b : colour, 192);
                }
                colour = i % 2 === 0 ? 0xd9dcd6 : 0xc2c8c3;
                s.drawBoxBorder(newX, 390, newY, 32, 0x716f6c);
                drawShadowText(s, "", x + 7, newY + 15, 0xfbfbf9, 4, false);
                s.drawString(named(SEARCH_SETTINGS, found.canJoin), x + 7, newY + 29, 0xf2a967, 0);
                s.drawString("Members:", x + 250, newY + 12, 0xf1f1f1, 0);
                drawShadowText(s, `${found.members}/ 15`, x + 273, newY + 21, 0xfbfbf9, 0, true);
                s.drawLineVert(x + 320, newY, 0x716f6c, 32);
                drawShadowText(s, `${found.points} pts`, x + 356, newY + 14, 0xfbfbf9, 1, true);
                s.drawString(`${ui.touch ? "Tap" : "Click"} to view details`, x + 120, newY + 29, 0xf1f1f1, 0);
                newY += 35;
            }
        }
        this.drawPanel(f);
    }

    /** The out-of-party form of drawPartySetup and drawPartySetup2 (:588-613, :632-657). */
    private drawCreate(f: Frame, x: number, y: number): void {
        const {s} = f;
        this.nameField.visible = true;
        this.tagField.visible = true;
        s.drawBoxAlpha(x + 2, y + 48, WIDTH - 5, HEIGHT - 37, 0x1d1915, 192);
        s.drawBoxBorder(x + 2, WIDTH - 5, y + 48, HEIGHT - 37, 0x5f5147);
        const centre = WIDTH / 2 + x;
        s.drawStringCentered("Choose a Party Name between 2-16 characters in length.", centre, y + 64, 0xf1f1f1, 2);
        this.drawInputButton(f, x + 14, y + 75, 380, 42, 14, 1, "Party Name:", () => {
            this.focus = NAME_FIELD;
        });
        s.drawStringCentered(
            "Enter your Party Tag between 2-5 characters in length.",
            centre,
            y + 64 + 72,
            0xf1f1f1,
            2,
        );
        this.drawInputButton(f, x + 14, y + 147, 380, 42, 14, 1, "Party Tag:", () => {
            this.focus = TAG_FIELD;
        });
        this.drawSubmitButton(f, x + 132, y + 196, 142, 28, 18, 1, "Submit", false, () => {
            f.host.command({kind: "party_create", name: this.nameField.text, tag: this.tagField.text});
            this.resetAfterCreation();
        });
    }

    /** drawPartySetup (:497-615). */
    private drawSetup(f: Frame, ui: PartyUi, model: PartyModel, x: number, y: number): void {
        const {s} = f;
        if (model.party) {
            const first = model.partyMembers.at(0);
            s.drawBoxAlpha(x + 3, y + 48, 196, 184, 0x1d1915, 192);
            s.drawBoxBorder(x + 3, 196, y + 48, 184, 0x5f5147);
            s.drawBoxAlpha(x + 3 + 196 + 10, y + 48, 196, 184, 0x1d1915, 192);
            s.drawBoxBorder(x + 3 + 196 + 10, 196, y + 48, 184, 0x5f5147);
            this.drawSubmitButton(f, x + 9, y + 59, 184, 32, 14, 1, "Share Loot", false, () => {
                f.host.command({kind: "chat", text: "::shareloot"});
            });
            const loot = (first?.shareLoot ?? 0) > 0 ? "Yes " : "No";
            drawWrappedCenteredString(s, loot, x + 98, y + 86, 184, 1, 0xd9cd98, false);
            const kick = named(SETTING_NAMES, model.partySettings[0]);
            this.drawSelectButton(f, x + 9, y + 96, 184, 32, 14, 14, 1, 1, "Who can kick in party?", kick, () => {
                this.openMenu(f.pointer.x - Math.trunc(x / 2), f.pointer.y - 7, "allow_kick", SETTING_NAMES);
            });
            const invite = named(SETTING_NAMES, model.partySettings[1]);
            this.drawSelectButton(
                f,
                x + 9,
                y + 133,
                184,
                32,
                14,
                14,
                1,
                1,
                "Who can invite into party?",
                invite,
                () => {
                    this.openMenu(f.pointer.x - Math.trunc(x / 2), f.pointer.y - 7, "allow_invite", SETTING_NAMES);
                },
            );
            this.drawSubmitButton(f, x + 9, y + 170, 184, 32, 14, 1, "Share Exp", false, () => {
                f.host.command({kind: "chat", text: "::shareexp"});
            });
            const exp = (first?.shareExp ?? 0) > 0 ? "Yes " : "No";
            drawWrappedCenteredString(s, exp, x + 98, y + 197, 184, 1, 0xd9cd98, false);
            const hint = "Right-click on a box to change options.";
            drawWrappedCenteredString(s, hint, x + 101, y + 214, 175, 0, 0xd9cd98, false);
            this.drawSubmitButton(f, x + 235, y + 54, 146, 28, 18, 1, "Invite to Party", false, () => this.invite(ui));
            s.drawLineHoriz(x + 210, y + 87, 194, 0x5f5147);
            this.drawSubmitButton(f, x + 235, y + 92, 146, 28, 18, 1, "Leave Party", false, () => this.leave(f));
            s.drawLineHoriz(x + 210, y + 125, 194, 0x5f5147);
        } else {
            this.drawCreate(f, x, y);
        }
        this.drawPanel(f);
    }

    /** drawPartySetup2 (:617-659): a member's options. */
    private drawSetup2(f: Frame, model: PartyModel, x: number, y: number): void {
        const {s} = f;
        if (model.party) {
            s.drawBoxAlpha(x + 3 + 196 + 10, y + 48, 196, 184, 0x1d1915, 192);
            s.drawBoxBorder(x + 3 + 196 + 10, 196, y + 48, 184, 0x5f5147);
            this.drawSubmitButton(f, x + 235, y + 54, 146, 28, 18, 1, "Leave Party", false, () => this.leave(f));
            s.drawLineHoriz(x + 210, y + 87, 194, 0x5f5147);
        } else {
            this.drawCreate(f, x, y);
        }
        this.drawPanel(f);
    }

    /** Leave Party: the command `::leaveparty` (sendCommandString, mudclient.java:15949-15954), then setVisible(false). */
    private leave(f: Frame): void {
        f.host.command({kind: "chat", text: "::leaveparty"});
        this.visible = false;
    }

    /** drawCloseButton (:661-676): no hover or click while the menu is open. */
    private drawCloseButton(
        f: Frame,
        x: number,
        y: number,
        width: number,
        height: number,
        text: string,
        handler: () => void,
    ) {
        const {s} = f;
        let colour = 0x957357;
        if (this.on(f, x, y, width, height) && !this.menuVisible) {
            colour = 0x442c13;
            if (f.click === 1) {
                handler();
                f.click = 0;
            }
        }
        s.drawBoxAlpha(x, y, width, height, colour, 255);
        s.drawLineHoriz(x, y, width, 0x5f5147);
        s.drawString(
            text,
            x + (Math.trunc(width / 2) - Math.trunc(s.stringWidth(1, text) / 2)),
            y + Math.trunc(height / 2) + 5,
            0xffffff,
            1,
        );
    }

    /** drawButton (:678-695): measured in font 1, drawn in font 2. */
    private drawButton(
        f: Frame,
        x: number,
        y: number,
        width: number,
        height: number,
        text: string,
        checked: boolean,
        handler: () => void,
    ): void {
        const {s} = f;
        let colour = checked ? 0x332a22 : 0x231b15;
        if (this.on(f, x, y, width, height)) {
            if (!checked) colour = 0x2a221b;
            if (f.click === 1) {
                handler();
                f.click = 0;
            }
        }
        s.drawBoxAlpha(x, y, width, height, colour, 255);
        s.drawBoxBorder(x, width, y, height, 0xa68b71);
        s.drawString(
            text,
            x + (Math.trunc(width / 2) - Math.trunc(s.stringWidth(1, text) / 2)),
            y + Math.trunc(height / 2) + 5,
            0xe3cccf,
            2,
        );
    }

    /** drawInputButton (:697-712). */
    private drawInputButton(
        f: Frame,
        x: number,
        y: number,
        width: number,
        height: number,
        textY: number,
        font: number,
        text: string,
        handler: () => void,
    ): void {
        const {s} = f;
        if (this.on(f, x, y, width, height) && f.click === 1) {
            handler();
            f.click = 0;
        }
        s.drawBoxAlpha(x, y, width, height, 0x3d3428, 255);
        s.drawBoxBorder(x, width, y, height, 0x777775);
        s.drawString(
            text,
            x + (Math.trunc(width / 2) - Math.trunc(s.stringWidth(1, text) / 2)),
            y + textY,
            0xe3cccf,
            font,
        );
    }

    /** drawSearchButton (:714-724). */
    private drawSearchButton(f: Frame, x: number, y: number, width: number, height: number, handler: () => void): void {
        const {s} = f;
        if (this.on(f, x, y, width, height) && f.click === 1) {
            handler();
            f.click = 0;
        }
        s.drawBoxAlpha(x, y, width, height, 0xfbfcfe, 255);
        s.drawBoxBorder(x, width, y, height, 0x080809);
    }

    /** drawSelectButton (:726-741): taken by the right button. */
    private drawSelectButton(
        f: Frame,
        x: number,
        y: number,
        width: number,
        height: number,
        textY: number,
        secondY: number,
        font: number,
        secondFont: number,
        text: string,
        second: string,
        handler: () => void,
    ): void {
        const {s} = f;
        if (this.on(f, x, y, width, height) && f.click === 2) {
            handler();
            f.click = 0;
        }
        s.drawBoxAlpha(x, y, width, height, 0x4f4841, 255);
        s.drawBoxBorder(x, width, y, height, 0x7c6c5c);
        s.drawBoxBorder(x - 1, width + 2, y - 1, height + 2, 0x060607);
        s.drawString(
            text,
            x + (Math.trunc(width / 2) - Math.trunc(s.stringWidth(1, text) / 2)),
            y + textY - 2,
            0xea9f59,
            font,
        );
        s.drawStringCentered(second, x + Math.trunc(width / 2), y + textY + secondY, 0xf1f1f1, secondFont);
    }

    /** drawSubmitButton (:743-757). */
    private drawSubmitButton(
        f: Frame,
        x: number,
        y: number,
        width: number,
        height: number,
        textY: number,
        font: number,
        text: string,
        checked: boolean,
        handler: () => void,
    ): void {
        const {s} = f;
        let colour = 0x403020;
        if (this.on(f, x, y, width, height)) {
            if (!checked) colour = 0x423d2d;
            if (f.click === 1) {
                handler();
                f.click = 0;
            }
        }
        s.drawBoxAlpha(x, y, width, height, colour, 255);
        s.drawBoxBorder(x, width, y, height, 0x474745);
        s.drawString(
            text,
            x + (Math.trunc(width / 2) - Math.trunc(s.stringWidth(1, text) / 2)),
            y + textY,
            0xff9530,
            font,
        );
    }

    /** A select button's menu (:199-216, :521-557): recalculateSize(0), then its lines. */
    private openMenu(x: number, y: number, action: MenuAction, labels: readonly string[]): void {
        this.menu = {x, y, action, labels};
        this.menuVisible = true;
    }

    /** Menu.calculateMenuWidth (orsc/graphics/gui/Menu.java:151-176): the title's line and each item's "label ". */
    private menuSize(s: Surface, labels: readonly string[]): {width: number; height: number} {
        const lineHeight = s.fontHeight(MENU_FONT) + 1;
        let width = 5 + s.stringWidth(MENU_FONT, MENU_TITLE);
        for (const label of labels) width = Math.max(width, 5 + s.stringWidth(MENU_FONT, `${label} `));
        return {width, height: lineHeight * (1 + labels.length)};
    }

    /**
     * drawRightClickMenu (:759-798) with Menu.process (Menu.java:299-353): the pointer more than 10 px off the menu
     * puts it down; a click on a line chooses it, the line's number the rank or the setting.
     */
    private drawRightClickMenu(f: Frame, ui: PartyUi, model: PartyModel): void {
        const menu = this.menu;
        if (menu === null) return;
        const {s, pointer} = f;
        const {width, height} = this.menuSize(s, menu.labels);
        if (
            menu.x - 10 > pointer.x ||
            pointer.y < menu.y - 10 ||
            pointer.x > menu.x + width + 10 ||
            pointer.y > 10 + height + menu.y
        ) {
            this.menuVisible = false;
            return;
        }
        const lineHeight = s.fontHeight(MENU_FONT) + 1;
        const lineAt = (): number => {
            let lineY = lineHeight + menu.y - 3;
            const inside = (top: number) =>
                menu.x < pointer.x && pointer.y > top && pointer.y < lineY + 3 && pointer.x < menu.x + width;
            if (inside(lineY + 3 - lineHeight)) return -2;
            for (let i = 0; i < menu.labels.length; i++) {
                lineY += lineHeight;
                if (inside(3 + lineY - lineHeight)) return i;
            }
            return -1;
        };
        let chosen = -1;
        if (f.click !== 0) chosen = lineAt();
        if (chosen >= 0) {
            f.click = 0;
            this.menuVisible = false;
            const name = model.partyMembers.at(this.selectedMate)?.name ?? "";
            if (menu.action === "promote") {
                if (chosen === 1) chosen = 2;
                else if (chosen === 2) {
                    const lines = [`Are you sure you want to give ${name} the leadership?`];
                    ui.prompt(lines, {kind: "party_rank", name, rank: 1}, false);
                    return;
                }
                f.host.command({kind: "party_rank", name, rank: chosen});
            } else {
                f.host.command({kind: "party_setting", setting: menu.action === "allow_kick" ? 0 : 1, state: chosen});
            }
        }
        // Menu.render (Menu.java:398): the box, the title, each line yellow under the pointer.
        s.drawBoxAlpha(menu.x, menu.y, width, height, 0xd0d0d0, 160);
        let lineY = lineHeight + menu.y - 3;
        s.drawString(MENU_TITLE, 2 + menu.x, lineY, 0xffff, MENU_FONT);
        for (const label of menu.labels) {
            lineY += lineHeight;
            const over =
                menu.x < pointer.x &&
                pointer.y > 3 + lineY - lineHeight &&
                pointer.y < 3 + lineY &&
                menu.x + width > pointer.x;
            s.drawString(`${label} `, menu.x + 2, lineY, over ? 0xffff00 : 0xffffff, MENU_FONT);
        }
    }

    /** resetAll (:808-812). */
    private resetAll(): void {
        this.activeInterface = 1;
        this.selectedMate = -1;
        this.selectedInSearch = -1;
    }

    /** resetAfterCreation (:814-821). */
    private resetAfterCreation(): void {
        this.activeInterface = 1;
        this.nameField.text = "";
        this.tagField.text = "";
        this.searchField.text = "";
        this.searchField.visible = false;
        this.focus = -1;
    }

    /** Panel.scrollMethodList (Panel.java:1320-1335), the list's lines of font 1. */
    private scrollMethodList(list: List2, by: number): void {
        const limit = list.size - Math.trunc(list.height / 14);
        const diff = Math.abs(limit - list.scroll);
        if (list.scroll > limit) return;
        if (by > 0) list.scroll += diff < by ? diff : by;
        else if (by < 0 && list.scroll > 0) list.scroll += list.scroll < -by ? -list.scroll : by;
    }

    /**
     * Panel.drawPanel (Panel.java:409-485) of the interface's controls in their order: each shown list (its entries
     * empty, so only its scrollbar, renderScrollingList2 :1066-1155), then each shown box (renderTextEntry :1193-1229).
     */
    private drawPanel(f: Frame): void {
        const {s, a} = f;
        for (const list of [this.guiList, this.searchList]) {
            if (!list.visible) continue;
            const lines = Math.trunc(list.height / s.fontHeight(1));
            if (list.scroll > list.size - lines) list.scroll = list.size - lines;
            if (list.scroll < 0) list.scroll = 0;
            if (list.size > lines) {
                scrollbar(s, list, list.size, lines, list, this.mouse, a.gui("GUIutil:0"), a.gui("GUIutil:1"));
            }
        }
        for (const control of [NAME_FIELD, TAG_FIELD, SEARCH_FIELD]) {
            const e = this.field(control);
            if (e?.visible !== true) continue;
            const {x: mx, y: my} = this.mouse;
            const half = Math.trunc(e.height / 2);
            let x = e.x;
            if (!e.centred) {
                if (this.lastDown === 1 && x <= mx && e.y - half <= my && mx <= x + e.width && half + e.y >= my) {
                    this.focus = control;
                }
            } else {
                const across = Math.trunc(e.width / 2);
                if (
                    this.lastDown === 1 &&
                    x - across <= mx &&
                    my >= e.y - half &&
                    across + x >= mx &&
                    my <= e.y + half
                ) {
                    this.focus = control;
                }
                x -= Math.trunc(s.stringWidth(3, e.text) / 2);
            }
            const text = this.focus === control ? `${e.text}*` : e.text;
            s.drawColoredString(x, Math.trunc(s.fontHeight(3) / 3) + e.y, text, 3, e.white ? 0xffffff : 0);
        }
        this.lastDown = 0;
    }
}
