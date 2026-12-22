import {createRoot} from "react-dom/client";
import {setAssetRoot} from "@rsc-map-renderer/world3d/api.ts";
import "@rsc-map-renderer/world3d/ui/tokens.css";
import "../font.css";
import {BotsLab} from "./bots/BotsLab";
import {browserFolder} from "./bots/folder.ts";
import {madeOverToExamples, withExamples} from "./bots/examples.ts";
import {SHIPPED} from "./bots/shippedSamples.ts";
import {API_VERSION, MIGRATIONS, migrate} from "./bots/lang/compiler.ts";
import {dismissUpgrade, undoUpgrade, upgradeStored} from "./bots/upgrade.ts";
import {STARTER} from "./bots/scriptSources.ts";
import {fetchRealms} from "../home/api";
import {REALMS, type Realm} from "./bots/lang/api.ts";

// The lab's pages: /lab/bots, the bot program builder's demo, in the realms' worlds, each from its bake, on the files
// this browser keeps.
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
            madeOverToExamples(localStorage, SHIPPED, STARTER);
            const folder = withExamples(browserFolder(localStorage, new Map(), {api: API_VERSION}), STARTER);
            const notes = MIGRATIONS.map((m) => m.note);
            const upgraded = upgradeStored(localStorage, {version: API_VERSION, notes, migrate});
            const upgrade = upgraded && {
                ...upgraded,
                undo: () => undoUpgrade(localStorage, API_VERSION),
                dismiss: () => dismissUpgrade(localStorage),
            };
            root.render(<BotsLab folder={folder} roots={roots} upgrade={upgrade} />);
        },
        () => none("No realm to run in"),
    );
