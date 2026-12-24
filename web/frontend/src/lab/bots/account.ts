// The person's files on their account (docs/hosted-engine.md §12.1, the sync contract): kept in the browser first, each
// beside the account's version it was last in step with, edited there online or not, and written to the website a
// moment after, at most once a second a file. On load and on each focus the page lists the account's files: one whose
// version moved and that the page has not changed is read again, one gone there and unchanged here is dropped. A write
// the account refuses as stale is a conflict: the account's text becomes the file, the page's goes to
// `name (conflict).ts`, and the page says so.

import {noteAnswer} from "../../pageState.ts";
import {type Folder, isFile, isPath, revOf} from "./folder.ts";

/** A file as the browser keeps it for the account. */
export interface Kept {
    text: string;
    /** The account's version it was last in step with; 0 for one the account has not had. */
    base: number;
    /** Changed here since `base`. */
    dirty: boolean;
    /** Why the account refused it, until it changes. */
    refused?: string;
}

/**
 * What the browser keeps for an account, by key: `f:<path>` a file (Kept), `g:<path>` a file deleted here and not yet
 * there (the version it was deleted at), `dirs` the folders, `m:<name>` the page's own.
 */
export interface Keep {
    entries(): Promise<[string, unknown][]>;
    put(key: string, value: unknown): Promise<void>;
    del(key: string): Promise<void>;
}

/** A Keep in memory, for the tests. */
export function memoryKeep(): Keep & {map: Map<string, unknown>} {
    const map = new Map<string, unknown>();
    return {
        map,
        entries: () => Promise.resolve([...map].map(([k, v]) => [k, structuredClone(v)] as [string, unknown])),
        put: (k, v) => Promise.resolve(void map.set(k, structuredClone(v))),
        del: (k) => Promise.resolve(void map.delete(k)),
    };
}

/** A Keep in the browser's IndexedDB, in the database `name`. */
export function idbKeep(name: string): Keep {
    const db = new Promise<IDBDatabase>((resolve, reject) => {
        const r = indexedDB.open(name, 1);
        r.onupgradeneeded = () => r.result.createObjectStore("kv");
        r.onsuccess = () => resolve(r.result);
        r.onerror = () => reject(r.error ?? new Error(`${name} could not be opened`));
    });
    const run = <T>(mode: IDBTransactionMode, work: (s: IDBObjectStore) => IDBRequest<T>) =>
        db.then(
            (d) =>
                new Promise<T>((resolve, reject) => {
                    const t = d.transaction("kv", mode);
                    const q = work(t.objectStore("kv"));
                    t.oncomplete = () => resolve(q.result);
                    t.onerror = () => reject(t.error ?? new Error(`${name}: a transaction failed`));
                }),
        );
    return {
        async entries() {
            const [keys, values] = await Promise.all([
                run("readonly", (s) => s.getAllKeys()),
                run("readonly", (s) => s.getAll()),
            ]);
            return keys.map((k, i) => [k as string, values[i]] as [string, unknown]);
        },
        put: (k, v) => run("readwrite", (s) => s.put(v, k)).then(() => undefined),
        del: (k) => run("readwrite", (s) => s.delete(k)).then(() => undefined),
    };
}

/** The account's answer refusing a write: its status, its code, the version there (409), and when to try again (429). */
export class Refused extends Error {
    readonly status: number;
    readonly code: string;
    readonly version: number | null;
    readonly retryMs: number | null;

    constructor(status: number, code: string, message: string, version: number | null, retryMs: number | null) {
        super(message);
        this.status = status;
        this.code = code;
        this.version = version;
        this.retryMs = retryMs;
    }
}

/** The account's files, as the website keeps them. A failure throws Refused: status 0 for the website out of reach. */
export interface Remote {
    list(): Promise<{path: string; version: number}[]>;
    read(path: string): Promise<{text: string; version: number} | null>;
    /** Writes `text` over the version `base` (0: a new file); its new version. */
    write(path: string, text: string, base: number): Promise<number>;
    remove(path: string, base: number): Promise<void>;
}

