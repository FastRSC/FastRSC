// Adding an import to a script: what the editor's completions and quick fixes do for a name it has not imported.

import {BUILTINS, COMMANDS, DONE_TYPES, ENDS, TYPES} from "./api.ts";
import {BOT_MODULE, LIBRARY_MODULE} from "./names.ts";

/** A name a script may import: from which module, and whether it is a type. */
export interface Export {
    name: string;
    from: string;
    type: boolean;
}

/** What the two modules export: `bot`, the commands, done and WARNING, and the types; the library's functions. */
export function exportsOf(workflows: readonly string[]): Export[] {
    return [
        {name: "bot", from: BOT_MODULE, type: false},
        ...[...Object.keys(COMMANDS), ...Object.keys(ENDS), ...DONE_TYPES, ...Object.keys(BUILTINS)].map((name) => ({
            name,
            from: BOT_MODULE,
            type: false,
        })),
        ...[...TYPES].map((name) => ({name, from: BOT_MODULE, type: true})),
        ...workflows.map((name) => ({name, from: LIBRARY_MODULE, type: false})),
    ];
}

/** Text replacing `at`..`end`. */
export interface TextEdit {
    at: number;
    end: number;
    text: string;
}

const importOf = (from: string) =>
    new RegExp(`^import \\{([^}]*)\\} from "${from.replace(/[/@]/g, "\\$&")}";[ \\t]*$`, "m");

/** The repository's .prettierrc, as the editor's Format applies it. */
export const PRETTIER = {printWidth: 120, tabWidth: 4, bracketSpacing: false};

/** What `text` imports from `from`, as written: `type ` before a type. */
function entries(text: string, from: string): string[] {
    const m = importOf(from).exec(text);
    if (!m) return [];
    return m[1]
        .split(",")
        .map((n) => n.trim().replace(/\s+/g, " "))
        .filter((n) => n !== "");
}

/** The names `text` imports from `from`. */
export function importedFrom(text: string, from: string): string[] {
    return entries(text, from).map((n) => n.replace(/^type /, ""));
}

/** The import of `names` from `from`, values before types and each sorted, laid out as Prettier lays it out. */
export function importLine(names: readonly string[], from: string): string {
    const values = names.filter((n) => !n.startsWith("type ")).sort();
    const types = names.filter((n) => n.startsWith("type ")).sort();
    const all = [...values, ...types];
    const line = `import {${all.join(", ")}} from "${from}";`;
    if (line.length <= PRETTIER.printWidth) return line;
    return `import {\n${all.map((n) => `    ${n},\n`).join("")}} from "${from}";`;
}

/**
 * The edit importing `e` into `text`: its module's import written again with it, or a new import line, the bot's
 * before the library's, after the leading comment. Null when it is imported already.
 */
export function importEdit(text: string, e: Export): TextEdit | null {
    const name = e.type ? `type ${e.name}` : e.name;
    const m = importOf(e.from).exec(text);
    if (m) {
        if (importedFrom(text, e.from).includes(e.name)) return null;
        return {at: m.index, end: m.index + m[0].length, text: importLine([...entries(text, e.from), name], e.from)};
    }
    const line = `${importLine([name], e.from)}\n`;
    const others = [...text.matchAll(/^import .*\n/gm)];
    if (others.length > 0) {
        const lib = importOf(LIBRARY_MODULE).exec(text);
        const at =
            e.from === BOT_MODULE && lib
                ? lib.index
                : others[others.length - 1].index + others[others.length - 1][0].length;
        return {at, end: at, text: line};
    }
    const at = afterLeadingComment(text);
    return {at, end: at, text: `${line}\n`};
}

/** Where an import goes in a script with none: after the leading comment lines and the blank line after them. */
function afterLeadingComment(text: string): number {
    let at = 0;
    for (const l of text.matchAll(/^\/\/.*\n/gm)) {
        if (l.index !== at) break;
        at += l[0].length;
    }
    if (at > 0 && text.startsWith("\n", at)) at += 1;
    return at;
}

