// The standard library of a bot script: what the interpreter supports of
// JavaScript's, and nothing else. What TypeScript alone needs is at the end.
//
// undefined is a value, for what is not there: a lookup that finds nothing
// (`bot.nearestNpc(…)`), and the best so far through a loop, which starts as
// `let best: Scenery | undefined = undefined` (or without the `= undefined`).
// It narrows as TypeScript narrows it: `best == undefined`,
// `best === undefined`, `best != undefined`, `best !== undefined`, `!best`,
// `if (best)`, `best ? … : …`, `best!`. A function may return one, typed
// `T | undefined`, with `return undefined`. `best?.distance`, `best?.at(0)` and
// `best?.[i]` read undefined where `best` is, and go on where it is not. A
// function or method is never undefined, so there is no `?.()`.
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
// An object, `{x: 1, name: "tree"}`, is one too: its fields read and written
// as JavaScript's, `o.x`, `o[key]`, `o.x = 2`, `delete o.x`, `"x" in o`,
// `{...o, y: 3}`, and listed in JavaScript's order by `Object.keys(o)`,
// `Object.values(o)` and `Object.entries(o)`. A key is a text, or a number as
// its text. It holds values, no methods, getters or setters, and has no
// prototype: a field is never one of every JavaScript object's own
// (`toString`, `constructor`, `__proto__`), and `for…of` goes through
// `Object.entries(o)`, not `o`.
//
// @cost A step is 42 CPU: a value read, an operation, a call, a statement, a
//   loop's turn. A member's line is what it costs beside the steps of what it is
//   read on and of its arguments, and names the extras that apply:
//   - text: +42 CPU per 32 characters of text written (a template, `+`, a
//     note), compared (the shorter of two) or kept; a whole number written, +84
//     CPU, one with a fraction, +1,680 CPU; a list written, +42 CPU per item.
//   - remainder: `a % b`, +168 CPU, or +378 CPU where the exponent of `a` is
//     more than 53 above that of `b` (`a` some 2^54 times `b` or more).
//   - first change: a list made this tick, as it is first changed: +42 CPU per
//     item.
//   - kept change: a list, Set or Map from an earlier tick, changed: +126 CPU.
//   - object: `{…}`, +252 CPU, and each field as it is added. While it has a
//     shape, 32 fields at most none of which was deleted or added by a computed
//     key, a field the code names (`o.x`) is read for +42 CPU, written for +84
//     and added for +357; else, and by a computed key (`o[k]`), with `in` and
//     `delete`, a field is a Map's key: +126 CPU found, +210 CPU added, and +42
//     CPU per 16 characters of the key. Giving up its shape, +168 CPU per place
//     of the index it takes.
//   - keeping: what a top-level variable, or a list, Set or Map kept, comes to
//     hold: its text as text; a list, Set or Map kept for the first time, +294
//     CPU and +42 CPU per item (a Map's entry, 84), once however many hold it.

interface String {
    /** @cost 84 CPU, +42 CPU per 32 characters */
    readonly length: number;
    /**
     * @cost 84 CPU, +42 CPU per 8 characters of the text and per 4 of what it
     * seeks
     */
    includes(text: string): boolean;
    /**
     * Where `text` first is; -1 when it is not.
     * @cost 84 CPU, +42 CPU per 8 characters of the text and per 4 of what it
     * seeks
     */
    indexOf(text: string): number;
}