/** The website's `/api/me/scripts`; files written are of bot API version `api`. */
export function siteRemote(api: number): Remote {
    const call = async <T>(
        path: string,
        init?: {method: string; body: string; headers: Record<string, string>},
    ): Promise<T | null> => {
        let r: Response;
        try {
            r = await fetch(path, {...init, headers: {Accept: "application/json", ...init?.headers}});
        } catch (e) {
            throw new Refused(0, "unreachable", String(e), null, null);
        }
        noteAnswer(r);
        if (r.status === 404 && init?.method === undefined) return null;
        if (!r.ok) {
            const body = (await r.json().catch(() => ({}))) as {error?: string; message?: string; version?: number};
            const retry = Number(r.headers.get("Retry-After") ?? NaN);
            throw new Refused(
                r.status,
                body.error ?? "",
                body.message ?? `${path}: ${String(r.status)}`,
                typeof body.version === "number" ? body.version : null,
                Number.isFinite(retry) ? retry * 1000 : null,
            );
        }
        return (await r.json()) as T;
    };
    const post = (method: string, path: string, body: unknown) =>
        call<{version: number}>(path, {
            method,
            headers: {"Content-Type": "application/json"},
            body: JSON.stringify(body),
        });
    return {
        async list() {
            const l = await call<{files: {path: string; version: number}[]}>("/api/me/scripts");
            return (l?.files ?? []).map(({path, version}) => ({path, version}));
        },
        async read(path) {
            const t = await call<{text: string; version: number}>(
                `/api/me/scripts/file?path=${encodeURIComponent(path)}`,
            );
            return t && {text: t.text, version: t.version};
        },
        async write(path, text, base) {
            const f = await post("PUT", "/api/me/scripts/file", {path, text, base, api});
            return f?.version ?? 0;
        },
        async remove(path, base) {
            await post("POST", "/api/me/scripts/delete", {path, base});
        },
    };
}

/**
 * Where the account's files stand: `synced`, every change on the account; `saving`, some still to go; `offline`, the
 * website out of reach, the changes kept here; `out`, the account refused the page (signed out). `pending` holds the
 * files not on the account as they are here, `refused` those it refused and why, and `conflicts` the copies a conflict
 * kept of the page's text, the latest first.
 */
export interface SyncState {
    state: "synced" | "saving" | "offline" | "out";
    pending: ReadonlySet<string>;
    refused: ReadonlyMap<string, string>;
    conflicts: readonly {path: string; copy: string}[];
}

/** The least time between two writes of a file. */
export const WRITE_EVERY_MS = 1000;
/** How long the page waits before trying an account out of reach again. */
const OFFLINE_RETRY_MS = 5000;

const under = (path: string, dir: string) => path === dir || path.startsWith(`${dir}/`);
const FILE = "f:";
const GONE = "g:";
const META = "m:";

/** `path`'s conflict copy: `name (conflict).ts`, else `name (conflict 2).ts`, …, the first `taken` does not hold. */
export function conflictName(path: string, taken: (p: string) => boolean): string {
    const stem = path.endsWith(".ts") ? path.slice(0, -3) : path;
    for (let i = 1; ; i++) {
        const p = `${stem} (conflict${i === 1 ? "" : ` ${String(i)}`}).ts`;
        if (!taken(p)) return p;
    }
}

/** The files of an account, kept in `keep` and in step with `remote`. */
export class AccountFiles {
    readonly folder: Folder;
    private readonly files = new Map<string, Kept>();
    /** Files deleted here, not yet on the account: the version each was deleted at. */
    private readonly gone = new Map<string, number>();
    private dirs = new Set<string>();
    private meta = new Map<string, string>();
    private readonly watchers = new Set<() => void>();
    private readonly listeners = new Set<() => void>();
    private readonly lastWrite = new Map<string, number>();
    /** The writes the account took, counted; and the count at each file's last, which a listing asked before it misses. */
    private written = 0;
    private readonly writtenAt = new Map<string, number>();
    private conflicts: {path: string; copy: string}[] = [];
    private reach: "ok" | "offline" | "out" = "ok";
    private running = false;
    private timer: ReturnType<typeof setTimeout> | undefined;
    private closed = false;
    private shown: SyncState | null = null;
    private pulling: Promise<void> | null = null;

    private readonly keep: Keep;
    private readonly remote: Remote;
    private readonly now: () => number;
    private readonly everyMs: number;

    private constructor(keep: Keep, remote: Remote, key: string, now: () => number, everyMs: number) {
        this.keep = keep;
        this.remote = remote;
        this.now = now;
        this.everyMs = everyMs;
        this.folder = this.face(key);
    }

