// The bots' memory as the page keeps it between runs and visits: each part in the browser's storage, its bytes as
// base64 (game/engine.ts's `MemoryPart`). A bot's is its character's, the world's its realm's, the user's one.
import type {Realm} from "./lang/api.ts";
import type {MemoryKind, MemoryPart} from "./game/engine.ts";

const PREFIX = "fastrsc.lab.memory";

/** A part's key in the browser's storage: the world's by the realm it is of. */
export function memoryKey(kind: MemoryKind, name: string, realm: Realm): string {
    if (kind === "bot") return `${PREFIX}.bot.${name}`;
    return kind === "world" ? `${PREFIX}.world.${realm}` : `${PREFIX}.user`;
}

export function toBase64(bytes: Uint8Array): string {
    let s = "";
    for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return btoa(s);
}

/** `toBase64`'s bytes; null for text that is not base64. */
export function fromBase64(text: string): Uint8Array | null {
    try {
        const s = atob(text);
        const out = new Uint8Array(s.length);
        for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
        return out;
    } catch {
        return null;
    }
}

/** What the browser keeps under a key: `get` and `set`, as `localStorage` does. */
export interface Kept {
    getItem(key: string): string | null;
    setItem(key: string, value: string): void;
}

/**
 * The memory a run of `realm` starts with, for the bots named `bots`: each part kept, none for one never kept. A bot's
 * memory stays kept when it leaves the run, for the next of its name.
 */
export function keptMemory(kept: Kept, bots: readonly string[], realm: Realm): MemoryPart[] {
    const parts: MemoryPart[] = [];
    for (const [kind, name] of [
        ...bots.map((b) => ["bot", b] as const),
        ["world", ""] as const,
        ["user", ""] as const,
    ]) {
        const text = kept.getItem(memoryKey(kind, name, realm));
        const bytes = text === null ? null : fromBase64(text);
        if (bytes !== null) parts.push({kind, name, bytes});
    }
    return parts;
}

/** Parts a run of `realm` changed, kept for the next. */
export function keepMemory(kept: Kept, parts: readonly MemoryPart[], realm: Realm): void {
    for (const p of parts) kept.setItem(memoryKey(p.kind, p.name, realm), toBase64(p.bytes));
}
