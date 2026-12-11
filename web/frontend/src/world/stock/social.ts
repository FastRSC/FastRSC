// The friends and options panels (docs/2026-12-09-map-client.md §13.4), as Client_Base's mudclient draws them with
// C_CUSTOM_UI off, clans off and authenticSettings on (orsc/mudclient.java; line numbers are that file's).
import {CustomSettings, type OptionsUi} from "./customSettings.ts";
import type {Friend, Ignore} from "./model.ts";
import {drawScrollingList, type ListScroll} from "./panel.ts";
import type {Frame} from "./screen.ts";
import {rgb, type Surface} from "./surface.ts";

const LIGHT = rgb(220, 220, 220);
const DARK = rgb(160, 160, 160);

/**
 * The world bytes the server sends the 140 to 204 families for a friend on the viewer's world: 99, and 255 to the 203
 * client and in every 203 and 204 list (ActionSender.java:512, :604). The 38 and 69 families are sent a status
 * instead, 2 on the viewer's world and 1 on another (Payload69Generator.java:392): theirs is `[2]`.
 */
export const SAME_WORLD: readonly number[] = [99, 255];

/**
 * A friend's onlineStatus bits as Client_Base holds them (PacketHandler.java:821): 4 online, 2 on this world. The
 * custom client's world is a name, which the server sends only with both bits (ActionSender.java:585, :633); a world
 * number is this world when it is one of `sameWorld`.
 */
export function friendStatus(f: Friend, sameWorld: readonly number[] = SAME_WORLD): number {
    if (!f.online) return 0;
    if (typeof f.world === "number" && !sameWorld.includes(f.world)) return 4;
    return 6;
}

/** The colour a friend's name is drawn in (:8514): green on this world, yellow on another, red offline. */
export function friendColour(status: number): "@gre@" | "@yel@" | "@red@" {
    if ((status & 2) !== 0) return "@gre@";
    if ((status & 4) !== 0) return "@yel@";
    return "@red@";
}

/**
 * The friends in the client's order (sortOnlineFriendsList, :16296): its bubble sort moves a friend on this world, then
 * one online, ahead of the rest, keeping their order otherwise.
 */
export function sortFriends(friends: readonly Friend[], sameWorld: readonly number[] = SAME_WORLD): Friend[] {
    return friends
        .map((f, i) => ({f, i, status: friendStatus(f, sameWorld)}))
        .sort((p, q) => q.status - p.status || p.i - q.i)
        .map((e) => e.f);
}

/** " (formerly X)" for a name renamed, as the hover lines add it (:2543-2554, :2563-2572). */
function formerly(formerName: string | undefined): string {
    return formerName !== undefined && formerName.length > 0 ? ` (formerly ${formerName})` : "";
}

/** The top-left line over a hovered friend (createTopMouseMenu, :2529-2557). */
export function friendHoverLine(f: Friend, status: number, remove: boolean): string {
    if (remove) return `Click to remove ${f.name}${formerly(f.formerName)}`;
    if ((status & 4) === 0) return `${f.name}${formerly(f.formerName)} is offline`;
    const on = typeof f.world === "string" ? ` on ${f.world}` : "";
    return `Click to message ${f.name}${formerly(f.formerName)}${on}`;
}

/** The top-left line over a hovered ignored name (:2559-2574). */
export function ignoreHoverLine(i: Ignore, remove: boolean): string {
    return `${remove ? "Click to remove" : "Ignoring"} ${i.name}${formerly(i.formerName)}`;
}

/** A name cut to 120 pixels of font 1 with "..." (:8527). */
function fitName(s: Surface, name: string): string {
    let shown = name;
    for (let cut = 1; s.stringWidth(1, shown) > 120; cut++) shown = name.substring(0, name.length - cut) + "...";
    return shown;
}

/** drawUiTab5 (:8435): the Friends and Ignore tabs. */
export class FriendsTab {
    /** panelSocialTab: 0 Friends, 2 Ignore. */
    socialTab = 0;
    /** One list for both tabs, reset to the top on switching (Panel.resetList, Panel.java:1251). */
    private readonly list: ListScroll = {scroll: 0, dragging: false};

    private readonly sameWorld: readonly number[];

    /** `sameWorld`: the watched character's family's world bytes for this world ({@link SAME_WORLD}). */
    constructor(sameWorld: readonly number[] = SAME_WORLD) {
        this.sameWorld = sameWorld;
    }

