// Where a person's bot files are kept: in the browser (the hosted lab's, until it saves on the website), or in the folder
// `fastrsc run` was started in, over its HTTP API (serve.ts). The website's store, on the user's login, is to be another
// HTTP folder of the same API.
//
// Every file has a revision, an opaque text that changes with its content. A write names the revision its text was
// edited from, and is refused when the file is at another (or gone, or there when it is new): an edit never overwrites a
// change it did not see, and the caller shows both sides. A sync with the website works the same way.

import {isFile, isPath} from "../../sdk/paths.ts";

export {isFile, isPath};

/** A file and its revision. */
export interface Entry {
    path: string;
    rev: string;
}

/** What a folder holds: its files, and its folders (a folder's path ends without a slash). */
export interface Listing {
    files: Entry[];
    dirs: string[];
    /** The script to open first, when the folder names one. */
    open: string | null;
}

/** A write's outcome: its new revision, or the file as it is now, refused (null when it is gone). */
export type Saved = {ok: true; rev: string} | {ok: false; theirs: {text: string; rev: string} | null};

export interface Folder {
    /** Where a change not made here was made, as the conflict says: "on disk". */
    readonly elsewhere: string;
    /** The prefix of the keys the page keeps this folder's editor in, in the browser's storage: its tabs, what Run runs. */
    readonly key: string;
    list(): Promise<Listing>;
    read(path: string): Promise<{text: string; rev: string} | null>;
    /** Writes `text` over the file at `base`, or a new file where there is none when `base` is null. */
    write(path: string, text: string, base: string | null): Promise<Saved>;
    mkdir(path: string): Promise<void>;
    /** Moves a file or a folder, with all it holds; refused when `to` is there. */
    rename(from: string, to: string): Promise<void>;
    /** Deletes a file, or a folder with all it holds. */
    remove(path: string): Promise<void>;
    /** Calls `changed` when the folder may have changed other than through this; returns the stop. */
    watch(changed: () => void): () => void;
    /** The script open, for the next visit. */
    opened(path: string): void;
}

/** A revision of `text`: a 53-bit hash of it (cyrb53), in base 36. */
export function revOf(text: string): string {
    let h1 = 0xdeadbeef;
    let h2 = 0x41c6ce57;
    for (let i = 0; i < text.length; i++) {
        const c = text.charCodeAt(i);
        h1 = Math.imul(h1 ^ c, 2654435761);
        h2 = Math.imul(h2 ^ c, 1597334677);
    }
    h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
    h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
    return (4294967296 * (2097151 & h2) + (h1 >>> 0)).toString(36);
}

const under = (path: string, dir: string) => path === dir || path.startsWith(`${dir}/`);
const moved = (path: string, from: string, to: string) => to + path.slice(from.length);

/** The storage a browser folder keeps its files in: localStorage's interface, and its change events' target. */
export interface Store {
    readonly length: number;
    key(i: number): string | null;
    getItem(key: string): string | null;
    setItem(key: string, value: string): void;
    removeItem(key: string): void;
}

/** The keys a browser folder keeps under `prefix`: a file's text, and the bot API's version it was written against. */
export const browserKeys = (prefix = "fastrsc.lab.") => ({file: `${prefix}file:`, api: `${prefix}api:`});

/**
 * The files in the browser's localStorage under `prefix`, each in a key of its own; the folders that hold no file in
 * one key. A workspace starts as `starter`, copied in on its first use. Another tab's change comes as a storage event
 * on `events`. With `api`, the bot API's version, a file written is marked as written against it (upgrade.ts); a file
 * without a mark is of version 0.
 */
