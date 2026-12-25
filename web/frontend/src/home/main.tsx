import {installViewAs} from "../viewAs";
import {createRoot} from "react-dom/client";
import {setAssetRoot} from "@rsc-map-renderer/world3d/api.ts";
import "@rsc-map-renderer/world3d/ui/tokens.css";
import "@rsc-map-renderer/world3d/ui/overlay.css";
import "../ui/ui.css";
import "../font.css";
import "./home.css";
import {fetchRealms} from "./api";
import {App} from "./App";
import {ReloadNotice} from "../ReloadNotice";
import {ViewAsBanner} from "../ViewAsBanner";

installViewAs();

const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");
const root = createRoot(rootElement);

// The skills' and items' sprites are a realm's: the first realm's until a character of another is shown.
fetchRealms().then(
    (realms) => {
        const first = realms.at(0);
        if (first) setAssetRoot(first.root, true);
        root.render(
            <>
                <App realms={realms} />
                <ReloadNotice />
                <ViewAsBanner />
            </>,
        );
    },
    (e: unknown) => root.render(<div className="ov boot">the website is unavailable: {String(e)}</div>),
);
