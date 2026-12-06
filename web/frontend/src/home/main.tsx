import {createRoot} from "react-dom/client";
import {setAssetRoot} from "@world3d/api";
import "@world3d/ui/tokens.css";
import "@world3d/ui/overlay.css";
import "../font.css";
import "./home.css";
import {noteOpenedRoots} from "@livemap/pageReload";
import {fetchRealms} from "./api";
import {App} from "./App";
import {LiveProvider} from "../live/LiveProvider";

const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");
const root = createRoot(rootElement);

// The skills' and items' sprites are a realm's: the first realm's until a character of another is shown.
fetchRealms().then(
    (realms) => {
        const first = realms.at(0);
        if (first) setAssetRoot(first.root, true);
        // The bakes the page opened with: a socket's build of other ones reloads it.
        noteOpenedRoots(realms.map((r) => r.root));
        root.render(
            <LiveProvider page="home">
                <App realms={realms} />
            </LiveProvider>,
        );
    },
    (e: unknown) => root.render(<div className="ov boot">the website is unavailable: {String(e)}</div>),
);
