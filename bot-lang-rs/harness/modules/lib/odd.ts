import {isEven, zero} from "./even";

export function isOdd(n: number): boolean {
    return n == zero ? false : isEven(n - 1);
}
