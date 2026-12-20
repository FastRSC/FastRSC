// A person's bot files as modules: which are scripts and compiling one with the files it imports (the compiler's), and
// the imports a move of files rewrites. Paths are relative to the folder's root ("scripts/miner.ts"), with no leading
// slash.

export {checkModule, compileModules, isRunnable} from "./compiler.ts";
export type {FileError} from "./ir.ts";

/** The files' texts by path. */
export type Files = ReadonlyMap<string, string>;

const dirOf = (path: string) => path.slice(0, path.lastIndexOf("/") + 1);

/** `spec`, a relative import in a file in `dir`, as the path of the file it names; null when it leaves the root. */
export function resolveImport(dir: string, spec: string): string | null {
    const parts = dir.split("/").filter((p) => p !== "");
    for (const p of spec.split("/")) {
        if (p === "..") {
            if (parts.length === 0) return null;
            parts.pop();
        } else if (p !== "." && p !== "") parts.push(p);
    }
    const path = parts.join("/");
    return path.endsWith(".ts") ? path : `${path}.ts`;
}

/** The import of `target` from a file in `dir`: relative, without the extension. */
export function importSpec(dir: string, target: string): string {
    const from = dir.split("/").filter((p) => p !== "");
    const to = target.replace(/\.ts$/, "").split("/");
    let same = 0;
    while (same < from.length && same < to.length - 1 && from[same] === to[same]) same++;
    const up = from.length - same;
    return (up === 0 ? "./" : "../".repeat(up)) + to.slice(same).join("/");
}

/** A relative import or export's module name, in its quotes. */
const IMPORT = /(\b(?:from|import)\s*)(["'])(\.\.?\/[^"'\n]*)\2/g;

/** `entry` and the person's files it imports, and theirs: the files a run of it reads. */
export function importedFiles(files: Files, entry: string): Set<string> {
    const seen = new Set<string>();
    const visit = (path: string) => {
        const text = files.get(path);
        if (text === undefined || seen.has(path)) return;
        seen.add(path);
        for (const m of text.matchAll(IMPORT)) {
            const target = resolveImport(dirOf(path), m[3]);
            if (target !== null) visit(target);
        }
    };
    visit(entry);
    return seen;
}

/**
 * The texts that change when the files are moved as `moved` says (old path to new): each import of a moved file, and a
 * moved file's imports of the others, written again from the importer's new place. Keyed by each file's new path.
 */
export function movedImports(files: Files, moved: ReadonlyMap<string, string>): Map<string, string> {
    const out = new Map<string, string>();
    for (const [path, text] of files) {
        const now = moved.get(path) ?? path;
        const fromDir = dirOf(path);
        const toDir = dirOf(now);
        const next = text.replace(IMPORT, (all, head: string, quote: string, spec: string) => {
            const target = resolveImport(fromDir, spec);
            if (target === null) return all;
            const targetNow = moved.get(target);
            if (targetNow === undefined && fromDir === toDir) return all;
            return `${head}${quote}${importSpec(toDir, targetNow ?? target)}${quote}`;
        });
        if (next !== text) out.set(now, next);
    }
    return out;
}
