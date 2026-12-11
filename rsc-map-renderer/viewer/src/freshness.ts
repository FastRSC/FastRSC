/**
 * How a file whose name never changes is read so that a new bake's copy reaches the page: `stamp`, the bake's, goes on
 * its URL as `?v=`, and `revalidate` has the browser ask the server on each read whether its cached copy is current.
 */
export interface Freshness {
    stamp: string | null;
    revalidate: boolean;
}

/** `url` with `freshness`'s stamp as `?v=`, if any; `url` may be relative. */
export function stamped(url: string, freshness: Freshness): string {
    if (freshness.stamp == null) return url;
    return `${url}${url.includes("?") ? "&" : "?"}v=${encodeURIComponent(freshness.stamp)}`;
}

/** The fetch options that read a file fresh by `freshness`. */
export function freshInit(freshness: Freshness): RequestInit {
    return freshness.revalidate ? {cache: "no-cache"} : {};
}
