import {createRoot} from "react-dom/client";
import {setAssetRoot} from "@world3d/api";
import "@world3d/ui/tokens.css";
import "../font.css";
import {BotsLab} from "./bots/BotsLab";
import {fetchRealms} from "../home/api";

// The lab's pages: /lab/bots, the bot program builder's demo. Its sprites are the first realm's bake's lab sheet, the
// root set before anything is fetched; with no realms to be had, the page's own api/world3d.
const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");
const root = createRoot(rootElement);
const render = () =>
    root.render(
        location.pathname.replace(/\/$/, "") === "/lab/bots" ? <BotsLab /> : <p className="bl-none">Not found</p>,
    );
fetchRealms().then((realms) => {
    const first = realms.at(0);
    if (first) setAssetRoot(`${first.root}/lab`, true);
    render();
}, render);
