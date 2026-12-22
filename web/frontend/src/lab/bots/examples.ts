// The lab's examples: the shipped scripts (scriptSources.ts STARTER), always as shipped, in a read-only folder of their
// own beside the person's files. One runs as it is; a copy of one is the person's to edit.

import {browserKeys, type Folder, revOf, type Store} from "./folder.ts";

/** The examples' folder. */
export const EXAMPLES = "examples";

const under = (path: string, dir: string) => path === dir || path.startsWith(`${dir}/`);

/** Whether `path` is the examples' folder or in it. */
export const isExample = (path: string) => under(path, EXAMPLES);

/** The example of the shipped script `name`. */
export const exampleOf = (name: string) => `${EXAMPLES}/${name}`;

const readOnly = (path: string) => Promise.reject(new Error(`${path} is read-only`));

/**
 * `folder` with `shipped`'s scripts in the examples' folder: listed and read as files, and neither written, made,
 * moved nor deleted, nor anything moved into their folder. What `folder` holds of that folder is not shown.
 */
export function withExamples(folder: Folder, shipped: ReadonlyMap<string, string>): Folder {
    const texts = new Map([...shipped].map(([name, text]) => [exampleOf(name), text] as const));
    return {
        ...folder,
        async list() {
            const l = await folder.list();
            return {
                ...l,
                files: [
                    ...l.files.filter((f) => !isExample(f.path)),
                    ...[...texts].map(([path, text]) => ({path, rev: revOf(text)})),
                ],
                dirs: [...l.dirs.filter((d) => !isExample(d)), EXAMPLES],
            };
        },
        read(path) {
            const text = texts.get(path);
            if (text !== undefined) return Promise.resolve({text, rev: revOf(text)});
            return isExample(path) ? Promise.resolve(null) : folder.read(path);
        },
        write: (path, text, base) => (isExample(path) ? readOnly(path) : folder.write(path, text, base)),
        mkdir: (path) => (isExample(path) ? readOnly(path) : folder.mkdir(path)),
        rename: (from, to) =>
            isExample(from) ? readOnly(from) : isExample(to) ? readOnly(to) : folder.rename(from, to),
        remove: (path) => (isExample(path) ? readOnly(path) : folder.remove(path)),
    };
}

/** `name`, or the first of `name-2.ts`, `name-3.ts`, … that `taken` does not hold. */
export function freeName(name: string, taken: (path: string) => boolean): string {
    if (!taken(name)) return name;
    const stem = name.endsWith(".ts") ? name.slice(0, -3) : name;
    for (let i = 2; ; i++) {
        const next = `${stem}-${String(i)}.ts`;
        if (!taken(next)) return next;
    }
}

/**
 * A browser folder under `prefix` in `store` made over to the examples, once: each file whose text is a shipped script's
 * as it was shipped (`shipped`, its revisions by name, or `current`'s text) is not the person's work, and is deleted; the
 * editor's tabs, the script Run runs, the bots' scripts and the file to open first that named one name its example
 * now. A file edited from one is the person's, and stays. What the folder held in the examples' folder moves to a
 * folder of a free name, and what named it with it. The paths deleted.
 */
export function madeOverToExamples(
    store: Store,
    shipped: ReadonlyMap<string, ReadonlySet<string>>,
    current: ReadonlyMap<string, string>,
    prefix = "fastrsc.lab.",
): string[] {
    const MADE = `${prefix}examples`;
    if (store.getItem(MADE) !== null) return [];
    const {file: FILE, api: API} = browserKeys(prefix);
    const DIRS = `${prefix}dirs`;
    const ofRev = new Map<string, string>();
    for (const [name, revs] of shipped) for (const r of revs) ofRev.set(r, name);
    for (const [name, text] of current) ofRev.set(revOf(text), name);
    const paths = Array.from({length: store.length}, (_, i) => store.key(i) ?? "")
        .filter((k) => k.startsWith(FILE))
        .map((k) => k.slice(FILE.length));
    const dirs = JSON.parse(store.getItem(DIRS) ?? "[]") as string[];
    const top = new Set([...paths, ...dirs].map((p) => p.split("/")[0]));
    let aside = `${EXAMPLES}-2`;
    for (let i = 3; top.has(aside); i++) aside = `${EXAMPLES}-${String(i)}`;
    const move = (from: string, to: string) => {
        for (const k of [FILE, API]) {
            const v = store.getItem(k + from);
            store.removeItem(k + from);
            if (v !== null) store.setItem(k + to, v);
        }
    };
    const asideOf = (path: string) => aside + path.slice(EXAMPLES.length);
    const example = new Map<string, string>();
    for (const path of paths) {
        if (isExample(path)) {
            move(path, asideOf(path));
            continue;
        }
        const name = ofRev.get(revOf(store.getItem(FILE + path) ?? ""));
        if (name === undefined) continue;
        store.removeItem(FILE + path);
        store.removeItem(API + path);
        example.set(path, exampleOf(name));
    }
    store.setItem(DIRS, JSON.stringify(dirs.map((d) => (isExample(d) ? asideOf(d) : d))));
    const to = (p: unknown) => (typeof p !== "string" ? p : (example.get(p) ?? (isExample(p) ? asideOf(p) : p)));
    const rewrite = (key: string, f: (v: unknown) => unknown) => {
        const v = store.getItem(key);
        if (v === null) return;
        try {
            store.setItem(key, JSON.stringify(f(JSON.parse(v))));
        } catch {
            // Not ours: left as it is.
        }
    };
    rewrite(`${prefix}tabs`, (v) => {
        const e = v as {tabs?: unknown; active?: unknown};
        return {...e, tabs: Array.isArray(e.tabs) ? e.tabs.map(to) : e.tabs, active: to(e.active)};
    });
    rewrite(`${prefix}fleet`, (v) =>
        Array.isArray(v) ? v.map((b: unknown) => ({...(b as object), entry: to((b as {entry?: unknown}).entry)})) : v,
    );
    for (const key of [`${prefix}run`, `${prefix}open`]) {
        const v = store.getItem(key);
        if (v !== null) store.setItem(key, to(v) as string);
    }
    store.setItem(MADE, "1");
    return [...example.keys()];
}
