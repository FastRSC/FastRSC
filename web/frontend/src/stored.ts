/**
 * What this browser keeps under `key` (localStorage), or null: a browser without storage, or one that refuses it,
 * starts from each page's default every time.
 */
export function readStored(key: string): string | null {
    try {
        return localStorage.getItem(key);
    } catch {
        return null;
    }
}

/** Keeps `value` under `key`, or forgets the key for null; kept for this page alone where storage is refused. */
export function writeStored(key: string, value: string | null): void {
    try {
        if (value === null) localStorage.removeItem(key);
        else localStorage.setItem(key, value);
    } catch {
        // Kept for this page alone.
    }
}
