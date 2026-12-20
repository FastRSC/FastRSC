// What a lab bot's answers are read from, for the runtime's watch (bot-lang-rs watch.rs): a tick skips its script while
// none of the inputs its last run read from has changed. An input is a part of what the bot's client holds, or a fact
// told from it in bounded steps; its version is a 64-bit digest of it, or a count the client keeps of its changes.
// The watch asks an input's version, never a script's question: nothing here searches, or steps a navigator.

/** A version: two 32-bit halves. */
export type Version = readonly [number, number];

const F64 = new Float64Array(1);
const U32 = new Uint32Array(F64.buffer);

/** Two 32-bit hashes of different mixing, taken together: FNV-1a's, and Murmur3's finalizer over a running sum. */
class Hash {
    a = 0x811c9dc5;
    b = 0x9747b28c;

    word(x: number): void {
        this.a = Math.imul(this.a ^ x, 0x01000193);
        let k = Math.imul(x ^ this.b, 0xcc9e2d51);
        k = (k << 15) | (k >>> 17);
        this.b = (Math.imul(this.b ^ Math.imul(k, 0x1b873593), 5) + 0xe6546b64) | 0;
    }

    /** A number by its bits: NaN, the infinities and -0 each their own. */
    number(x: number): void {
        F64[0] = x;
        this.word(U32[0]);
        this.word(U32[1]);
    }

    text(s: string): void {
        this.word(s.length);
        for (let i = 0; i < s.length; i++) this.word(s.charCodeAt(i));
    }

    done(): Version {
        let h = this.b ^ this.a;
        h = Math.imul(h ^ (h >>> 16), 0x85ebca6b);
        h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35);
        return [this.a >>> 0, (h ^ (h >>> 16)) >>> 0];
    }
}

/** The deepest a digested value nests: what the client holds is flat lists and maps of records. */
const DEEPEST = 8;

function put(h: Hash, x: unknown, depth: number): void {
    if (depth > DEEPEST) throw new Error("an input nested too deep to digest");
    switch (typeof x) {
        case "number":
            h.word(1);
            h.number(x);
            return;
        case "string":
            h.word(2);
            h.text(x);
            return;
        case "boolean":
            h.word(x ? 3 : 4);
            return;
        case "undefined":
            h.word(5);
            return;
        case "bigint":
            h.word(6);
            h.text(x.toString());
            return;
        case "object":
            break;
        default:
            throw new Error(`an input of a ${typeof x}`);
    }
    if (x === null) {
        h.word(7);
    } else if (x instanceof Int32Array) {
        // The world's collision flags: a word each.
        h.word(13);
        h.word(x.length);
        for (const v of x) h.word(v);
    } else if (Array.isArray(x) || ArrayBuffer.isView(x)) {
        const xs = x as ArrayLike<unknown> & Iterable<unknown>;
        h.word(8);
        h.word(xs.length);
        for (const v of xs) put(h, v, depth + 1);
    } else if (x instanceof Map) {
        h.word(9);
        h.word(x.size);
        for (const [k, v] of x) {
            put(h, k, depth + 1);
            put(h, v, depth + 1);
        }
    } else if (x instanceof Set) {
        h.word(10);
        h.word(x.size);
        for (const v of x) put(h, v, depth + 1);
    } else {
        h.word(11);
        for (const k in x) {
            h.text(k);
            put(h, (x as Record<string, unknown>)[k], depth + 1);
        }
        h.word(12);
    }
}

/** A value's version: its digest, by all it holds. */
export function digest(x: unknown): Version {
    const h = new Hash();
    put(h, x, 0);
    return h.done();
}

/** A count's version. */
export const counted = (n: number): Version => [Math.floor(n / 0x100000000) >>> 0, n >>> 0];

/**
 * `raw` behind a property each of its own: read while `on()`, a property says so to `note`, by `root` and its name.
 * So what is read of `raw` through it is known, whatever reads it. A method is read as a property is: the input it
 * stands for is the caller's to name (`ALIASES` in facts.ts).
 */
export function tracked<T extends object>(raw: T, root: string, on: () => boolean, note: (input: string) => void): T {
    const out = {} as T;
    const seen = new Set<string>();
    for (
        let o: object | null = raw;
        o !== null && o !== Object.prototype;
        o = Object.getPrototypeOf(o) as object | null
    ) {
        for (const prop of Object.getOwnPropertyNames(o)) {
            if (prop === "constructor" || seen.has(prop)) continue;
            seen.add(prop);
            const input = `${root}.${prop}`;
            Object.defineProperty(out, prop, {
                enumerable: true,
                get: () => {
                    if (on()) note(input);
                    const x: unknown = (raw as Record<string, unknown>)[prop];
                    return typeof x === "function" ? (x.bind(raw) as unknown) : x;
                },
            });
        }
    }
    return out;
}