    /** The account's files as `keep` has them, then listed from `remote` and followed. */
    static async open(
        keep: Keep,
        remote: Remote,
        opts: {key: string; now?: () => number; everyMs?: number},
    ): Promise<AccountFiles> {
        const a = new AccountFiles(keep, remote, opts.key, opts.now ?? Date.now, opts.everyMs ?? WRITE_EVERY_MS);
        for (const [k, v] of await keep.entries()) {
            if (k.startsWith(FILE)) a.files.set(k.slice(FILE.length), v as Kept);
            else if (k.startsWith(GONE)) a.gone.set(k.slice(GONE.length), v as number);
            else if (k.startsWith(META)) a.meta.set(k.slice(META.length), v as string);
            else if (k === "dirs") a.dirs = new Set(v as string[]);
        }
        void a.pull();
        return a;
    }

    close(): void {
        this.closed = true;
        clearTimeout(this.timer);
    }

    /** Calls `listener` when the sync's state changes; returns the stop. */
    subscribe = (listener: () => void): (() => void) => {
        this.listeners.add(listener);
        return () => this.listeners.delete(listener);
    };

    /** The sync's state, the same object until it changes. */
    state = (): SyncState => {
        const pending = new Set<string>(this.gone.keys());
        const refused = new Map<string, string>();
        for (const [p, f] of this.files) {
            if (f.refused !== undefined) refused.set(p, f.refused);
            else if (f.dirty) pending.add(p);
        }
        const state =
            this.reach === "out"
                ? "out"
                : this.reach === "offline"
                  ? "offline"
                  : pending.size > 0
                    ? "saving"
                    : "synced";
        const s = this.shown;
        if (
            s?.state === state &&
            s.conflicts === this.conflicts &&
            s.pending.size === pending.size &&
            [...pending].every((p) => s.pending.has(p)) &&
            s.refused.size === refused.size &&
            [...refused].every(([p, why]) => s.refused.get(p) === why)
        )
            return s;
        this.shown = {state, pending, refused, conflicts: this.conflicts};
        return this.shown;
    };

    private told(): void {
        for (const l of this.listeners) l();
    }

    /** The folder changed other than through it: its watchers told. */
    private changed(): void {
        for (const w of this.watchers) w();
    }

    private async putFile(path: string, f: Kept): Promise<void> {
        this.files.set(path, f);
        await this.keep.put(FILE + path, f);
    }

    private async dropFile(path: string): Promise<void> {
        this.files.delete(path);
        await this.keep.del(FILE + path);
    }

    private async putGone(path: string, base: number): Promise<void> {
        this.gone.set(path, base);
        await this.keep.put(GONE + path, base);
    }

    private async dropGone(path: string): Promise<void> {
        this.gone.delete(path);
        await this.keep.del(GONE + path);
    }

    private async putDirs(dirs: Iterable<string>): Promise<void> {
        this.dirs = new Set(dirs);
        await this.keep.put("dirs", [...this.dirs].sort());
    }

    /** Every folder: those kept, and those holding a file. */
    private allDirs(): string[] {
        const all = new Set(this.dirs);
        for (const p of this.files.keys()) {
            const parts = p.split("/");
            for (let i = 1; i < parts.length; i++) all.add(parts.slice(0, i).join("/"));
        }
        return [...all].sort();
    }

    /**
     * A new file of the page's at `path`: over the version a deletion here not yet on the account was made at, where
     * there is one, so that it takes the deleted file's place there.
     */
    private async made(path: string, text: string): Promise<void> {
        const base = this.gone.get(path) ?? 0;
        if (this.gone.has(path)) await this.dropGone(path);
        await this.putFile(path, {text, base, dirty: true});
    }

    /**
     * The account listed: what changed there and not here read again, what went there and is unchanged here dropped.
     * Once at a time; a second ask while one runs waits for it.
     */
    pull(): Promise<void> {
        this.pulling ??= this.pullNow().finally(() => {
            this.pulling = null;
        });
        return this.pulling;
    }

    private async pullNow(): Promise<void> {
        const asked = this.written;
        let listed: {path: string; version: number}[];
        try {
            listed = await this.remote.list();
        } catch (e) {
            this.failed(e);
            return;
        }
        this.reach = "ok";
        const there = new Map(listed.map((f) => [f.path, f.version] as const));
        let change = false;
        for (const [path, version] of there) {
            const gone = this.gone.get(path);
            const f = this.files.get(path);
            if (gone === version || f?.base === version || f?.dirty) continue;
            let r: {text: string; version: number} | null;
            try {
                r = await this.remote.read(path);
            } catch (e) {
                this.failed(e);
                return;
            }
            // Deleted here before it changed there: the change stays.
            if (gone !== undefined) await this.dropGone(path);
            const now = this.files.get(path);
            if (r === null || now?.dirty) continue;
            await this.putFile(path, {text: r.text, base: r.version, dirty: false});
            change = true;
        }
        for (const [path, f] of [...this.files]) {
            if (f.base === 0 || there.has(path) || (this.writtenAt.get(path) ?? 0) > asked) continue;
            if (f.dirty) await this.putFile(path, {...f, base: 0});
            else {
                await this.dropFile(path);
                change = true;
            }
        }
        for (const path of [...this.gone.keys()])
            if (!there.has(path) && (this.writtenAt.get(path) ?? 0) <= asked) await this.dropGone(path);
        if (change) this.changed();
        this.told();
        this.kick();
    }

