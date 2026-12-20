// The files the lab has open: a folder's (folder.ts), edited in the page and saved a moment after each edit. A file the
// folder changed elsewhere comes in when the page has no unsaved edit of it; when it has one, the page keeps both
// sides as a conflict, for the person to choose, and saves neither over the other until then.

import type {Folder, Saved} from "./folder.ts";
import {type Files, movedImports} from "./lang/modules.ts";

/** A file as the page has it. */
export interface FileState {
    text: string;
    /** The folder's text at `base`; null for a file not in the folder yet. */
    saved: string | null;
    /** The revision the text was edited from; null for a file not in the folder yet. */
    base: string | null;
    /** The folder's text, changed elsewhere while this one had unsaved edits (null: deleted there). */
    conflict?: {theirs: {text: string; rev: string} | null};
}

const under = (path: string, dir: string) => path === dir || path.startsWith(`${dir}/`);

export class Workspace {
    readonly files = new Map<string, FileState>();
    dirs: string[] = [];
    /** The latest failure to reach the folder, until it answers again. */
    error: string | null = null;
    /** The script the folder names to open first. */
    open: string | null = null;
    private version = 0;
    private texts: {version: number; files: Files} = {version: -1, files: new Map()};
    private readonly listeners = new Set<() => void>();
    private chain: Promise<unknown> = Promise.resolve();
    private readonly timers = new Map<string, ReturnType<typeof setTimeout>>();
    private refreshing = false;
    private stopWatch: () => void = () => undefined;

    readonly folder: Folder;
    private readonly saveMs: number;

    private constructor(folder: Folder, saveMs: number) {
        this.folder = folder;
        this.saveMs = saveMs;
    }

    /** The folder's files, read in, and followed as they change elsewhere. */
    static async open(folder: Folder, saveMs = 300): Promise<Workspace> {
        const w = new Workspace(folder, saveMs);
        await w.refresh();
        w.stopWatch = folder.watch(() => void w.refresh());
        return w;
    }

    close(): void {
        this.stopWatch();
        for (const t of this.timers.values()) clearTimeout(t);
    }

    /** Calls `listener` on every change; returns the stop. */
    subscribe = (listener: () => void): (() => void) => {
        this.listeners.add(listener);
        return () => this.listeners.delete(listener);
    };

    /** A number that changes with every change. */
    snapshot = (): number => this.version;

    /** The files' texts, the page's. */
    get all(): Files {
        if (this.texts.version !== this.version)
            this.texts = {version: this.version, files: new Map([...this.files].map(([p, f]) => [p, f.text]))};
        return this.texts.files;
    }

    /** Whether `path` has edits not saved yet. */
    dirty(path: string): boolean {
        const f = this.files.get(path);
        return f !== undefined && f.text !== f.saved;
    }

    private changed(): void {
        this.version++;
        for (const l of this.listeners) l();
    }

    /** `work` after the folder's work in hand; its failure is the workspace's error, and thrown to the caller. */
    private queue<T>(work: () => Promise<T>): Promise<T> {
        const p = this.chain.then(work);
        this.chain = p.then(
            () => {
                if (this.error !== null) {
                    this.error = null;
                    this.changed();
                }
            },
            (e: unknown) => {
                this.error = e instanceof Error ? e.message : String(e);
                this.changed();
            },
        );
        return p;
    }

    /** New text of `path`, saved in a moment. */
    edit(path: string, text: string): void {
        const f = this.files.get(path);
        if (!f || f.text === text) return;
        f.text = text;
        this.changed();
        this.later(path);
    }

    private later(path: string): void {
        clearTimeout(this.timers.get(path));
        this.timers.set(
            path,
            setTimeout(() => void this.save(path).catch(() => undefined), this.saveMs),
        );
    }

    /** Saves `path` now, unless it is in conflict or saved. */
    private save(path: string): Promise<void> {
        clearTimeout(this.timers.get(path));
        this.timers.delete(path);
        return this.queue(async () => {
            const f = this.files.get(path);
            if (!f || f.conflict || f.text === f.saved) return;
            const text = f.text;
            this.took(path, text, await this.folder.write(path, text, f.base));
        });
    }

    /** What the folder made of writing `text` to `path`. */
    private took(path: string, text: string, r: Saved): void {
        const f = this.files.get(path);
        if (!f) return;
        if (r.ok) {
            f.base = r.rev;
            f.saved = text;
        } else if (r.theirs !== null && r.theirs.text === f.text) {
            f.base = r.theirs.rev;
            f.saved = r.theirs.text;
        } else f.conflict = {theirs: r.theirs};
        this.changed();
    }

    /** Every unsaved edit saved, and the folder's work in hand done. */
    async flush(): Promise<void> {
        await Promise.all([...this.timers.keys()].map((p) => this.save(p)));
        await this.chain;
    }