export function browserFolder(
    store: Store,
    starter: ReadonlyMap<string, string>,
    opts: {prefix?: string; events?: EventTarget | null; api?: number} = {},
): Folder {
    const prefix = opts.prefix ?? "fastrsc.lab.";
    const {file: FILE, api: API} = browserKeys(prefix);
    const DIRS = `${prefix}dirs`;
    const OPEN = `${prefix}open`;
    const STARTED = `${prefix}started`;
    const keys = () => Array.from({length: store.length}, (_, i) => store.key(i) ?? "");
    const paths = () =>
        keys()
            .filter((k) => k.startsWith(FILE))
            .map((k) => k.slice(FILE.length))
            .sort();
    const text = (path: string) => store.getItem(FILE + path);
    const stamp = (path: string) => {
        if (opts.api !== undefined) store.setItem(API + path, String(opts.api));
    };
    /** Moves a file's text and its mark. */
    const move = (from: string, to: string) => {
        store.setItem(FILE + to, text(from) ?? "");
        store.removeItem(FILE + from);
        const v = store.getItem(API + from);
        if (v !== null) store.setItem(API + to, v);
        store.removeItem(API + from);
    };
    const dirs = () => JSON.parse(store.getItem(DIRS) ?? "[]") as string[];
    const setDirs = (d: string[]) => store.setItem(DIRS, JSON.stringify([...new Set(d)].sort()));
    /** Every folder: the ones kept, and those that hold a file. */
    const allDirs = () => {
        const all = new Set(dirs());
        for (const p of paths()) {
            const parts = p.split("/");
            for (let i = 1; i < parts.length; i++) all.add(parts.slice(0, i).join("/"));
        }
        return [...all].sort();
    };
    const exists = (path: string) => text(path) !== null || allDirs().includes(path);
    const check = (path: string) => {
        if (!isPath(path)) throw new Error(`Not a path: ${path}`);
    };
    if (store.getItem(STARTED) === null) {
        for (const [path, t] of starter)
            if (text(path) === null) {
                store.setItem(FILE + path, t);
                stamp(path);
            }
        store.setItem(STARTED, "1");
    }
    return {
        elsewhere: "in another tab",
        key: prefix,
        list: () =>
            Promise.resolve({
                files: paths().map((path) => ({path, rev: revOf(text(path) ?? "")})),
                dirs: allDirs(),
                open: store.getItem(OPEN),
            }),
        read(path) {
            const t = text(path);
            return Promise.resolve(t === null ? null : {text: t, rev: revOf(t)});
        },
        write(path, t, base) {
            if (!isFile(path)) return Promise.reject(new Error(`Not a script or library file: ${path}`));
            const now = text(path);
            const rev = now === null ? null : revOf(now);
            if (rev !== base || (now === null && allDirs().includes(path)))
                return Promise.resolve({ok: false, theirs: now === null ? null : {text: now, rev: revOf(now)}});
            store.setItem(FILE + path, t);
            stamp(path);
            return Promise.resolve({ok: true, rev: revOf(t)});
        },
        mkdir(path) {
            check(path);
            if (text(path) !== null) return Promise.reject(new Error(`${path} is a file`));
            setDirs([...dirs(), path]);
            return Promise.resolve();
        },
        rename(from, to) {
            check(to);
            if (!exists(from)) return Promise.reject(new Error(`No ${from}`));
            if (exists(to)) return Promise.reject(new Error(`${to} is there already`));
            if (under(to, from)) return Promise.reject(new Error(`${from} cannot go into itself`));
            const file = text(from);
            if (file !== null) {
                if (!isFile(to)) return Promise.reject(new Error(`Not a script or library file: ${to}`));
                move(from, to);
            } else {
                for (const p of paths().filter((x) => under(x, from))) move(p, moved(p, from, to));
                setDirs(dirs().map((d) => (under(d, from) ? moved(d, from, to) : d)));
            }
            return Promise.resolve();
        },
        remove(path) {
            for (const p of paths().filter((x) => under(x, path))) {
                store.removeItem(FILE + p);
                store.removeItem(API + p);
            }
            setDirs(dirs().filter((d) => !under(d, path)));
            return Promise.resolve();
        },
        watch(changed) {
            const events = opts.events === undefined ? globalThis : opts.events;
            if (!events) return () => undefined;
            const heard = (e: Event) => {
                const key = (e as StorageEvent).key;
                if (key === null || key.startsWith(FILE) || key === DIRS) changed();
            };
            events.addEventListener("storage", heard);
            return () => events.removeEventListener("storage", heard);
        },
        opened: (path) => store.setItem(OPEN, path),
    };
}