    /** What a failure to reach the account makes of the sync: offline, tried again in a moment, or out. */
    private failed(e: unknown): void {
        const status = e instanceof Refused ? e.status : 0;
        if (status === 401 || status === 403) this.reach = "out";
        else {
            this.reach = "offline";
            clearTimeout(this.timer);
            this.timer = setTimeout(() => void this.pull(), OFFLINE_RETRY_MS);
        }
        this.told();
    }

    /** The changes here written to the account, as soon as each file's last write lets. */
    private kick(): void {
        if (this.running || this.closed || this.reach !== "ok") return;
        void this.drain();
    }

    private async drain(): Promise<void> {
        this.running = true;
        try {
            for (;;) {
                if (this.closed || this.reach !== "ok") return;
                const due = [
                    ...this.gone.keys(),
                    ...[...this.files].filter(([, f]) => f.dirty && f.refused === undefined).map(([p]) => p),
                ];
                if (due.length === 0) return;
                const t = this.now();
                const ready = due.find((p) => (this.lastWrite.get(p) ?? -Infinity) + this.everyMs <= t);
                if (ready === undefined) {
                    const next = Math.min(...due.map((p) => (this.lastWrite.get(p) ?? 0) + this.everyMs));
                    clearTimeout(this.timer);
                    this.timer = setTimeout(() => this.kick(), Math.max(0, next - t));
                    return;
                }
                this.lastWrite.set(ready, t);
                try {
                    await this.push(ready);
                } catch (e) {
                    if (e instanceof Refused && e.status === 429) {
                        clearTimeout(this.timer);
                        this.timer = setTimeout(() => this.kick(), e.retryMs ?? 60_000);
                        return;
                    }
                    this.failed(e);
                    return;
                }
                this.told();
            }
        } finally {
            this.running = false;
        }
    }

    /** `path`'s change here written to the account: its deletion, or its text. */
    private async push(path: string): Promise<void> {
        const gone = this.gone.get(path);
        if (gone !== undefined) {
            let kept = false;
            try {
                await this.remote.remove(path, gone);
            } catch (e) {
                if (!(e instanceof Refused) || e.status !== 409) throw e;
                // Changed there since it was deleted here: the account's change stays.
                kept = (e.version ?? 0) !== 0;
            }
            if (this.gone.get(path) !== gone) return;
            await this.dropGone(path);
            if (!kept || this.files.has(path)) return;
            const theirs = await this.remote.read(path);
            if (theirs === null || this.files.has(path)) return;
            await this.putFile(path, {text: theirs.text, base: theirs.version, dirty: false});
            this.changed();
            return;
        }
        const f = this.files.get(path);
        if (!f?.dirty || f.refused !== undefined) return;
        const text = f.text;
        let version: number;
        try {
            version = await this.remote.write(path, text, f.base);
        } catch (e) {
            if (!(e instanceof Refused)) throw e;
            if (e.status === 409) return this.conflict(path, e.version ?? 0);
            if (e.status === 413 || e.status === 400) {
                const now = this.files.get(path);
                if (now?.text === text) await this.putFile(path, {...now, refused: e.message});
                return;
            }
            throw e;
        }
        this.writtenAt.set(path, ++this.written);
        const now = this.files.get(path);
        if (now) await this.putFile(path, {text: now.text, base: version, dirty: now.text !== text});
        // Deleted or moved here while it was written: the deletion is of the version just written.
        if (this.gone.has(path)) await this.putGone(path, version);
    }

