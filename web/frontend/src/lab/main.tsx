import {createRoot} from "react-dom/client";
import {setAssetRoot} from "@world3d/api";
import "@world3d/ui/tokens.css";
import "../font.css";
import {BotsLab} from "./bots/BotsLab";
import {fetchRealms} from "../home/api";
import {REALMS, type Realm} from "./bots/lang/api.ts";

// The lab's pages: /lab/bots, the bot program builder's demo, in the realms' worlds, each from its bake.
const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");
const root = createRoot(rootElement);
const none = (why: string) => root.render(<p className="bl-none">{why}</p>);
if (location.pathname.replace(/\/$/, "") !== "/lab/bots") none("Not found");
else
    fetchRealms().then(
        (realms) => {
            const roots: Partial<Record<Realm, string>> = {};
            for (const r of REALMS) {
                const found = realms.find((x) => x.key === r);
                if (found) roots[r] = found.root;
            }
            const first = REALMS.find((r) => roots[r] !== undefined);
            if (first === undefined) {
                none("No realm to run in");
                return;
            }
            setAssetRoot(roots[first] ?? "", true);
            root.render(<BotsLab roots={roots} />);
        },
        () => none("No realm to run in"),
    );
