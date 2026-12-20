import {reloadPage} from "@rsc-map-renderer/livemap/pageReload.ts";
import {useOutdated} from "./pageState";
import "./reload.css";

/** Once an answer names a newer build than the page's: a notice that reloads the page when clicked, never by itself. */
export function ReloadNotice() {
    if (!useOutdated()) return null;
    return (
        <div className="ov reload-note" role="status">
            <button type="button" className="toast surface" data-control="reload" onClick={() => reloadPage()}>
                Reload to update
            </button>
        </div>
    );
}
