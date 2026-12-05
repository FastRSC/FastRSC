import type {World} from "../home/api";
import {WorldPanel} from "../home/WorldPanel";
import type {Realm} from "./realms";
import {listedWorlds} from "./worldRows";
import type {WorldInfo} from "./worldApi";

/** The world button's panel: the website's world panel over the map's worlds, each world this page watching it. */
export function MapWorlds({
    realms,
    worlds,
    site,
    watching,
    onPick,
    onClose,
}: {
    realms: readonly Realm[];
    worlds: readonly WorldInfo[];
    /** The website's worlds (`/api/worlds`); null until it answers. */
    site: readonly World[] | null;
    watching: number | null;
    onPick: (world: number) => void;
    onClose: () => void;
}) {
    return (
        <WorldPanel
            realms={realms}
            worlds={listedWorlds(realms, worlds, site)}
            watching={watching}
            href={(n) => `/map?world=${n}`}
            onPick={onPick}
            onClose={onClose}
        />
    );
}