/**
 * A folder over HTTP at `base` (serve.ts): its listing at `files`, a file's text at `files/<path>` with its revision in
 * the ETag, written with PUT (If-Match: the base revision, or If-None-Match: * for a new file; 412 with the file as it
 * is now, or 404 when gone, when refused), deleted with DELETE; `dirs/<path>` made with PUT; `rename` taking
 * {from, to}; and its changes at `events`, as server-sent events named "changed". Its writes carry the header
 * `x-fastrsc`, which a page of another origin cannot send without the server's leave.
 */
export function httpFolder(base: string, opts: {elsewhere: string; opened?: (path: string) => void}): Folder {
    const url = (path: string) => new URL(path.split("/").map(encodeURIComponent).join("/"), base);
    const HEADERS = {"x-fastrsc": "1"};
    const ok = async (r: Response) => {
        if (!r.ok) throw new Error(`${r.url}: ${String(r.status)} ${await r.text()}`);
        return r;
    };
    const revIn = (r: Response) => (r.headers.get("etag") ?? "").replace(/^"|"$/g, "");
    return {
        elsewhere: opts.elsewhere,
        key: `fastrsc.run:${base}:`,
        list: async () => (await (await ok(await fetch(new URL("files", base)))).json()) as Listing,
        async read(path) {
            const r = await fetch(url(`files/${path}`));
            if (r.status === 404) return null;
            return {text: await (await ok(r)).text(), rev: revIn(r)};
        },
        async write(path, text, base) {
            const r = await fetch(url(`files/${path}`), {
                method: "PUT",
                headers: {
                    ...HEADERS,
                    "content-type": "text/plain; charset=utf-8",
                    ...(base === null ? {"if-none-match": "*"} : {"if-match": `"${base}"`}),
                },
                body: text,
            });
            if (r.status === 412) return {ok: false, theirs: {text: await r.text(), rev: revIn(r)}};
            if (r.status === 404 && base !== null) return {ok: false, theirs: null};
            return {ok: true, rev: revIn(await ok(r))};
        },
        async mkdir(path) {
            await ok(await fetch(url(`dirs/${path}`), {method: "PUT", headers: HEADERS}));
        },
        async rename(from, to) {
            await ok(
                await fetch(new URL("rename", base), {
                    method: "POST",
                    headers: {...HEADERS, "content-type": "application/json"},
                    body: JSON.stringify({from, to}),
                }),
            );
        },
        async remove(path) {
            await ok(await fetch(url(`files/${path}`), {method: "DELETE", headers: HEADERS}));
        },
        watch(changed) {
            // fetch rather than EventSource, which node has not: the stream read as it comes, opened again when it ends.
            const stop = new AbortController();
            const stopped = () => stop.signal.aborted;
            const follow = async () => {
                while (!stopped()) {
                    try {
                        const r = await fetch(new URL("events", base), {signal: stop.signal});
                        const reader = (r.body as ReadableStream<Uint8Array>).getReader();
                        const decoder = new TextDecoder();
                        let text = "";
                        for (;;) {
                            const {value, done} = await reader.read();
                            if (done) break;
                            text += decoder.decode(value, {stream: true});
                            let end;
                            while ((end = text.indexOf("\n\n")) >= 0) {
                                const event = text.slice(0, end);
                                text = text.slice(end + 2);
                                if (/^event: (changed|open)$/m.test(event)) changed();
                            }
                        }
                    } catch {
                        // Gone: the stream is opened again in a moment.
                    }
                    if (!stopped()) await new Promise((resolve) => setTimeout(resolve, 1000));
                }
            };
            void follow();
            return () => stop.abort();
        },
        opened: (path) => opts.opened?.(path),
    };
}

/** The folder `fastrsc run` serves this page: the one it was started in. */
export function diskFolder(): Folder {
    const folder = httpFolder(new URL("/", location.href).href, {
        elsewhere: "on disk",
        opened(path) {
            const url = new URL(location.href);
            url.searchParams.set("script", path);
            history.replaceState(null, "", url);
        },
    });
    return {
        ...folder,
        async list() {
            const l = await folder.list();
            const asked = new URLSearchParams(location.search).get("script");
            return asked != null && l.files.some((f) => f.path === asked) ? {...l, open: asked} : l;
        },
    };
}
