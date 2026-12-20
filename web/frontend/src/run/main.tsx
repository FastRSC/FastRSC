import {createRoot} from "react-dom/client";
import {setAssetRoot} from "@rsc-map-renderer/world3d/api.ts";
import "@rsc-map-renderer/world3d/ui/tokens.css";
import "../font.css";
import {BotsLab} from "../lab/bots/BotsLab";
import {diskFolder} from "../lab/bots/folder";
import {REALMS, type Realm} from "../lab/bots/lang/api.ts";

// The page `fastrsc run` serves: the lab on the files of the folder it was started in, in the realms whose bakes it serves, each
// under its root as realms.json lists them.
const folder = diskFolder();
const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");
const root = createRoot(rootElement);
const none = (why: string) => root.render(<p className="bl-none">{why}</p>);
fetch("/realms.json")
    .then((r) =>
        r.ok ? (r.json() as Promise<Partial<Record<Realm, string>>>) : Promise.reject(new Error(r.statusText)),
    )
    .then(
        (roots) => {
            const first = REALMS.find((r) => roots[r] !== undefined);
            if (first === undefined) {
                none("No realm to run in");
                return;
            }
            setAssetRoot(roots[first] ?? "", true);
            root.render(<BotsLab folder={folder} roots={roots} />);
        },
        () => none("No realm to run in"),
    );