/** The names `code` uses: identifiers outside comments and strings, but not properties, keys and declared names. */
export function namesUsed(code: string): Set<string> {
    const used = new Set<string>();
    const declared = new Set<string>();
    // Each `${` in a template opens code that its `}` closes: the brace depth it opened at.
    const templates: number[] = [];
    let depth = 0;
    let prev = "";
    let i = 0;
    const template = () => {
        while (i < code.length) {
            if (code[i] === "\\") i += 2;
            else if (code[i] === "`") {
                i++;
                return;
            } else if (code.startsWith("${", i)) {
                i += 2;
                templates.push(depth++);
                prev = "{";
                return;
            } else i++;
        }
    };
    while (i < code.length) {
        const c = code[i];
        if (code.startsWith("//", i)) {
            const end = code.indexOf("\n", i);
            i = end < 0 ? code.length : end;
        } else if (code.startsWith("/*", i)) {
            const end = code.indexOf("*/", i + 2);
            i = end < 0 ? code.length : end + 2;
        } else if (c === '"' || c === "'") {
            i++;
            while (i < code.length && code[i] !== c) i += code[i] === "\\" ? 2 : 1;
            i++;
            prev = c;
        } else if (c === "`") {
            i++;
            template();
        } else if (/[A-Za-z_$]/.test(c)) {
            const name = /^[\w$]+/.exec(code.slice(i))?.[0] ?? c;
            i += name.length;
            const next = /^\s*(\??:)?/.exec(code.slice(i))?.[1];
            const key = next != null && (prev === "{" || prev === "," || prev === "(");
            if (/^(function|const|let|var|type|interface)$/.test(prev)) declared.add(name);
            else if (prev !== "." && !key) used.add(name);
            prev = name;
        } else {
            if (c === "{") depth++;
            if (c === "}") {
                depth--;
                if (templates.length > 0 && templates[templates.length - 1] === depth) {
                    templates.pop();
                    i++;
                    template();
                    continue;
                }
            }
            if (!/\s/.test(c)) prev = c;
            i++;
        }
    }
    for (const name of declared) used.delete(name);
    return used;
}

/**
 * `text` importing from the two modules exactly the names it uses: the missing ones added, the unused ones dropped,
 * each module's names on one line, values before types and each sorted.
 */
export function fixImports(text: string, exports: readonly Export[]): string {
    const modules = [BOT_MODULE, LIBRARY_MODULE];
    let rest = text;
    let at = -1;
    const had = new Map<string, string[]>();
    for (const from of modules) {
        const m = importOf(from).exec(rest);
        if (!m) continue;
        had.set(from, importedFrom(rest, from));
        const end = m.index + m[0].length + (rest[m.index + m[0].length] === "\n" ? 1 : 0);
        at = at < 0 ? m.index : Math.min(at, m.index);
        rest = rest.slice(0, m.index) + rest.slice(end);
    }
    const used = namesUsed(rest);
    const lines: string[] = [];
    for (const from of modules) {
        const mine = exports.filter((e) => e.from === from && used.has(e.name));
        // A name it imports that the module does not export stays, for the compiler to name.
        const known = new Set(exports.map((e) => e.name));
        const unknown = (had.get(from) ?? []).filter((n) => !known.has(n) && used.has(n));
        const names = [...mine.map((e) => (e.type ? `type ${e.name}` : e.name)), ...unknown];
        if (names.length > 0) lines.push(`${importLine(names, from)}\n`);
    }
    if (at >= 0) return rest.slice(0, at) + lines.join("") + rest.slice(at);
    if (lines.length === 0) return text;
    const start = afterLeadingComment(rest);
    return `${rest.slice(0, start)}${lines.join("")}\n${rest.slice(start)}`;
}