interface ReadonlyArray<T> {
    /** @cost 42 CPU */
    readonly length: number;
    /**
     * The item at `index`; from the end when negative.
     * @cost 42 CPU
     */
    at(index: number): T | undefined;
    /**
     * @cost 42 CPU, +42 CPU per 4 items; seeking a text, that times 1 + its
     * characters / 8
     */
    includes(item: T): boolean;
    /**
     * Where `item` first is; -1 when it is not.
     * @cost 42 CPU, +42 CPU per 4 items; seeking a text, that times 1 + its
     * characters / 8
     */
    indexOf(item: T): number;
    /** @cost 42 CPU */
    readonly [n: number]: T;
    /** @cost 42 CPU per item, a for…of's turn or a spread's */
    [Symbol.iterator](): IterableIterator<T>;
}
interface Array<T> {
    /**
     * Written, cut to that many items, or made that long with undefined.
     * @cost 42 CPU; written (`a.length = n`), +42 CPU per item it cuts off or
     * adds; extras: first change, kept change
     */
    length: number;
    /**
     * The item at `index`; from the end when negative.
     * @cost 42 CPU
     */
    at(index: number): T | undefined;
    /**
     * @cost 42 CPU, +42 CPU per 4 items; seeking a text, that times 1 + its
     * characters / 8
     */
    includes(item: T): boolean;
    /**
     * Where `item` first is; -1 when it is not.
     * @cost 42 CPU, +42 CPU per 4 items; seeking a text, that times 1 + its
     * characters / 8
     */
    indexOf(item: T): number;
    /**
     * Its new length.
     * @cost 42 CPU, +42 CPU per item given; extras: first change, kept change,
     * keeping
     */
    push(...items: T[]): number;
    /**
     * Its last item, taken off; undefined when it has none.
     * @cost 42 CPU; extras: first change, kept change
     */
    pop(): T | undefined;
    /**
     * Its first item, taken off; undefined when it has none.
     * @cost 42 CPU; extras: first change, kept change
     */
    shift(): T | undefined;
    /**
     * Its new length.
     * @cost 42 CPU, +42 CPU per item given; extras: first change, kept change,
     * keeping
     */
    unshift(...items: T[]): number;
    /**
     * The `deleteCount` items from `start` (from the end when negative) taken
     * out, all those to the end when it is not given, and `items` put in their
     * place: those taken, a new list.
     * @cost 294 CPU, +42 CPU per item from `start` on and per item given;
     * extras: first change, kept change, keeping
     */
    splice(start: number, deleteCount?: number, ...items: T[]): T[];
    /**
     * Sorted in place, and the list: texts by their characters' codes, as
     * JavaScript's `sort()` orders them; numbers from the least with
     * `(a, b) => a - b`, from the most with `(a, b) => b - a`, the one callback
     * each takes. Items in the same place keep their order, and undefined ones
     * go last. A number sorted without one, a text with one, or NaN, faults.
     * @cost 42 CPU, +42 CPU per item, and +10 CPU per item times the bits of
     * their count (`⌈log2 n⌉`, as many as it passes over them), and each
     * text's text extra that many times; extras: first change, kept change
     */
    sort(this: (string | undefined)[]): this;
    /**
     * @cost 42 CPU, +42 CPU per item, and +10 CPU per item times the bits of
     * their count (`⌈log2 n⌉`, as many as it passes over them), and each
     * text's text extra that many times; extras: first change, kept change
     */
    sort(
        this: (number | undefined)[],
        compare: (a: number, b: number) => number,
    ): this;
    /**
     * Reversed in place, and the list.
     * @cost 42 CPU, +5 CPU per item; extras: first change, kept change
     */
    reverse(): this;
    /**
     * @cost 42 CPU; written (`a[i] = x`), +42 CPU per item it adds past the
     * end; extras: first change, kept change, keeping
     */
    [n: number]: T;
    /** @cost 42 CPU per item, a for…of's turn or a spread's */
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
    /** @cost 42 CPU */
    readonly size: number;
    /** @cost 168 CPU, +42 CPU per 16 characters of a text key */
    has(value: T): boolean;
    /**
     * Its keys, in order: for `for…of` and `[...s.keys()]`.
     * @cost 42 CPU, +42 CPU per entry
     */
    keys(): IterableIterator<T>;
    /**
     * Its keys, in order, as for a Map its values.
     * @cost 42 CPU, +42 CPU per entry
     */
    values(): IterableIterator<T>;
    /**
     * Each key twice, `[key, key]`, as a Map's entries are.
     * @cost 42 CPU, +168 CPU per entry
     */
    entries(): IterableIterator<[T, T]>;
    /** @cost 42 CPU per entry, a for…of's turn or a spread's */
    [Symbol.iterator](): IterableIterator<T>;
}
interface Set<T> extends ReadonlySet<T> {
    /**
     * @cost 252 CPU, +42 CPU per 16 characters of a text key; for a key not
     * there, extras: kept change, keeping; and now and then, as its index
     * grows, +168 CPU per entry and per one deleted since it last grew, and +42
     * CPU per 16 characters of each text key; on one kept from an earlier tick,
     * +42 CPU more per entry and per one deleted, as it is copied to undo
     */
    add(value: T): this;
    /**
     * Whether it was there.
     * @cost 168 CPU, +42 CPU per 16 characters of a text key; where it was
     * there, extras: kept change; and now and then, as the deleted outnumber
     * the entries, +42 CPU per entry and per one deleted, and +42 CPU per 16
     * characters of each text key; on one kept from an earlier tick, +42 CPU
     * more per entry and per one deleted, as it is copied to undo; while a
     * for…of goes through it, that for…of pays this as it ends
     */
    delete(value: T): boolean;
    /**
     * @cost 84 CPU, +42 CPU per entry and per one deleted since it last grew;
     * extras: kept change
     */
    clear(): void;
}
interface SetConstructor {
    /**
     * @cost 42 CPU, +84 CPU per entry given, +42 CPU per 16 characters of a
     * text key; given a Map, +126 CPU more per entry, as its pair is made
     */
    new <T>(items?: Iterable<T>): Set<T>;
}
declare var Set: SetConstructor;

