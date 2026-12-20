import {useState} from "react";
import type {UpgradeNotice as Notice} from "./upgrade.ts";

/**
 * The files the page rewrote for the current bot API as it loaded, with what changed in them, and those it could not.
 * Undo puts them back as they were, after `before` (the edits in hand saved); `after` then reads the folder again.
 */
export function UpgradeNotice({
    notice,
    before,
    after,
}: {
    notice: Notice;
    before: () => Promise<void>;
    after: () => Promise<void>;
}) {
    const [state, setState] = useState<"open" | "closed" | {left: string[]}>("open");
    if (state === "closed") return null;
    if (state !== "open")
        return state.left.length === 0 ? null : (
            <div className="bl-conflict bl-upgrade" role="status">
                <span>Edited since, not undone: {state.left.join(", ")}</span>
                <button type="button" onClick={() => setState("closed")}>
                    Dismiss
                </button>
            </div>
        );
    return (
        <div className="bl-conflict bl-upgrade" role="status">
            {notice.files.length > 0 && (
                <>
                    <span>
                        Upgraded {notice.files.join(", ")}: {notice.notes.join("; ")}
                    </span>
                    <button
                        type="button"
                        onClick={() =>
                            void before().then(async () => {
                                const left = notice.undo();
                                await after();
                                setState({left});
                            })
                        }
                    >
                        Undo
                    </button>
                </>
            )}
            <button
                type="button"
                onClick={() => {
                    notice.dismiss();
                    setState("closed");
                }}
            >
                Dismiss
            </button>
            {notice.stuck.map((s) => (
                <span key={s.path} className="bl-upgrade-stuck">
                    Not upgraded: {s.path}: {s.message}
                </span>
            ))}
        </div>
    );
}
