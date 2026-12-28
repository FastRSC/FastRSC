import {lazy, Suspense, useEffect} from "react";
import {createRoot} from "react-dom/client";
import "@rsc-map-renderer/world3d/ui/tokens.css";
import "@rsc-map-renderer/world3d/ui/overlay.css";
import "../ui/ui.css";
import "../font.css";
import "../home/home.css";
import "../staff/staff.css";
import {fetchMe, fetchRealms, type Me, type Realm} from "../home/api";
import {navigate, parse, useLocation} from "../home/router";
import {BotsSourceContext} from "../home/bots/source";
import {LocalBar} from "./LocalBar";
import {engineSource, sendingSecret, takeSecret} from "./engine";

// The page the engine on the user's own machine serves (docs/self-hosted-bots.md §5.1): the bots pages, `/bots/<realm>`
// and `/bots/<realm>/<name>`, on the engine's bots, and the lab, `/lab/bots`, on its scripts folder.

const Bots = lazy(() => import("../home/bots/pages").then((m) => ({default: m.Bots})));
const BotPage = lazy(() => import("../home/bots/pages").then((m) => ({default: m.BotPage})));
const Lab = lazy(() => import("./Lab"));

const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");
const root = createRoot(rootElement);
const none = (why: string) => root.render(<p className="bl-none">{why}</p>);

function Pages({me, realms}: {me: Me; realms: readonly Realm[]}) {
    const at = useLocation();
    const path = at.split("?")[0];
    const lab = path === "/lab/bots" || path.startsWith("/lab/bots/");
    const route = lab ? null : parse(at);
    const shown = route?.page === "bots" || route?.page === "bot";
    useEffect(() => {
        // The launcher's Edit scripts opens /lab.
        if (path === "/lab" || path.startsWith("/lab/")) {
            if (!lab) navigate(`/lab/bots${location.search}`, true);
        } else if (!shown) navigate("/bots", true);
    }, [path, lab, shown]);
    if (lab) {
        return (
            <Suspense fallback={null}>
                <Lab bar={<LocalBar on="lab" user={me.user.label} inApp={false} />} />
            </Suspense>
        );
    }
    return (
        <div className={`ov home ${route?.page ?? ""}`}>
            <LocalBar on="bots" user={me.user.label} inApp />
            <Suspense fallback={<main className="hm-wait" />}>
                {route?.page === "bots" && <Bots me={me} realms={realms} realm={route.realm} />}
                {route?.page === "bot" && (
                    <BotPage
                        key={`${route.realm}\n${route.name}`}
                        me={me}
                        realms={realms}
                        realm={route.realm}
                        name={route.name}
                    />
                )}
            </Suspense>
        </div>
    );
}

const secret = takeSecret();
if (secret === null) none("Open this page from the launcher's Bots panel.");
else {
    window.fetch = sendingSecret(window.fetch.bind(window), secret, location.origin);
    const source = engineSource(secret);
    Promise.all([fetchMe(), fetchRealms()]).then(
        ([me, realms]) =>
            root.render(
                <BotsSourceContext value={source}>
                    <Pages me={me} realms={realms} />
                </BotsSourceContext>,
            ),
        (e: unknown) => none(`The bot engine is unavailable: ${String(e)}`),
    );
}