    /** A new file at `path`; refused when there is one. */
    create(path: string, text = ""): Promise<void> {
        return this.queue(async () => {
            if (this.files.has(path) || this.dirs.includes(path)) throw new Error(`${path} is there already`);
            const r = await this.folder.write(path, text, null);
            if (!r.ok) throw new Error(`${path} is there already`);
            this.files.set(path, {text, saved: text, base: r.rev});
            this.changed();
        });
    }

    mkdir(path: string): Promise<void> {
        return this.queue(async () => {
            if (this.files.has(path) || this.dirs.includes(path)) throw new Error(`${path} is there already`);
            await this.folder.mkdir(path);
            this.dirs = [...this.dirs, path].sort();
            this.changed();
        });
    }

    /**
     * Moves a file or a folder; the imports of what moved, and in what moved, written again to match. Unsaved edits are
     * saved first.
     */
    async rename(from: string, to: string): Promise<void> {
        await this.flush();
        await this.queue(async () => {
            if (this.files.has(to) || this.dirs.includes(to)) throw new Error(`${to} is there already`);
            await this.folder.rename(from, to);
            const moved = new Map<string, string>();
            for (const p of this.files.keys()) if (under(p, from)) moved.set(p, to + p.slice(from.length));
            const rewritten = movedImports(this.all, moved);
            for (const [p, q] of moved) {
                const f = this.files.get(p);
                if (!f) continue;
                this.files.delete(p);
                this.files.set(q, f);
            }
            this.dirs = this.dirs.map((d) => (under(d, from) ? to + d.slice(from.length) : d)).sort();
            if (!moved.has(from) && !this.dirs.includes(to)) this.dirs = [...this.dirs, to].sort();
            for (const [p, text] of rewritten) {
                const f = this.files.get(p);
                if (f) f.text = text;
            }
            this.changed();
            for (const p of rewritten.keys()) this.later(p);
        });
    }

    /** Deletes a file, or a folder with all it holds. */
    remove(path: string): Promise<void> {
        return this.queue(async () => {
            await this.folder.remove(path);
            for (const p of [...this.files.keys()]) {
                if (!under(p, path)) continue;
                clearTimeout(this.timers.get(p));
                this.timers.delete(p);
                this.files.delete(p);
            }
            this.dirs = this.dirs.filter((d) => !under(d, path));
            this.changed();
        });
    }

    /**
     * A conflict settled: "theirs" takes the folder's text (or the file's deletion), "mine" saves the page's over it.
     * The side not taken is for the caller to keep reachable.
     */
    resolve(path: string, take: "mine" | "theirs"): Promise<void> {
        const f = this.files.get(path);
        const c = f?.conflict;
        if (!f || !c) return Promise.resolve();
        delete f.conflict;
        if (take === "theirs") {
            if (c.theirs === null) this.files.delete(path);
            else Object.assign(f, {text: c.theirs.text, saved: c.theirs.text, base: c.theirs.rev});
            this.changed();
            return Promise.resolve();
        }
        f.base = c.theirs?.rev ?? null;
        f.saved = c.theirs?.text ?? null;
        this.changed();
        return this.save(path);
    }

    /** The folder listed again: what changed elsewhere taken in, or kept beside an unsaved edit as a conflict. */
    async refresh(): Promise<void> {
        if (this.refreshing) return;
        this.refreshing = true;
        await this.queue(async () => {
            this.refreshing = false;
            const l = await this.folder.list();
            this.open = l.open;
            let change = l.dirs.join("\n") !== this.dirs.join("\n");
            this.dirs = l.dirs;
            const listed = new Set<string>();
            for (const {path, rev} of l.files) {
                listed.add(path);
                const f = this.files.get(path);
                if (f && (f.base === rev || f.conflict?.theirs?.rev === rev)) continue;
                const theirs = await this.folder.read(path);
                if (theirs === null) continue;
                change = true;
                if (!f) this.files.set(path, {text: theirs.text, saved: theirs.text, base: theirs.rev});
                else if (f.text === theirs.text) {
                    Object.assign(f, {saved: theirs.text, base: theirs.rev});
                    delete f.conflict;
                } else if (f.text === f.saved && !f.conflict)
                    Object.assign(f, {text: theirs.text, saved: theirs.text, base: theirs.rev});
                else f.conflict = {theirs};
            }
            for (const [path, f] of this.files) {
                if (listed.has(path) || f.base === null || f.conflict?.theirs === null) continue;
                change = true;
                if (f.text === f.saved && !f.conflict) this.files.delete(path);
                else f.conflict = {theirs: null};
            }
            if (change) this.changed();
        });
    }
}
