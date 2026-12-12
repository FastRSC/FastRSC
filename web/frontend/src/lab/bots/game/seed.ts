// A run's seed (session.ts): a long, as decimal text.

const LONG = /^-?\d{1,19}$/;

/** Whether `text` is a seed: a long, as decimal text. */
export function isSeed(text: string): boolean {
    if (!LONG.test(text)) return false;
    const n = BigInt(text);
    return n >= -(1n << 63n) && n < 1n << 63n;
}

/** A fresh random seed. */
export function randomSeed(): string {
    return BigInt.asIntN(64, crypto.getRandomValues(new BigUint64Array(1))[0]).toString();
}
