// The browser's files written against an earlier bot API, rewritten for the current one as the page loads, by the
// migrations (bot-lang-rs/compile/src/migrate.rs). A file is marked with the version it was written against
// (folder.ts); one without a mark is of version 0. A file a migration cannot rewrite is left as it is, at its version,
// and named; the next load tries it again. The files as they were before the upgrade are kept until the person
// dismisses its notice, or takes them back.

import {browserKeys, type Store} from "./folder.ts";
import type {Migrated} from "./lang/compiler.ts";

/** The migrations, as the page has them (compiler.ts). */
export interface Engine {
    version: number;
    /** Each migration's note, by its index. */
    notes: readonly string[];
    migrate(text: string, from: number): Migrated;
}

/** What an upgrade did, for its notice. */
export interface Upgraded {
    /** The files rewritten, in the upgrade kept. */
    files: string[];
    /** The notes of the migrations that rewrote them. */
    notes: string[];
    /** The files left as they were, with why. */
    stuck: {path: string; message: string}[];
}

/** An upgrade's notice: what it did, and the person's answer to it. */
export interface UpgradeNotice extends Upgraded {
    /** The files put back as they were (undoUpgrade): those changed since, left. */
    undo(): string[];
    dismiss(): void;
}

/** A file as it was before an upgrade, and the text the upgrade gave it. */
interface Kept {
    path: string;
    text: string;
    upgraded: string;
}

interface Record {
    files: Kept[];
    migrations: number[];
}

const keysOf = (prefix: string) => ({...browserKeys(prefix), upgraded: `${prefix}upgraded`});

function recordOf(store: Store, key: string): Record {
    const r = store.getItem(key);
    return r === null ? {files: [], migrations: []} : (JSON.parse(r) as Record);
}

/**
 * Rewrites each file under `prefix` written against an earlier version than `engine`'s, and keeps what it was. The
 * upgrade kept, with this one's added, and the files left as they were; null when there is neither.
 */
export function upgradeStored(store: Store, engine: Engine, prefix = "fastrsc.lab."): Upgraded | null {
    const keys = keysOf(prefix);
    const record = recordOf(store, keys.upgraded);
    const stuck: Upgraded["stuck"] = [];
    const paths = Array.from({length: store.length}, (_, i) => store.key(i) ?? "")
        .filter((k) => k.startsWith(keys.file))
        .map((k) => k.slice(keys.file.length))
        .sort();
    let changed = false;
    for (const path of paths) {
        const version = Number(store.getItem(keys.api + path) ?? "0");
        if (version >= engine.version) continue;
        const text = store.getItem(keys.file + path) ?? "";
        const m = engine.migrate(text, version);
        if (!m.ok) {
            stuck.push({path, message: m.message});
            continue;
        }
        if (m.text !== text) {
            const kept = record.files.find((f) => f.path === path);
            if (kept) kept.upgraded = m.text;
            else record.files.push({path, text, upgraded: m.text});
            for (const c of m.changes)
                if (!record.migrations.includes(c.migration)) record.migrations.push(c.migration);
            store.setItem(keys.file + path, m.text);
            changed = true;
        }
        store.setItem(keys.api + path, String(engine.version));
    }
    if (changed) {
        record.migrations.sort((a, b) => a - b);
        store.setItem(keys.upgraded, JSON.stringify(record));
    }
    if (record.files.length === 0 && stuck.length === 0) return null;
    return {
        files: record.files.map((f) => f.path),
        notes: record.migrations.map((i) => engine.notes[i] ?? ""),
        stuck,
    };
}

/**
 * The files of the upgrade kept put back as they were, marked as of `version`: the person's to change, not upgraded
 * again. Those changed since are left, and returned.
 */
export function undoUpgrade(store: Store, version: number, prefix = "fastrsc.lab."): string[] {
    const keys = keysOf(prefix);
    const left: string[] = [];
    for (const f of recordOf(store, keys.upgraded).files) {
        if (store.getItem(keys.file + f.path) !== f.upgraded) {
            left.push(f.path);
            continue;
        }
        store.setItem(keys.file + f.path, f.text);
        store.setItem(keys.api + f.path, String(version));
    }
    store.removeItem(keys.upgraded);
    return left;
}

/** The upgrade kept, let go: its files as they were are gone. */
export function dismissUpgrade(store: Store, prefix = "fastrsc.lab."): void {
    store.removeItem(keysOf(prefix).upgraded);
}
