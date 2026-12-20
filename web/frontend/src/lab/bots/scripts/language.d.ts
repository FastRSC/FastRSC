// The standard library of a bot script: what the interpreter supports of
// JavaScript's, and nothing else. What TypeScript alone needs is at the end.
//
// undefined is a value, for what is not there: a lookup that finds nothing
// (`bot.nearestNpc(…)`), and the best so far through a loop, which starts as
// `let best: Scenery | undefined = undefined` (or without the `= undefined`).
// It narrows as TypeScript narrows it: `best == undefined`,
// `best === undefined`, `best != undefined`, `best !== undefined`, `!best`,
// `if (best)`, `best ? … : …`, `best!`. A function may return one, typed
// `T | undefined`, with `return undefined`. `best?.distance` and `best?.at(0)`
// read undefined where `best` is, and go on where it is not; `?.[i]` is written
// `?.at(i)`.
//
// `??` goes on past what is not there, a value's undefined or an action's
// done(): `best ?? other` is `other` where `best` is undefined,
// `chop() ?? bot.walk(1, 2)` walks where chop() is done. A value is never
// done() and an action never undefined, so each `??` is one or the other:
// comparing an action with undefined is an error, where `==` and `===` would
// part.
//
// A list, a Set and a Map are each one object, wherever it is held: a change
// to it, `a.push(x)`, `a[i] = x`, `s.add(x)`, is seen through every variable
// and list that holds it, this tick and the next.
//
// @cost A step is 14 mCPU: a value read, an operation, a call, a statement, a
//   loop's turn. A member's line is what it costs beside the steps of what it is
//   read on and of its arguments, and names the extras that apply:
//   - text: +14 mCPU per 32 characters of text written (a template, `+`, a
//     note), compared (the shorter of two) or kept; a number written with a
//     fraction, +560 mCPU; a list written, +14 mCPU per item.
//   - first change: a list made this tick, as it is first changed: +14 mCPU per
//     item.
//   - kept change: a list, Set or Map from an earlier tick, changed: +14 mCPU.
//   - keeping: what a top-level variable, or a list, Set or Map kept, comes to
//     hold: its text as text; a list, Set or Map kept for the first time, +56
//     mCPU and +14 mCPU per item (a Map's entry, 28), once however many hold
//     it.

interface String {
    /** @cost 14 mCPU, +14 mCPU per 32 characters */
    readonly length: number;
    /** @cost 14 mCPU, +14 mCPU per 8 characters of both texts */
    includes(text: string): boolean;
    /**
     * Where `text` first is; -1 when it is not.
     * @cost 14 mCPU, +14 mCPU per 8 characters of both texts
     */
    indexOf(text: string): number;
}

interface ReadonlyArray<T> {
    /** @cost 14 mCPU */
    readonly length: number;
    /**
     * The item at `index`; from the end when negative.
     * @cost 14 mCPU
     */
    at(index: number): T | undefined;
    /**
     * @cost 14 mCPU, +14 mCPU per 4 items; seeking a text, that times 1 + its
     * characters / 8
     */
    includes(item: T): boolean;
    /**
     * Where `item` first is; -1 when it is not.
     * @cost 14 mCPU, +14 mCPU per 4 items; seeking a text, that times 1 + its
     * characters / 8
     */
    indexOf(item: T): number;
    /** @cost 14 mCPU */
    readonly [n: number]: T;
    /** @cost 14 mCPU per item, a for…of's turn or a spread's */
    [Symbol.iterator](): IterableIterator<T>;
}
interface Array<T> {
    /** @cost 14 mCPU */
    readonly length: number;
    /**
     * The item at `index`; from the end when negative.
     * @cost 14 mCPU
     */
    at(index: number): T | undefined;
    /**
     * @cost 14 mCPU, +14 mCPU per 4 items; seeking a text, that times 1 + its
     * characters / 8
     */
    includes(item: T): boolean;
    /**
     * Where `item` first is; -1 when it is not.
     * @cost 14 mCPU, +14 mCPU per 4 items; seeking a text, that times 1 + its
     * characters / 8
     */
    indexOf(item: T): number;
    /**
     * Its new length.
     * @cost 14 mCPU, +14 mCPU per item given; extras: first change, kept
     * change, keeping
     */
    push(...items: T[]): number;
    /**
     * Its last item, taken off; undefined when it has none.
     * @cost 14 mCPU; extras: first change, kept change
     */
    pop(): T | undefined;
    /**
     * Its first item, taken off; undefined when it has none.
     * @cost 14 mCPU; extras: first change, kept change
     */
    shift(): T | undefined;
    /**
     * Its new length.
     * @cost 14 mCPU, +14 mCPU per item given; extras: first change, kept
     * change, keeping
     */
    unshift(...items: T[]): number;
    /**
     * @cost 14 mCPU; written (`a[i] = x`), +14 mCPU per item it adds past the
     * end; extras: first change, kept change, keeping
     */
    [n: number]: T;
    /** @cost 14 mCPU per item, a for…of's turn or a spread's */
    [Symbol.iterator](): IterableIterator<T>;
}

