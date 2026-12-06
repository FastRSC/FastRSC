import {useCallback, useEffect, useRef, useState} from "react";

/**
 * `load`'s answer, asked at once and again every `everyMs` while the page is shown (never while hidden), and at once when
 * it is shown again; `first` (what the page was sent with) until the first answer, else null. An error keeps the last
 * answer and shows none of its own; an answer to an older request never replaces a newer one's.
 */
export function usePoll<T>(load: () => Promise<T>, everyMs: number | null, key = "", first: T | null = null): T | null {
    const [data, setData] = useState<{key: string; value: T} | null>(() =>
        first != null ? {key, value: first} : null,
    );
    const loadRef = useRef(load);
    useEffect(() => {
        loadRef.current = load;
    });
    useEffect(() => {
        let alive = true;
        let timer: ReturnType<typeof setTimeout> | undefined;
        let sent = 0;
        let shown = 0;
        const tick = () => {
            clearTimeout(timer);
            if (document.visibilityState === "hidden") return;
            const n = ++sent;
            loadRef.current().then(
                (value) => {
                    if (!alive || n < shown) return;
                    shown = n;
                    setData({key, value});
                },
                () => undefined,
            );
            if (everyMs != null) timer = setTimeout(tick, everyMs);
        };
        tick();
        document.addEventListener("visibilitychange", tick);
        return () => {
            alive = false;
            clearTimeout(timer);
            document.removeEventListener("visibilitychange", tick);
        };
    }, [everyMs, key]);
    return data?.key === key ? data.value : null;
}

/** `load`'s answer once, with a way to ask again; `error` the last failure. A null `key` asks nothing yet. */
export function useOnce<T>(
    load: () => Promise<T>,
    key: string | null = "",
): {data: T | null; error: unknown; reload: () => void} {
    const [state, setState] = useState<{key: string | null; data: T | null; error: unknown}>({
        key,
        data: null,
        error: null,
    });
    const [n, setN] = useState(0);
    const loadRef = useRef(load);
    useEffect(() => {
        loadRef.current = load;
    });
    useEffect(() => {
        if (key === null) return;
        let alive = true;
        loadRef.current().then(
            (data) => alive && setState({key, data, error: null}),
            (error: unknown) => alive && setState((s) => ({key, data: s.key === key ? s.data : null, error})),
        );
        return () => {
            alive = false;
        };
    }, [key, n]);
    const reload = useCallback(() => setN((x) => x + 1), []);
    return state.key === key ? {data: state.data, error: state.error, reload} : {data: null, error: null, reload};
}

/** The wall clock, a new value every `everyMs`: for "3 m ago" to move on. */
export function useNow(everyMs: number): number {
    const [now, setNow] = useState(() => Date.now());
    useEffect(() => {
        const t = setInterval(() => setNow(Date.now()), everyMs);
        return () => clearInterval(t);
    }, [everyMs]);
    return now;
}
