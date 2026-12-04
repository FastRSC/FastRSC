import {useAssetStatus} from "./assetStatus";
import {reloadPage} from "./pageReload";
import type {BotLive} from "./api";
import type {Connection} from "./useLiveStream";

const CONNECTION_LABEL: Record<Connection, string> = {
    idle: "idle",
    connecting: "connecting…",
    live: "live",
    error: "disconnected (retrying)",
    outdated: "out of date",
};

const CONNECTION_CLASS: Record<Connection, string> = {
    idle: "idle",
    connecting: "idle",
    live: "live",
    error: "err",
    outdated: "err",
};

/** The socket's state, as the sidebar shows it. */
export function ConnectionStatus({connection}: {connection: Connection}) {
    return (
        <span id="status" className={CONNECTION_CLASS[connection]}>
            {CONNECTION_LABEL[connection]}
        </span>
    );
}

/** Shown once the service sends frames of a format this page does not read: a reload fetches the page the service serves now. */
export function OutdatedWarning({connection}: {connection: Connection}) {
    if (connection !== "outdated") return null;
    return (
        <div className="bake-warn" id="outdated">
            the map service runs another version —{" "}
            <button type="button" className="link-button" onClick={() => reloadPage()}>
                reload
            </button>
        </div>
    );
}

/** Shown while the server's 3D assets are older than this page needs; the page reloads once they are not. */
export function BakeWarning() {
    const {waiting} = useAssetStatus();
    if (!waiting) return null;
    return <div className="bake-warn">old bake — please wait</div>;
}

const FLOOR_LABEL: Record<number, string> = {
    3: "basement",
    0: "ground",
    1: "floor 1",
    2: "floor 2",
};

/** One line on where a bot is: its tile, floor and server tick. */
export function describeBot(s: BotLive | null): string {
    if (!s) return "no data";
    if (!s.position) return "position unknown";
    const {x, z, floor} = s.position;
    return `${x}, ${z} · ${FLOOR_LABEL[floor] ?? `floor ${floor}`} · tick ${s.serverTick ?? "?"}`;
}
