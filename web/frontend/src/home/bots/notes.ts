// What a script tells its owner (`bot.setStatus`, `bot.log`), put together on the page from the engine's templates and
// values (docs/hosted-engine.md §13): a template's fixed text is the program's, its values the bot's. Markdown, where on,
// is the fixed text's alone, inline (bold, italic, code, strikethrough) and lists; a value is inserted as it is, never
// read as markdown, and nothing is ever HTML. The bot page, the Bots list and the lab show them alike.
import {thousands, wholeThousands} from "@rsc-map-renderer/world3d/numbers.ts";

/** A value between a template's fixed parts: a number, a flag, a text, or a def, named where its JVM knew it. */
export type NoteValue = number | boolean | string | {def: string; id: number; name?: string};

/** A line: a template's index and its values, its fixed parts given, or a text whole. */
export type NoteLine = {t: number; v: NoteValue[]} | {parts: string[]; v: NoteValue[]} | {text: NoteValue};

export interface NoteStatus {
    md: boolean;
    lines: NoteLine[];
}

export interface NoteEntry {
    tick: number;
    md: boolean;
    line: NoteLine;
}

/** A program's templates, each its fixed parts, by index. */
export type Templates = readonly (readonly string[])[];

/** A def's name, by its kind and id; null for none known. */
export type DefNames = (kind: string, id: number) => string | null;

/** The most of a status's lines shown, and of a text value's characters. */
export const STATUS_LINES = 8;
export const VALUE_MOST = 80;

/** A text cut to `VALUE_MOST` characters, ending in "…" where cut. */
export function cutValue(s: string): string {
    const chars = Array.from(s);
    return chars.length <= VALUE_MOST ? s : chars.slice(0, VALUE_MOST - 1).join("") + "…";
}

/** A value as a line shows it: a number with the site's separators, a def by its name. */
export function valueText(v: NoteValue, names: DefNames | null = null): string {
    if (typeof v === "number") return Number.isInteger(v) ? wholeThousands(v) : thousands(v);
    if (typeof v === "boolean") return v ? "true" : "false";
    if (typeof v === "string") return cutValue(v);
    return v.name ?? names?.(v.def, v.id) ?? `${v.def} ${v.id}`;
}

/** A line's fixed parts and values: a text whole is one value between two empty parts. */
export function lineParts(line: NoteLine, templates: Templates | null): {parts: readonly string[]; v: NoteValue[]} {
    if ("text" in line) return {parts: ["", ""], v: [line.text]};
    if ("parts" in line) return {parts: line.parts, v: line.v};
    const parts = templates?.[line.t];
    return {parts: parts?.length === line.v.length + 1 ? parts : line.v.map(() => "").concat(""), v: line.v};
}

/** A line as plain text: its parts and values joined, no markdown read. */
export function lineText(line: NoteLine, templates: Templates | null, names: DefNames | null = null): string {
    const {parts, v} = lineParts(line, templates);
    return parts.map((p, i) => (i < v.length ? p + valueText(v[i], names) : p)).join("");
}

// ---- markdown ----

/** A template's text parsed: plain text, a value's place, a span of one style, or a list's items. */
export type Md =
    | {k: "text"; s: string}
    | {k: "hole"; i: number}
    | {k: "b" | "i" | "code" | "s"; c: Md[]}
    | {k: "br"}
    | {k: "ul"; items: Md[][]};

/** A value's place in a template's joined text: a private-use character and its index. */
const HOLE = 0xe000;

const DELIMS = ["**", "__", "~~", "*", "_", "`"] as const;
const STYLE: Record<(typeof DELIMS)[number], "b" | "i" | "s" | "code"> = {
    "**": "b",
    __: "b",
    "~~": "s",
    "*": "i",
    _: "i",
    "`": "code",
};