// A Set and a Map keep their entries in the order each key was first given. A key
// is found by its value: numbers, texts, booleans, defs (two of the same def are
// one key) and Ticks; a list, a thing seen, a command, a Set or a Map by itself,
// as `==` compares them. `has`, `get`, `add`, `set` and `delete` take as long
// however many entries there are, but for `add` and `set` now and then, as its
// index grows. A for…of goes on to the entries added as it goes, and past those
// deleted, as JavaScript's does. Hand the game a list, `[...s]`, not a Set.
interface ReadonlySet<T> {
    /** @cost 14 mCPU */
    readonly size: number;
    /** @cost 56 mCPU, +14 mCPU per 16 characters of a text key */
    has(value: T): boolean;
    /**
     * Its keys, in order: for `for…of` and `[...s.keys()]`.
     * @cost 14 mCPU, +14 mCPU per entry
     */
    keys(): IterableIterator<T>;
    /**
     * Its keys, in order, as for a Map its values.
     * @cost 14 mCPU, +14 mCPU per entry
     */
    values(): IterableIterator<T>;
    /**
     * Each key twice, `[key, key]`, as a Map's entries are.
     * @cost 14 mCPU, +42 mCPU per entry
     */
    entries(): IterableIterator<[T, T]>;
    /** @cost 14 mCPU per entry, a for…of's turn or a spread's */
    [Symbol.iterator](): IterableIterator<T>;
}
interface Set<T> extends ReadonlySet<T> {
    /**
     * @cost 84 mCPU, +14 mCPU per 16 characters of a text key; for a key not
     * there, extras: kept change, keeping; and now and then, as its index
     * grows, +28 mCPU per entry and per one deleted since it last grew, and +14
     * mCPU per 16 characters of each text key; on one kept from an earlier
     * tick, +14 mCPU more per entry and per one deleted, as it is copied to
     * undo
     */
    add(value: T): this;
    /**
     * Whether it was there.
     * @cost 56 mCPU, +14 mCPU per 16 characters of a text key; where it was
     * there, extras: kept change; and now and then, as the deleted outnumber
     * the entries, +14 mCPU per entry and per one deleted, and +14 mCPU per 16
     * characters of each text key; on one kept from an earlier tick, +14 mCPU
     * more per entry and per one deleted, as it is copied to undo; while a
     * for…of goes through it, that for…of pays this as it ends
     */
    delete(value: T): boolean;
    /**
     * @cost 28 mCPU, +14 mCPU per entry and per one deleted since it last grew;
     * extras: kept change
     */
    clear(): void;
}
interface SetConstructor {
    /**
     * @cost 14 mCPU, +28 mCPU per entry given, +14 mCPU per 16 characters of a
     * text key; given a Map, +28 mCPU more per entry, as its pair is made
     */
    new <T>(items?: Iterable<T>): Set<T>;
}
declare var Set: SetConstructor;

