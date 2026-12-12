import {createRoot} from "react-dom/client";
import {setAssetRoot} from "@world3d/api";
import "@world3d/ui/tokens.css";
import "../font.css";
import {BotsLab} from "./bots/BotsLab";
import {fetchRealms} from "../home/api";

// The lab's pages: /lab/bots, the bot program builder's demo, in the first realm's world, from its bake.
const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");
const root = createRoot(rootElement);
const none = (why: string) => root.render(<p className="bl-none">{why}</p>);
if (location.pathname.replace(/\/$/, "") !== "/lab/bots") none("Not found");
else
    fetchRealms().then(
        (realms) => {
            const first = realms.at(0);
            if (!first) {
                none("No realm to run in");
                return;
            }
            setAssetRoot(first.root, true);
            root.render(<BotsLab root={first.root} />);
        },
        () => none("No realm to run in"),
    );
