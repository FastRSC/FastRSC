// The client's Report Abuse form (Client_Base orsc/mudclient.java at 273e630b6): the name box (drawPopupReport
// :6991-7087) and the rules' screen that sends packet 206 (handleReportAbuseClick :13793-14098). Line numbers are that
// file's unless a comment names another.
import type {Command} from "./model.ts";
import {INPUT_MAX, typed} from "./prompts.ts";
import type {Surface} from "./surface.ts";

/**
 * The login response the server gives each group (fastrsc's Logins.LOGIN_SUCCESSFUL, by group id), whose low bits the
 * client keeps as m_Ce and m_Oj (:15436-15437).
 */
const LOGIN_RESPONSE = [87, 86, 83, 82, 89, 89, 88, 88, 85, 84, 64, 89];
const USER = 10;

/** The name box's mute line (:6999-7006): 0 none, 1 "Suggest mute" (a player moderator), 2 "Mute player". */
export function muteRank(group: number | null): number {
    const g = group ?? USER;
    const response = (g >= 0 ? LOGIN_RESPONSE.at(g) : undefined) ?? LOGIN_RESPONSE[USER];
    const ce = response & 3;
    const oj = (response >> 2) & 0xf;
    if (ce < 2 && oj < 7) return oj >= 5 ? 1 : 0;
    return 2;
}

/** The rules' columns (:13797-13806): their left edges, first types and rows. */
const COLUMNS = [
    {x: 36, type: 1, rows: 6},
    {x: 186, type: 7, rows: 5},
    {x: 336, type: 12, rows: 3},
];

const LABELS: Record<number, [string, string] | [string]> = {
    1: ["Buying or", "selling an account"],
    7: ["Seriously offensive", "language"],
    12: ["Asking for or providing", "contact information"],
    2: ["Encouraging rule-breaking"],
    8: ["Solicitation"],
    13: ["Breaking real-world laws"],
    3: ["Staff impersonation"],
    9: ["Disruptive behaviour"],
    14: ["Advertising websites"],
    4: ["Macroing or use of bots"],
    10: ["Offensive account name"],
    5: ["Scamming"],
    11: ["Real-life threats"],
    6: ["Exploiting a bug"],
};

const SELECTED = 16744448;

/**
 * The type under `x`, `y`, and where the client's row loop left its y (:13808-13842): the rows' boxes from y 156, the
 * first 30 high and the rest 18, 2 apart; 0 for none.
 */
export function reportTypeAt(x: number, y: number): {type: number; rowsEnd: number} {
    const column = COLUMNS.find((c) => x >= c.x && x < c.x + 140);
    let top = 156;
    if (column === undefined) return {type: 0, rowsEnd: top};
    for (let row = 0; row < 6; row++) {
        const height = row === 0 ? 30 : 18;
        if (y > top - 12 && y < height + top - 12) {
            return {type: row < column.rows ? column.type + row : 0, rowsEnd: top};
        }
        top += 2 + height;
    }
    return {type: 0, rowsEnd: top};
}

/** The form's state, as the client keeps reportAbuse_State and its fields. */
export class ReportAbuse {
    /** 0 closed, 1 the name box, 2 the rules. */
    state = 0;
    /** inputTextCurrent while the form is open. */
    input = "";
    private final = "";
    name = "";
    mute = false;
    /** SERVER_NAME, which the rules' line names. */
    serverName = "Runescape";

    /** Opened from the chat tabs' Report Abuse or the options (no name), or a line's "Report abuse" (its name). */
    open(name: string): void {
        this.final = "";
        this.input = name;
        this.state = 1;
    }

    /** A key while the form is open, which it takes: the name's text, Enter making it final (ORSCApplet.java:829). */
    key(key: string): boolean {
        if (this.state === 0) return false;
        if (key === "Enter") this.final = this.input;
        else this.input = typed(this.input, key, INPUT_MAX);
        return true;
    }

    /** One frame of the open form: its click taken, then drawn; the click left over (0 where the form took it). */
    draw(s: Surface, mx: number, my: number, click: number, rank: number, send: (c: Command) => void): number {
        if (this.state === 1) return this.drawName(s, mx, my, click, rank);
        if (this.state === 2) return this.drawRules(s, mx, my, click, send);
        return click;
    }

