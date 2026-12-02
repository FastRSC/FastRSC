import {useEffect, useState} from "react";
import {onAssetsChange} from "@world3d";

/** A load whose value, once it has come, is read at once: a view drawn after it shows it in its first frame. */
export interface Settled<T> {
    get: () => Promise<T>;
    /** The value, or undefined until it has come; forgotten when the assets change. */
    now: () => T | undefined;
}

/** `load` (shared and cached by its own means) with its value kept for {@link Settled.now}. */
export function settled<T>(load: () => Promise<T>): Settled<T> {
    let value: {v: T} | null = null;
    let generation = 0;
    onAssetsChange(() => {
        value = null;
        generation++;
    });
    return {
        get: () => {
            const asked = generation;
            const p = load();
            p.then(
                (v) => {
                    if (asked === generation) value = {v};
                },
                () => undefined,
            );
            return p;
        },
        now: () => value?.v,
    };
}

/** `s`'s value: at once when it has come before, else undefined until it comes; nothing is asked for a null `s`. */
export function useSettled<T>(s: Settled<T> | null): T | undefined {
    const now = s?.now();
    const [came, setCame] = useState<{of: Settled<T>; v: T} | null>(null);
    useEffect(() => {
        if (!s || now !== undefined) return;
        let alive = true;
        s.get().then(
            (v) => {
                if (alive) setCame({of: s, v});
            },
            () => undefined,
        );
        return () => {
            alive = false;
        };
    }, [s, now]);
    if (now !== undefined) return now;
    return came?.of === s ? came.v : undefined;
}