/** Text `s` from `from` up to `end`, inline: styles opened and closed, a value's place where its character is. */
function inline(s: string, from: number, end: number): Md[] {
    const out: Md[] = [];
    let text = "";
    const flush = () => {
        if (text !== "") out.push({k: "text", s: text});
        text = "";
    };
    let i = from;
    while (i < end) {
        const c = s.charCodeAt(i);
        if (c >= HOLE && c < HOLE + 0x1000) {
            flush();
            out.push({k: "hole", i: c - HOLE});
            i++;
            continue;
        }
        if (s[i] === "\\" && i + 1 < end && /[\\`*_~\-[\]()#>!]/.test(s[i + 1])) {
            text += s[i + 1];
            i += 2;
            continue;
        }
        const d = DELIMS.find((x) => s.startsWith(x, i));
        if (d) {
            const close = s.indexOf(d, i + d.length);
            // A style holds something, and its delimiters touch it: `* a *` is text.
            if (
                close > i + d.length &&
                close + d.length <= end &&
                !/\s/.test(s[i + d.length]) &&
                !/\s/.test(s[close - 1])
            ) {
                flush();
                const style = STYLE[d];
                const inner = style === "code" ? codeSpan(s, i + d.length, close) : inline(s, i + d.length, close);
                out.push({k: style, c: inner});
                i = close + d.length;
                continue;
            }
            text += d;
            i += d.length;
            continue;
        }
        text += s[i];
        i++;
    }
    flush();
    return out;
}

/** A code span's text as it is, a value's place still one. */
function codeSpan(s: string, from: number, end: number): Md[] {
    const out: Md[] = [];
    let text = "";
    for (let i = from; i < end; i++) {
        const c = s.charCodeAt(i);
        if (c >= HOLE && c < HOLE + 0x1000) {
            if (text !== "") out.push({k: "text", s: text});
            text = "";
            out.push({k: "hole", i: c - HOLE});
        } else text += s[i];
    }
    if (text !== "") out.push({k: "text", s: text});
    return out;
}

const ITEM = /^\s*(?:[-*+]|\d+[.)])\s+/;

/** A template's fixed parts parsed as markdown, their values' places kept: lines, a list's run of items one list. */
export function parseTemplate(parts: readonly string[], md: boolean): Md[] {
    const joined = parts.map((p, i) => (i < parts.length - 1 ? p + String.fromCharCode(HOLE + i) : p)).join("");
    if (!md) {
        const out: Md[] = [];
        let text = "";
        for (const ch of joined) {
            const c = ch.charCodeAt(0);
            if (c >= HOLE && c < HOLE + 0x1000) {
                if (text !== "") out.push({k: "text", s: text});
                text = "";
                out.push({k: "hole", i: c - HOLE});
            } else text += ch;
        }
        if (text !== "") out.push({k: "text", s: text});
        return out;
    }
    const out: Md[] = [];
    let list: Md[][] | null = null;
    joined.split("\n").forEach((line, n) => {
        const item = ITEM.exec(line);
        if (item) {
            if (!list) {
                list = [];
                out.push({k: "ul", items: list});
            }
            list.push(inline(line, item[0].length, line.length));
            return;
        }
        list = null;
        if (n > 0 && out.length > 0 && out[out.length - 1].k !== "ul") out.push({k: "br"});
        out.push(...inline(line, 0, line.length));
    });
    return out;
}

/** Each template parsed once, by its parts and markdown. */
const parsed = new Map<string, Md[]>();

export function parsedTemplate(parts: readonly string[], md: boolean): Md[] {
    const key = (md ? "1" : "0") + JSON.stringify(parts);
    let p = parsed.get(key);
    if (!p) {
        p = parseTemplate(parts, md);
        if (parsed.size > 2000) parsed.clear();
        parsed.set(key, p);
    }
    return p;
}

/** The log entries a bot's engine keeps. */
export const LOG_KEPT = 50;

/** `log` with entries taken in: `whole` for all of them, else those added; the last `LOG_KEPT`. */
export function logWith(log: readonly NoteEntry[], whole: boolean, entries: readonly NoteEntry[]): NoteEntry[] {
    return (whole ? [...entries] : [...log, ...entries]).slice(-LOG_KEPT);
}