interface ReadonlyMap<K, V> {
    /** @cost 14 mCPU */
    readonly size: number;
    /** @cost 56 mCPU, +14 mCPU per 16 characters of a text key */
    has(key: K): boolean;
    /**
     * The key's value; undefined when it has none.
     * @cost 56 mCPU, +14 mCPU per 16 characters of a text key
     */
    get(key: K): V | undefined;
    /** @cost 14 mCPU, +14 mCPU per entry */
    keys(): IterableIterator<K>;
    /** @cost 14 mCPU, +14 mCPU per entry */
    values(): IterableIterator<V>;
    /** @cost 14 mCPU, +42 mCPU per entry */
    entries(): IterableIterator<[K, V]>;
    /**
     * Each entry as `[key, value]`.
     * @cost 42 mCPU per entry, a for…of's turn or a spread's, as its pair is
     * made
     */
    [Symbol.iterator](): IterableIterator<[K, V]>;
}
interface Map<K, V> extends ReadonlyMap<K, V> {
    /**
     * @cost 84 mCPU, +14 mCPU per 16 characters of a text key; extras: kept
     * change, keeping; for a new key, now and then, as its index grows, +28
     * mCPU per entry and per one deleted since it last grew, and +14 mCPU per
     * 16 characters of each text key; on one kept from an earlier tick, +14
     * mCPU more per entry and per one deleted, as it is copied to undo
     */
    set(key: K, value: V): this;
    /**
     * Whether it was there.
     * @cost 56 mCPU, +14 mCPU per 16 characters of a text key; where it was
     * there, extras: kept change; and now and then, as the deleted outnumber
     * the entries, +14 mCPU per entry and per one deleted, and +14 mCPU per 16
     * characters of each text key; on one kept from an earlier tick, +14 mCPU
     * more per entry and per one deleted, as it is copied to undo; while a
     * for…of goes through it, that for…of pays this as it ends
     */
    delete(key: K): boolean;
    /**
     * @cost 28 mCPU, +14 mCPU per entry and per one deleted since it last grew;
     * extras: kept change
     */
    clear(): void;
}
interface MapConstructor {
    /**
     * Of `[key, value]` lists: a key given twice keeps its first place and its last value.
     * @cost 14 mCPU, +28 mCPU per entry given, +14 mCPU per 16 characters of a
     * text key
     */
    new <K, V>(entries?: Iterable<readonly [K, V]>): Map<K, V>;
}
declare var Map: MapConstructor;

/** @cost 14 mCPU */
declare const Infinity: number;

interface Math {
    /**
     * The smallest of the numbers.
     * @cost 14 mCPU
     */
    min(...values: number[]): number;
    /**
     * The largest of the numbers.
     * @cost 14 mCPU
     */
    max(...values: number[]): number;
    /** @cost 14 mCPU */
    abs(x: number): number;
    /**
     * Rounded down.
     * @cost 14 mCPU
     */
    floor(x: number): number;
    /**
     * Rounded up.
     * @cost 14 mCPU
     */
    ceil(x: number): number;
    /**
     * Rounded to the nearest whole number.
     * @cost 14 mCPU
     */
    round(x: number): number;
    /** @cost 14 mCPU */
    sqrt(x: number): number;
}
declare const Math: Math;

// TypeScript needs these to check a script; no script calls them.

interface Object {}
interface Function {}
interface CallableFunction extends Function {}
interface NewableFunction extends Function {}
interface IArguments {}
interface Boolean {}
interface Number {}
interface RegExp {}

interface SymbolConstructor {
    readonly iterator: unique symbol;
}
declare var Symbol: SymbolConstructor;
interface IteratorResult<T> {
    done?: boolean;
    value: T;
}
// The type parameters TypeScript's checker requires of these; a bot uses only
// the first.
interface Iterator<T, TReturn = unknown, TNext = unknown> {
    next(...value: [] | [TNext]): IteratorResult<T>;
    return?(value?: TReturn): IteratorResult<T>;
}
interface Iterable<T, TReturn = unknown, TNext = unknown> {
    [Symbol.iterator](): Iterator<T, TReturn, TNext>;
}
interface IterableIterator<
    T,
    TReturn = unknown,
    TNext = unknown,
> extends Iterator<T, TReturn, TNext> {
    [Symbol.iterator](): IterableIterator<T, TReturn, TNext>;
}

interface PromiseLike<T> {
    then<R>(done: (value: T) => R | PromiseLike<R>): PromiseLike<R>;
}
interface Promise<T> {
    then<R>(done: (value: T) => R | PromiseLike<R>): Promise<R>;
}
/** What TypeScript checks an async function with. */
interface PromiseConstructor {}
declare var Promise: PromiseConstructor;

interface TemplateStringsArray extends ReadonlyArray<string> {}
