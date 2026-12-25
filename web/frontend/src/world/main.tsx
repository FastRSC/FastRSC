import {installViewAs} from "../viewAs";
import {useState} from "react";
import {createRoot} from "react-dom/client";
import App from "./App";
import {fetchRealms, realmOf} from "./realms";
import {fetchStaffStatusRetrying, type StaffStatus} from "./worldApi";
import "@rsc-map-renderer/livemap/livemap-page.css";
import "./page.css";
import "leaflet/dist/leaflet.css";
import "@rsc-map-renderer/livemap/livemap.css";
import "../font.css";
import "./world.css";
import "../ui/ui.css";
import type {Realm} from "./realms";
import {MAP_LINK} from "../live/mapLink";
import {pageSession, setPageSession, usePageSession} from "../pageState";
import {ReloadNotice} from "../ReloadNotice";
import {ViewAsBanner} from "../ViewAsBanner";

installViewAs();

const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");
const root = createRoot(rootElement);

// The page opens on the realm of the world its URL names; a world of another realm switches the page's realm in place.
// Who is logged in is the boot block's; a page sent without one asks beside the realms, a few times while the service
// gives no answer, so its first frame lays out its controls for them, and without an answer opens logged out.
const known = pageSession();
const signedIn: Promise<StaffStatus> = known
    ? Promise.resolve(known)
    : fetchStaffStatusRetrying([500, 1000, 2000]).then(
          (s) => {
              setPageSession(s);
              return s;
          },
          (): StaffStatus => ({authed: false, username: null}),
      );
fetchRealms().then(
    async (realms) => {
        if (realms.length === 0) {
            root.render(<div className="boot">the map shows no realm</div>);
            return;
        }
        const world = Number(new URLSearchParams(location.search).get("world"));
        const staff = await signedIn;
        root.render(
            <>
                <MapPage
                    realms={realms}
                    initialRealm={realmOf(realms, Number.isInteger(world) && world > 0 ? world : null)}
                    initialStaff={staff}
                />
                <ReloadNotice />
                <ViewAsBanner />
            </>,
        );
    },
    (e: unknown) => root.render(<div className="boot">the map is unavailable: {String(e)}</div>),
);

/** The map, filling the page, its address the page's URL. */
function MapPage({
    realms,
    initialRealm,
    initialStaff,
}: {
    realms: readonly Realm[];
    initialRealm: Realm;
    initialStaff: StaffStatus;
}) {
    const [address] = useState(() => new URLSearchParams(location.search));
    return (
        <App
            realms={realms}
            initialRealm={initialRealm}
            initialStaff={initialStaff}
            transport={MAP_LINK}
            session={usePageSession()}
            address={address}
        />
    );
}