    /** One frame; `mustDrawMenu` false while a menu is open, which leaves the pointer to it (:7657). */
    draw(f: Frame, mustDrawMenu = true): void {
        const {s, a, model, pointer} = f;
        const x = s.width - 199;
        const y = 36;
        const width = 196;
        const height = 182;
        const maxWidth = s.width - 23;
        const minWidth = s.width - 83;
        s.drawSprite(a.gui("GUI:5"), x - 49, 3);
        s.drawBoxAlpha(x, y, width / 2, 24, this.socialTab === 0 ? LIGHT : DARK, 128);
        s.drawBoxAlpha(x + width / 2, y, width / 2, 24, this.socialTab === 0 ? DARK : LIGHT, 128);
        s.drawBoxAlpha(x, y + 24, width, height - 24, LIGHT, 128);
        s.drawLineHoriz(x, y + 24, width, 0);
        s.drawLineVert(x + width / 2, y, 0, 24);
        s.drawLineHoriz(x, y + height - 16, width, 0);
        s.drawStringCentered("Friends", x + width / 4, y + 16, 0, 4);
        s.drawStringCentered("Ignore", x + width / 4 + width / 2, y + 16, 0, 4);

        const friends = sortFriends(model.friends, this.sameWorld);
        const remove = `~${s.width - 73}~@whi@Remove         WWWWWWWWWW`;
        const entries =
            this.socialTab === 0
                ? friends.map((fr) => friendColour(friendStatus(fr, this.sameWorld)) + fitName(s, fr.name) + remove)
                : model.ignores.map((i) => "@yel@" + fitName(s, i.name) + remove);
        // The social panel's list (:17728, repositioned at :11631).
        const box = {x, y: y + 40, width: 196, height: 126, font: 1, alternativeColour: true};
        const up = a.gui("GUIutil:0");
        const down = a.gui("GUIutil:1");
        const index = drawScrollingList(s, box, entries, this.list, pointer, up, down);

        const hovered = index >= 0 && pointer.x < maxWidth ? index : -1;
        const onRemove = pointer.x > minWidth;
        const addHover =
            x < pointer.x && pointer.x < x + width && pointer.y > y + height - 16 && pointer.y < y + height;
        const addColour = addHover ? 0xffff00 : 0xffffff;
        if (this.socialTab === 0) {
            s.drawStringCentered("Click a name to send a message", x + width / 2, y + 35, 0xffffff, 1);
            s.drawStringCentered("Click here to add a friend", x + width / 2, y + height - 3, addColour, 1);
        } else {
            s.drawStringCentered("Blocking messages from:", x + width / 2, y + 35, 0xffffff, 1);
            s.drawStringCentered("Click here to add a name", x + width / 2, y + height - 3, addColour, 1);
        }
        if (!mustDrawMenu) return;

        // The top-left line createTopMouseMenu draws for this panel (:2529-2577), before the menu's own.
        let line: string | null = null;
        if (hovered >= 0 && this.socialTab === 0) {
            const fr = friends[hovered];
            line = friendHoverLine(fr, friendStatus(fr, this.sameWorld), onRemove);
        } else if (hovered >= 0) {
            line = ignoreHoverLine(model.ignores[hovered], onRemove);
        }
        if (line !== null) s.drawString(line, 6, 14, 0xffff00, 1);

        const rx = pointer.x - x;
        const ry = pointer.y - y;
        if (rx >= 0 && ry >= 0 && rx < 196 && ry <= 24 && f.click === 1) {
            if (rx < 98 && this.socialTab === 2) this.switchTo(0);
            else if (rx > 98 && this.socialTab === 0) this.switchTo(2);
            f.click = 0;
            return;
        }
        // The panel takes every click on it (:8765-8815).
        if (!(rx >= 0 && ry >= 0 && rx < 196 && ry < 225)) return;
        if (f.click === 1 && hovered >= 0) {
            if (this.socialTab === 0) {
                const fr = friends[hovered];
                if (onRemove) f.host.command({kind: "friend_remove", name: fr.name});
                else if ((friendStatus(fr, this.sameWorld) & 4) !== 0) f.host.command({kind: "message", name: fr.name});
            } else if (onRemove) {
                f.host.command({kind: "ignore_remove", name: model.ignores[hovered].name});
            }
        }
        if (ry > 166 && f.click === 1) f.host.command({kind: this.socialTab === 0 ? "friend_add" : "ignore_add"});
        f.click = 0;
    }

    private switchTo(tab: number): void {
        this.socialTab = tab;
        this.list.scroll = 0;
    }
}

/**
 * drawUiTabOptions (:9311) with authenticSettings: drawAuthenticSettingsOptions (:10743) and
 * handleAuthenticSettingsClicks (:10903). The account is the website's, as every fastrsc player's is, so the security
 * settings are left out and their rows left blank (websiteAccount, :14494).
 */
export class OptionsTab {
    /**
     * The panel where the realm sends custom options, and always on touch, as the Android client draws it
     * (authenticSettings off, PacketHandler.java:1329-1341).
     */
    readonly custom = new CustomSettings();