    private drawName(s: Surface, mx: number, my: number, click: number, rank: number): number {
        if (this.final.length > 0) {
            this.name = this.final.trim();
            this.state = 2;
            return click;
        }
        const base = s.fontHeight(1);
        const big = s.fontHeight(4);
        const width = 400;
        const height = (rank > 0 ? 5 + base : 0) + 70;
        const gameWidth = s.width;
        const gameHeight = s.height - 12;
        const x = Math.trunc((gameWidth - width) / 2);
        const y = Math.trunc((gameHeight - height) / 2);
        const centre = Math.trunc((gameWidth - 256) / 2) + 128;
        s.drawBox(x, y, width, height, 0);
        s.drawBoxBorder(x, width, y, height, 0xffffff);
        s.drawStringCentered("Enter the name of the player you wish to report:", centre, 5 + y + base, 0xffff00, 1);
        const step = base + 2;
        s.drawStringCentered(this.input + "*", centre, big + y + 5 + step + 3, 0xffffff, 4);
        let lineY = base + big + 8 + y + step + 2;
        const half = Math.trunc(gameWidth / 2);
        if (rank > 0) {
            const line = (this.mute ? "[X]" : "[ ]") + (rank > 1 ? " Mute player" : " Suggest mute");
            const w = s.stringWidth(1, line);
            let colour = 0xffffff;
            if (mx > half - Math.trunc(w / 2) && mx < Math.trunc(w / 2) + half && lineY - base < my && lineY > my) {
                if (click !== 0) {
                    this.mute = !this.mute;
                    click = 0;
                }
                colour = 0xffff00;
            }
            s.drawStringCentered(line, centre, lineY, colour, 1);
            lineY += 10 + base;
        }
        let colour = 0xffffff;
        if (mx > half - 46 && mx < half - 28 && lineY - base < my && lineY > my) {
            if (click !== 0) {
                this.final = this.input;
                click = 0;
            }
            colour = 0xffff00;
        }
        s.drawString("OK", half - 46, lineY, colour, 1);
        colour = 0xffffff;
        if (mx > half + 8 && mx < half + 48 && my > lineY - base && lineY > my) {
            colour = 0xffff00;
            if (click !== 0) {
                click = 0;
                this.state = 0;
            }
        }
        s.drawString("Cancel", half + 8, lineY, colour, 1);
        if (click === 1 && (mx < x || mx > x + width || y > my || y + height < my)) {
            this.state = 0;
            click = 0;
        }
        return click;
    }

    private drawRules(s: Surface, mx: number, my: number, click: number, send: (c: Command) => void): number {
        const {type, rowsEnd} = reportTypeAt(mx, my);
        if (click !== 0 && type !== 0) {
            send({kind: "report_abuse", name: this.name, reason: type, mute: this.mute});
            this.state = 0;
            this.input = "";
            this.final = "";
            return 0;
        }
        if (click !== 0) {
            const end = rowsEnd + 15;
            if (mx < 31 || my < 35 || mx > 481 || my > 310) {
                this.state = 0;
                return 0;
            }
            if (mx > 66 && mx < 446 && my >= end - 15 && my < end + 5) {
                this.state = 0;
                return 0;
            }
        }
        this.drawRulesScreen(s, type, mx, my);
        return 0;
    }

    private drawRulesScreen(s: Surface, type: number, mx: number, my: number): void {
        s.drawBox(31, 35, 450, 275, 0);
        s.drawBoxBorder(31, 450, 35, 275, 0xffffff);
        let y = 50;
        s.drawStringCentered("This form is for reporting players who are breaking our rules", 256, y, 0xffffff, 1);
        y += 15;
        s.drawStringCentered("Using it sends a snapshot of the last 60 seconds of activity to us", 256, y, 0xffffff, 1);
        y += 15;
        s.drawStringCentered("If you misuse this form, you will be banned.", 256, y, SELECTED, 1);
        y += 25;
        const rules = `Click on the most suitable option from the Rules of ${this.serverName}.`;
        s.drawStringCentered(rules, 256, y, 0xffff00, 1);
        y += 15;
        const support = "This will send a report to our Player Support team for investigation.";
        s.drawStringCentered(support, 256, y, 0xffff00, 1);
        y += 18;
        s.drawStringCentered("Honour", 106, y, 0xff0000, 4);
        s.drawStringCentered("Respect", 256, y, 0xff0000, 4);
        s.drawStringCentered("Security", 406, y, 0xff0000, 4);
        y += 18;
        for (let row = 0; row < 6; row++) {
            const height = row === 0 ? 30 : 18;
            for (const c of COLUMNS) {
                if (row >= c.rows) continue;
                if (type === c.type + row) s.drawBox(c.x, y - 12, 140, height, 3158064);
                s.drawBoxBorder(c.x, 140, y - 12, height, 4210752);
            }
            const lines = row === 0 ? 2 : 1;
            for (let line = 0; line < lines; line++) {
                for (const c of COLUMNS) {
                    if (row >= c.rows) continue;
                    const t = c.type + row;
                    const text = LABELS[t][line];
                    s.drawStringCentered(text, c.x + 70, y, type === t ? SELECTED : 0xffffff, 0);
                }
                if (line === 0 && lines === 2) y += 12;
            }
            y += row === 5 ? 18 : 20;
        }
        y += 15;
        const over = mx > 196 && mx < 316 && my > y - 15 && my < 5 + y;
        s.drawStringCentered("Click here to cancel", 256, y, over ? 0xffff00 : 0xffffff, 1);
    }
}
