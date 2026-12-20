import {useCallback, useEffect, useRef, useState} from "react";
import {Icon} from "@rsc-map-renderer/world3d";

/** A toast: `info` goes by itself, an `error` stays until closed or acted on. */
export interface Toast {
    key: string;
    text: string;
    kind: "info" | "error";
    action?: {label: string; run: () => void};
}

const INFO_MS = 4000;
const INFO_ACTION_MS = 8000;
const MAX_TOASTS = 3;

/** The page's toasts, at most three, the oldest going first; a toast of a key already up replaces it. */
export function useToasts(): {toasts: Toast[]; show: (t: Toast) => void; dismiss: (key: string) => void} {
    const [toasts, setToasts] = useState<Toast[]>([]);
    const timersRef = useRef(new Map<string, ReturnType<typeof setTimeout>>());
    const dismiss = useCallback((key: string) => {
        clearTimeout(timersRef.current.get(key));
        timersRef.current.delete(key);
        setToasts((ts) => ts.filter((t) => t.key !== key));
    }, []);
    const show = useCallback(
        (t: Toast) => {
            clearTimeout(timersRef.current.get(t.key));
            setToasts((ts) => [...ts.filter((o) => o.key !== t.key), t].slice(-MAX_TOASTS));
            if (t.kind === "info") {
                timersRef.current.set(
                    t.key,
                    setTimeout(() => dismiss(t.key), t.action ? INFO_ACTION_MS : INFO_MS),
                );
            }
        },
        [dismiss],
    );
    useEffect(() => {
        const all = timersRef.current;
        return () => {
            for (const t of all.values()) clearTimeout(t);
        };
    }, []);
    return {toasts, show, dismiss};
}

/** The toasts, stacked up from the bottom of the map's middle. */
export function Toasts({toasts, onDismiss}: {toasts: Toast[]; onDismiss: (key: string) => void}) {
    if (toasts.length === 0) return null;
    return (
        <div className="toasts">
            {toasts.map((t) => (
                <div
                    key={t.key}
                    className={"toast surface" + (t.kind === "error" ? " error" : "")}
                    role={t.kind === "error" ? "alert" : "status"}
                    data-control="toast"
                >
                    {t.kind === "error" && <Icon name="alert" />}
                    <span>{t.text}</span>
                    {t.action && (
                        <button
                            type="button"
                            className="btn ghost"
                            onClick={() => {
                                t.action?.run();
                                onDismiss(t.key);
                            }}
                        >
                            {t.action.label}
                        </button>
                    )}
                    {t.kind === "error" && (
                        <button
                            type="button"
                            className="btn ghost icon"
                            aria-label="close"
                            onClick={() => onDismiss(t.key)}
                        >
                            <Icon name="x" />
                        </button>
                    )}
                </div>
            ))}
        </div>
    );
}