    /** One frame; `mustDrawMenu` false while a menu is open, which leaves the pointer to it (:7657). */
    draw(f: Frame, mustDrawMenu: boolean, ui: OptionsUi): void {
        if (ui.android || !f.model.flags.authenticSettings) {
            this.custom.draw(f, mustDrawMenu, ui);
            return;
        }
        const {s, a, model, pointer} = f;
        const baseX = s.width - 199;
        const width = 196;
        s.drawSprite(a.gui("GUI:6"), baseX - 49, 3);
        s.drawBoxAlpha(baseX, 36, width, 65, rgb(181, 181, 181), 160);
        s.drawBoxAlpha(baseX, 101, width, 65, rgb(201, 201, 201), 160);
        s.drawBoxAlpha(baseX, 166, width, 95, rgb(181, 181, 181), 160);
        const leave = model.tutorial ? "Skip the tutorial" : model.blackHole ? "Exit the black hole" : null;
        s.drawBoxAlpha(baseX, 261, width, leave !== null ? 55 : 40, rgb(201, 201, 201), 160);

        // The client's own values until the server sends its (:584, :585, :71, :638-641).
        const cameraAuto = (model.settings?.camera ?? 1) === 1;
        const mouseOne = (model.settings?.mouse ?? 0) === 1;
        const soundOff = (model.settings?.sound ?? 1) === 1;
        const privacy = model.privacy;
        const chat = privacy?.chat ?? 0;
        const priv = privacy?.private ?? 0;
        const trade = privacy?.trade ?? 0;
        const duel = privacy?.duel ?? 0;
        const members = model.flags.membersWorld;

        const x = baseX + 3;
        let y = 36 + 15;
        s.drawString("Game options - click to toggle", x, y, 0, 1);
        y += 15;
        s.drawString(`@whi@Camera angle mode - ${cameraAuto ? "@gre@Auto" : "@red@Manual"}`, x, y, 0, 1);
        y += 15;
        s.drawString(`@whi@Mouse buttons - ${mouseOne ? "@red@One" : "@gre@Two"}`, x, y, 0, 1);
        y += 15;
        if (members) s.drawString(`@whi@Sound effects - ${soundOff ? "@red@off" : "@gre@on"}`, x, y, 0, 1);
        // The security settings' header and three rows, not drawn (:10773-10809).
        y += 15 + 5 + 15 * 3;
        y += 20;
        s.drawString("Privacy settings. May be applied to all", x, y, 0, 1);
        y += 15;
        s.drawString("people including those on your friends list", x, y, 0, 1);
        y += 15;
        s.drawString(`Allow chat messages: ${allow(chat)}`, x, y, 0xffffff, 1);
        y += 15;
        s.drawString(`Allow private messages: ${allowPrivate(priv)}`, x, y, 0xffffff, 1);
        y += 15;
        s.drawString(`Allow trade requests: ${allow(trade)}`, x, y, 0xffffff, 1);
        y += 15;
        if (members) s.drawString(`Allow duel requests: ${allow(duel)}`, x, y, 0xffffff, 1);
        const hovered = (rowY: number) =>
            x < pointer.x && x + width > pointer.x && rowY - 12 < pointer.y && pointer.y < 4 + rowY;
        if (leave !== null) {
            y += 20;
            s.drawString(leave, x, y, hovered(y) ? 0xffff00 : 0xffffff, 1);
        }
        const leaveY = y;
        y += 20;
        s.drawString("Always logout when you finish", x, y, 0, 1);
        y += 15;
        s.drawString("Click here to logout", x, y, hovered(y) ? 0xffff00 : 0xffffff, 1);
        const logoutY = y;

        if (!mustDrawMenu) return;
        const rx = pointer.x - baseX;
        const ry = pointer.y - 36;
        if (!(rx >= 0 && ry >= 0 && rx < 196 && ry < 295)) return;
        if (f.click === 1) {
            // The rows' hit boxes are 184 wide, where the logout's hover is 196 (:9413).
            const row = (rowY: number): boolean =>
                pointer.x > x && pointer.x < x + 184 && pointer.y > rowY - 12 && pointer.y < rowY + 4;
            // Each setting's byte as packet 111 carries it (:10912): 1 for auto, one button, sound effects off.
            if (row(66)) f.host.command({kind: "setting", setting: "camera", value: cameraAuto ? 0 : 1});
            if (row(81)) f.host.command({kind: "setting", setting: "mouse", value: mouseOne ? 0 : 1});
            if (members && row(96)) f.host.command({kind: "setting", setting: "sound", value: soundOff ? 0 : 1});
            const privacyRows = [
                ["chat", chat, 211, true],
                ["private", priv, 226, true],
                ["trade", trade, 241, true],
                ["duel", duel, 256, members],
            ] as const;
            for (const [setting, value, rowY, shown] of privacyRows) {
                // The client steps 0 on, 1 friends, 2 off (:10971).
                if (shown && row(rowY)) f.host.command({kind: "privacy", setting, value: (value + 1) % 3});
            }
            // Skip the tutorial and Exit the black hole ask first, the tab closed (:11006-11022).
            if (leave !== null && row(leaveY)) {
                f.host.command({kind: model.tutorial ? "skip_tutorial" : "exit_black_hole", confirmed: false});
                ui.closeTab();
            }
            if (row(logoutY)) f.host.command({kind: "logout"});
        }
        f.click = 0;
    }
}

/** A privacy setting's value as drawAuthenticSettingsOptions words it (:10831): any but 1 and 2 is on. */
function allow(value: number): string {
    if (value === 2) return "@red@<off>";
    if (value === 1) return "@yel@<friends>";
    return "@gre@<on>";
}

/** The private messages' value (:10841): any but 0 and 1 is off. */
function allowPrivate(value: number): string {
    if (value === 0) return "@gre@<on>";
    if (value === 1) return "@yel@<friends>";
    return "@red@<off>";
}