    /**
     * A write of `path` refused as stale, the account at `version` (0: none there): written again as a new file, or the
     * account's text taken as the file and the page's kept as its conflict copy.
     */
    private async conflict(path: string, version: number): Promise<void> {
        if (version === 0) {
            const f = this.files.get(path);
            if (f) await this.putFile(path, {...f, base: 0});
            return;
        }
        const theirs = await this.remote.read(path);
        const f = this.files.get(path);
        if (!f) return;
        if (theirs === null) {
            await this.putFile(path, {...f, base: 0});
            return;
        }
        if (theirs.text === f.text) {
            await this.putFile(path, {text: f.text, base: theirs.version, dirty: false});
            return;
        }
        const copy = conflictName(path, (p) => this.files.has(p) || this.gone.has(p) || this.allDirs().includes(p));
        await this.putFile(copy, {text: f.text, base: 0, dirty: true});
        await this.putFile(path, {text: theirs.text, base: theirs.version, dirty: false});
        this.conflicts = [{path, copy}, ...this.conflicts];
        this.changed();
    }

    /** A conflict's note put away. */
    dismiss(copy: string): void {
        this.conflicts = this.conflicts.filter((c) => c.copy !== copy);
        this.told();
    }

    /**
     * The browser's own files taken in, as new files of the account's: one the account has with the same text is
     * there already, one it has with another goes to its conflict copy.
     */
    async adopt(files: ReadonlyMap<string, string>, dirs: readonly string[]): Promise<void> {
        for (const [path, text] of files) {
            const f = this.files.get(path);
            if (f?.text === text) continue;
            const to = f ? conflictName(path, (p) => this.files.has(p)) : path;
            await this.made(to, text);
        }
        await this.putDirs([...this.dirs, ...dirs]);
        this.changed();
        this.told();
        this.kick();
    }

    private face(key: string): Folder {
        const exists = (path: string) => this.files.has(path) || this.allDirs().includes(path);
        const check = (path: string) => {
            if (!isPath(path)) throw new Error(`Not a path: ${path}`);
        };
        const focused = () => {
            if (document.visibilityState !== "hidden") void this.pull();
        };
        return {
            elsewhere: "elsewhere",
            key,
            list: () =>
                Promise.resolve({
                    files: [...this.files]
                        .map(([path, f]) => ({path, rev: revOf(f.text)}))
                        .sort((a, b) => (a.path < b.path ? -1 : 1)),
                    dirs: this.allDirs(),
                    open: this.meta.get("open") ?? null,
                }),
            read: (path) => {
                const f = this.files.get(path);
                return Promise.resolve(f ? {text: f.text, rev: revOf(f.text)} : null);
            },
            write: async (path, text, base) => {
                if (!isFile(path)) throw new Error(`Not a script or library file: ${path}`);
                const f = this.files.get(path);
                const rev = f ? revOf(f.text) : null;
                if (rev !== base || (!f && this.allDirs().includes(path)))
                    return {ok: false, theirs: f ? {text: f.text, rev: revOf(f.text)} : null};
                if (f) await this.putFile(path, {text, base: f.base, dirty: true});
                else await this.made(path, text);
                this.told();
                this.kick();
                return {ok: true, rev: revOf(text)};
            },
            mkdir: async (path) => {
                check(path);
                if (this.files.has(path)) throw new Error(`${path} is a file`);
                await this.putDirs([...this.dirs, path]);
            },
            rename: async (from, to) => {
                check(to);
                if (!exists(from)) throw new Error(`No ${from}`);
                if (exists(to)) throw new Error(`${to} is there already`);
                if (under(to, from)) throw new Error(`${from} cannot go into itself`);
                if (this.files.has(from) && !isFile(to)) throw new Error(`Not a script or library file: ${to}`);
                for (const [p, f] of [...this.files].filter(([x]) => under(x, from))) {
                    await this.made(to + p.slice(from.length), f.text);
                    await this.dropFile(p);
                    if (f.base > 0) await this.putGone(p, f.base);
                }
                await this.putDirs([...this.dirs].map((d) => (under(d, from) ? to + d.slice(from.length) : d)));
                this.told();
                this.kick();
            },
            remove: async (path) => {
                for (const [p, f] of [...this.files].filter(([x]) => under(x, path))) {
                    await this.dropFile(p);
                    if (f.base > 0) await this.putGone(p, f.base);
                }
                await this.putDirs([...this.dirs].filter((d) => !under(d, path)));
                this.told();
                this.kick();
            },
            watch: (changed) => {
                this.watchers.add(changed);
                if (typeof window === "undefined")
                    return () => {
                        this.watchers.delete(changed);
                    };
                window.addEventListener("focus", focused);
                document.addEventListener("visibilitychange", focused);
                return () => {
                    this.watchers.delete(changed);
                    window.removeEventListener("focus", focused);
                    document.removeEventListener("visibilitychange", focused);
                };
            },
            opened: (path) => {
                this.meta.set("open", path);
                void this.keep.put(`${META}open`, path);
            },
        };
    }
}
