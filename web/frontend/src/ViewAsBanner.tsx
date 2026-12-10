import {useEffect, useState} from "react";
import {refreshSession, usePageSession} from "./pageState";
import {endViewAs, isViewAsTab, viewAsToken} from "./viewAs";
import "./viewAs.css";

/** The tab's own session ended: it reloads as the public's. */
function dropToPublic(): void {
    endViewAs();
    location.reload();
}

/**
 * A View as tab's banner (docs/staff-pages.md, View as): "Viewing as ‹name› · End". End ends the session; at its end, by
 * End or by its hour, the tab reloads as the public's. Nothing in any other tab.
 */
export function ViewAsBanner() {
    const session = usePageSession();
    const [busy, setBusy] = useState(false);
    const viewAs = isViewAsTab();
    const until = session?.authed ? (session.viewAsUntil ?? null) : null;
    useEffect(() => {
        if (viewAs && session == null) void refreshSession(false);
        // Ended elsewhere (its admin's rights, the login's logout everywhere): the tab keeps no token of it.
        if (viewAs && session?.authed === false && session.unchecked !== true && viewAsToken()) endViewAs();
    }, [viewAs, session]);
    useEffect(() => {
        if (until == null) return;
        const timer = setTimeout(dropToPublic, Math.max(0, until - Date.now()));
        return () => clearTimeout(timer);
    }, [until]);
    if (!viewAs || until == null) return null;
    return (
        <div className="view-as" role="status">
            Viewing as <b>{session?.username}</b> ·{" "}
            <button
                type="button"
                disabled={busy}
                onClick={() => {
                    setBusy(true);
                    fetch("/api/auth/logout", {
                        method: "POST",
                        headers: {"Content-Type": "application/json"},
                        body: "{}",
                    }).then(dropToPublic, () => setBusy(false));
                }}
            >
                End
            </button>
        </div>
    );
}