interface ReadonlyMap<K, V> {
    /** @cost 42 CPU */
    readonly size: number;
    /** @cost 168 CPU, +42 CPU per 16 characters of a text key */
    has(key: K): boolean;
    /**
     * The key's value; undefined when it has none.
     * @cost 168 CPU, +42 CPU per 16 characters of a text key
     */
    get(key: K): V | undefined;
    /** @cost 42 CPU, +42 CPU per entry */
    keys(): IterableIterator<K>;
    /** @cost 42 CPU, +42 CPU per entry */
    values(): IterableIterator<V>;
    /** @cost 42 CPU, +168 CPU per entry */
    entries(): IterableIterator<[K, V]>;
    /**
     * Each entry as `[key, value]`.
     * @cost 168 CPU per entry, a for…of's turn or a spread's, as its pair is
     * made
     */
    [Symbol.iterator](): IterableIterator<[K, V]>;
}
interface Map<K, V> extends ReadonlyMap<K, V> {
    /**
     * @cost 252 CPU, +42 CPU per 16 characters of a text key; extras: kept
     * change, keeping; for a new key, now and then, as its index grows, +168
     * CPU per entry and per one deleted since it last grew, and +42 CPU per 16
     * characters of each text key; on one kept from an earlier tick, +42 CPU
     * more per entry and per one deleted, as it is copied to undo
     */
    set(key: K, value: V): this;
    /**
     * Whether it was there.
     * @cost 168 CPU, +42 CPU per 16 characters of a text key; where it was
     * there, extras: kept change; and now and then, as the deleted outnumber
     * the entries, +42 CPU per entry and per one deleted, and +42 CPU per 16
     * characters of each text key; on one kept from an earlier tick, +42 CPU
     * more per entry and per one deleted, as it is copied to undo; while a
     * for…of goes through it, that for…of pays this as it ends
     */
    delete(key: K): boolean;
    /**
     * @cost 84 CPU, +42 CPU per entry and per one deleted since it last grew;
     * extras: kept change
     */
    clear(): void;
}
interface MapConstructor {
    /**
     * Of `[key, value]` lists: a key given twice keeps its first place and its last value.
     * @cost 42 CPU, +84 CPU per entry given, +42 CPU per 16 characters of a
     * text key
     */
    new <K, V>(entries?: Iterable<readonly [K, V]>): Map<K, V>;
}
declare var Map: MapConstructor;

/** @cost 42 CPU */
declare const Infinity: number;

interface Math {
    /**
     * The smallest of the numbers.
     * @cost 42 CPU
     */
    min(...values: number[]): number;
    /**
     * The largest of the numbers.
     * @cost 42 CPU
     */
    max(...values: number[]): number;
    /** @cost 42 CPU */
    abs(x: number): number;
    /**
     * Rounded down.
     * @cost 42 CPU
     */
    floor(x: number): number;
    /**
     * Rounded up.
     * @cost 42 CPU
     */
    ceil(x: number): number;
    /**
     * Rounded to the nearest whole number.
     * @cost 42 CPU
     */
    round(x: number): number;
    /** @cost 42 CPU */
    sqrt(x: number): number;
}
declare const Math: Math;

interface ObjectConstructor {
    /**
     * Its fields' names: those that are whole numbers first, by number, then the rest in the order they were added.
     * @cost 42 CPU, +42 CPU per field; where a field's name is a whole number,
     * +42 CPU per field times the bits of their count, as they are sorted
     */
    keys(o: object): string[];
    /**
     * Its fields' values, in `keys`' order.
     * @cost 42 CPU, +42 CPU per field; where a field's name is a whole number,
     * +42 CPU per field times the bits of their count, as they are sorted
     */
    values<T>(o: {readonly [field: string]: T}): T[];
    /**
     * Its fields as `[name, value]` lists, in `keys`' order.
     * @cost 42 CPU, +168 CPU per field; where a field's name is a whole number,
     * +42 CPU per field times the bits of their count, as they are sorted
     */
    entries<T>(o: {readonly [field: string]: T}): [string, T][];
    /**
     * The fields of each of `from` set in `o`, in order, each in `keys`' order: `o`.
     * @cost 42 CPU, +42 CPU per field copied, and each set as `o[k] = v` sets
     * it, named where the object it is copied from has a shape; extras: object,
     * kept change, keeping
     */
    assign<T extends object>(o: T, ...from: (object | null | undefined)[]): T;
}
declare const Object: ObjectConstructor;

interface ArrayConstructor {
    /**
     * Whether it is a list.
     * @cost 42 CPU
     */
    isArray(arg: unknown): arg is unknown[];
}
declare const Array: ArrayConstructor;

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
