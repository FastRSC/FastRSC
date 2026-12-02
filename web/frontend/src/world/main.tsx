import {createRoot} from "react-dom/client";
import App from "./App";
import {fetchRealms, realmOf} from "./realms";
import {fetchStaffStatusRetrying, type StaffStatus} from "./worldApi";
import "leaflet/dist/leaflet.css";
import "@livemap/livemap.css";
import "../font.css";
import "./world.css";
import {noteOpenedRoots} from "@livemap";

const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");
const root = createRoot(rootElement);

// The page opens on the realm of the world its URL names; a world of another realm switches the page's realm in place.
// Who is logged in is asked beside the realms, so the page's first frame lays out its controls for them, and asked
// again a few times while the service gives no answer. Without one the page opens logged out, until its socket's first
// event names the login it is served as.
const signedIn = fetchStaffStatusRetrying([500, 1000, 2000]).catch((): StaffStatus => ({
    authed: false,
    username: null,
}));
fetchRealms().then(
    async (realms) => {
        noteOpenedRoots(realms.map((r) => r.root));
        if (realms.length === 0) {
            root.render(<div className="boot">the map shows no realm</div>);
            return;
        }
        const world = Number(new URLSearchParams(location.search).get("world"));
        const staff = await signedIn;
        root.render(
            <App
                realms={realms}
                initialRealm={realmOf(realms, Number.isInteger(world) && world > 0 ? world : null)}
                initialStaff={staff}
            />,
        );
    },
    (e: unknown) => root.render(<div className="boot">the map is unavailable: {String(e)}</div>),
);
