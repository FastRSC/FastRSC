// Even and odd call each other across their files.

import {isOdd} from "./odd";

export const zero = 0;

export function isEven(n: number): boolean {
    return n == zero ? true : isOdd(n - 1);
}
