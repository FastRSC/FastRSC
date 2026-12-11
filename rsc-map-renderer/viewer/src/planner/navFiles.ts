import {type Freshness, freshInit, stamped} from "../freshness.ts";

/**
 * The planner's files as its worker reads them: absolute URLs, resolved on the page, whose asset root a worker does not
 * share, and whether each read revalidates its cached copy.
 */
export interface NavFiles {
    runtime: string;
    wasm: string;
    snapshot: string;
    revalidate: boolean;
}

/** The planner's files under the asset root, as `/api/...` paths. */
export const NAV_PATHS = Object.freeze({
    runtime: "/api/nav/wasm-gc-module-runtime.js",
    wasm: "/api/nav/nav.wasm",
    snapshot: "/api/nav/world.snap.gz",
});

/**
 * {@link NAV_PATHS} through `asset` (an `/api/...` path to its URL, maybe relative to `href`), read fresh by
 * `freshness`.
 */
export function navFiles(asset: (path: string) => string, href: string, freshness: Freshness): NavFiles {
    const at = (path: string) => new URL(stamped(asset(path), freshness), href).href;
    return {
        runtime: at(NAV_PATHS.runtime),
        wasm: at(NAV_PATHS.wasm),
        snapshot: at(NAV_PATHS.snapshot),
        revalidate: freshness.revalidate,
    };
}

/** What the planner loads from {@link NavFiles}: its engine's runtime, as `load` imports it, and the bytes it reads. */
export interface NavLoad<R> {
    runtime: R;
    wasm: ArrayBuffer;
    snapshot: ArrayBuffer;
}

/**
 * Fetches `files` with `get` and imports the runtime with `load`. An import cannot revalidate, so with `revalidate`
 * the runtime's URL carries a hash of the module it comes with: a new module brings its own runtime.
 *
 * @throws on a file's error status, naming its path
 */
export async function loadNav<R>(
    files: NavFiles,
    get: (url: string, init: RequestInit) => Promise<Response>,
    load: (url: string) => Promise<R>,
): Promise<NavLoad<R>> {
    const init = freshInit({stamp: null, revalidate: files.revalidate});
    const download = async (which: "wasm" | "snapshot") => {
        const r = await get(files[which], init);
        if (!r.ok) throw new Error(`${NAV_PATHS[which]} → ${r.status}`);
        return r.arrayBuffer();
    };
    const wasm = download("wasm");
    const runtime = files.revalidate
        ? wasm.then((w) => load(stamped(files.runtime, {stamp: fnv1a(w), revalidate: true})))
        : load(files.runtime);
    const [r, w, snapshot] = await Promise.all([runtime, wasm, download("snapshot")]);
    return {runtime: r, wasm: w, snapshot};
}

/** FNV-1a over `bytes`, 32 bits in hex. */
function fnv1a(bytes: ArrayBuffer): string {
    let h = 0x811c9dc5;
    for (const b of new Uint8Array(bytes)) h = Math.imul(h ^ b, 0x01000193);
    return (h >>> 0).toString(16);
}
