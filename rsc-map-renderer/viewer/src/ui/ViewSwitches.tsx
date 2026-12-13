import type {ViewKind} from "./CameraRail";
import {Switches, type SwitchRow} from "./Panel";

/** The 3D view's own toggles, as `World3DView` takes them. */
export interface World3DToggles {
    roofs: boolean;
    sight: boolean;
    tags: boolean;
    clusters: boolean;
    components: boolean;
    below: boolean;
}

/** The 3D view's toggles as the page's URL sets them (`roofs=1`, `sight=0`, …), else their defaults. */
export function world3dTogglesFromUrl(): World3DToggles {
    const q = new URLSearchParams(location.search);
    return {
        roofs: q.get("roofs") === "1",
        sight: q.get("sight") !== "0",
        tags: q.get("tags") !== "0",
        clusters: q.get("clusters") === "1",
        components: q.get("components") === "1",
        below: q.get("below") === "1",
    };
}

type ViewKey = keyof World3DToggles | "flyby";
const VIEW_ROWS: readonly SwitchRow<ViewKey>[] = [
    {key: "roofs", label: "Roofs"},
    {key: "sight", label: "Sight outline"},
    {key: "tags", label: "Name tags"},
    {key: "clusters", label: "Clusters"},
    {key: "components", label: "Components"},
    {key: "below", label: "Floors below"},
    {key: "flyby", label: "Flyby"},
];

/**
 * The 3D view's switches and its flyby, under "View"; nothing on the 2D map. `hideSight` leaves the sight's out, and no
 * `onFly` the flyby's.
 */
export function ViewSwitches({
    view,
    w3d,
    onW3d,
    flying,
    onFly,
    hideSight = false,
}: {
    view: ViewKind;
    w3d: World3DToggles;
    onW3d: (next: World3DToggles) => void;
    flying: boolean;
    onFly?: () => void;
    hideSight?: boolean;
}) {
    if (view !== "world") return null;
    return (
        <Switches
            label="View"
            rows={VIEW_ROWS.filter((r) => (r.key !== "sight" || !hideSight) && (r.key !== "flyby" || onFly != null))}
            on={(k) => (k === "flyby" ? flying : w3d[k])}
            onChange={(k, on) => (k === "flyby" ? onFly?.() : onW3d({...w3d, [k]: on}))}
        />
    );
}
