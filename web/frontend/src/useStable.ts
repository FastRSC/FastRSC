import {useCallback, useLayoutEffect, useRef} from "react";

/**
 * `f` as one function for the component's whole life, each call the `f` of its latest render: a callback a memoized
 * child can be given without drawing it again each time the parent draws.
 */
export function useStable<A extends unknown[], R>(f: (...args: A) => R): (...args: A) => R {
    const ref = useRef(f);
    useLayoutEffect(() => {
        ref.current = f;
    });
    return useCallback((...args: A) => ref.current(...args), []);
}
