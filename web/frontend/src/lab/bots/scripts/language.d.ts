// The standard library of a bot script: what the interpreter supports of JavaScript's, and nothing else. TypeScript
// needs the empty interfaces, `Promise` for async functions, and `Symbol` and the iterator types for
// `for (const x of list)`.
//
// undefined is a value, for what is not there yet: the best so far through a loop starts as `let best: Scenery |
// undefined = undefined` (or without the `= undefined`), and narrows as TypeScript narrows it: `best == undefined`,
// `best != undefined`, `!best`, `best ? … : …`, `best!`, `best ?? other`. A function may return one, typed `T |
// undefined`, with `return undefined`. `?.` is not supported: test for undefined first. null is an action's alone
// (`done()`): comparing an action with undefined is an error, where `==` and `===` would part.

interface Object {}
interface Function {}
interface CallableFunction extends Function {}
interface NewableFunction extends Function {}
interface IArguments {}
interface Boolean {}
interface Number {}
interface RegExp {}
interface String {
    readonly length: number;
    includes(text: string): boolean;
    /** Where `text` first is; -1 when it is not. */
    indexOf(text: string): number;
}

interface SymbolConstructor {
    readonly iterator: unique symbol;
}
declare var Symbol: SymbolConstructor;
interface IteratorResult<T> {
    done?: boolean;
    value: T;
}
// The type parameters TypeScript's checker requires of these; a bot uses only the first.
interface Iterator<T, TReturn = unknown, TNext = unknown> {
    next(...value: [] | [TNext]): IteratorResult<T>;
    return?(value?: TReturn): IteratorResult<T>;
}
interface Iterable<T, TReturn = unknown, TNext = unknown> {
    [Symbol.iterator](): Iterator<T, TReturn, TNext>;
}
interface IterableIterator<T, TReturn = unknown, TNext = unknown> extends Iterator<T, TReturn, TNext> {
    [Symbol.iterator](): IterableIterator<T, TReturn, TNext>;
}

interface ReadonlyArray<T> {
    readonly length: number;
    /** The item at `index`; from the end when negative. */
    at(index: number): T | undefined;
    includes(item: T): boolean;
    /** Where `item` first is; -1 when it is not. */
    indexOf(item: T): number;
    readonly [n: number]: T;
    [Symbol.iterator](): IterableIterator<T>;
}
interface Array<T> {
    length: number;
    /** The item at `index`; from the end when negative. */
    at(index: number): T | undefined;
    includes(item: T): boolean;
    /** Where `item` first is; -1 when it is not. */
    indexOf(item: T): number;
    [n: number]: T;
    [Symbol.iterator](): IterableIterator<T>;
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

declare const Infinity: number;

interface Math {
    /** The smallest of the numbers. */
    min(...values: number[]): number;
    /** The largest of the numbers. */
    max(...values: number[]): number;
    abs(x: number): number;
    /** Rounded down. */
    floor(x: number): number;
    /** Rounded up. */
    ceil(x: number): number;
    /** Rounded to the nearest whole number. */
    round(x: number): number;
    sqrt(x: number): number;
}
declare const Math: Math;
