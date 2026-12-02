import {type ReactNode, useEffect, useState} from "react";
import {
    CameraRail,
    Icon,
    type LayoutClass,
    type NpcSpawnInfo,
    type PickedEntity,
    SearchBox,
    type SearchEntry,
    type SearchMarks,
    type ViewKind,
} from "@world3d";
import {BottomSheet} from "./BottomSheet";
import {Panel, Switches, type SwitchRow} from "./Panel";
import type {MapLayers} from "./WorldMap";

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

/** The 3D view's switches and its flyby, under "View"; nothing on the 2D map. */
export function ViewSwitches({
    view,
    w3d,
    onW3d,
    flying,
    onFly,
}: {
    view: ViewKind;
    w3d: World3DToggles;
    onW3d: (next: World3DToggles) => void;
    flying: boolean;
    onFly: () => void;
}) {
    if (view !== "world") return null;
    return (
        <Switches
            label="View"
            rows={VIEW_ROWS}
            on={(k) => (k === "flyby" ? flying : w3d[k])}
            onChange={(k, on) => (k === "flyby" ? onFly() : onW3d({...w3d, [k]: on}))}
        />
    );
}

/** A layer's switch: `on3d` when the 3D view draws the layer too. */
export type LayerSwitchRow<K extends string> = SwitchRow<K> & {on3d: boolean};

/** The map's layers of things, in the order the Layers panel lists them. */
export const MAP_LAYER_SWITCHES: readonly LayerSwitchRow<keyof MapLayers>[] = [
    {key: "bots", label: "Bots", on3d: true},
    {key: "players", label: "Players", on3d: true},
    {key: "npcs", label: "NPCs", on3d: true},
    {key: "npcSpawns", label: "NPC spawns", on3d: true},
    {key: "npcWanderZones", label: "NPC wander zones", on3d: false},
    {key: "dangerZones", label: "Danger zones", on3d: true},
    {key: "transports", label: "Transports", on3d: true},
    {key: "shops", label: "Shops", on3d: true},
];

/** The 2D map's terrain layers, which the 3D view has none of. */
export const TERRAIN_SWITCHES: readonly LayerSwitchRow<keyof MapLayers>[] = [
    {key: "terrain", label: "Terrain", on3d: false},
    {key: "walls", label: "Walls", on3d: false},
    {key: "blocked", label: "Blocked tiles", on3d: false},
    {key: "doors", label: "Doors", on3d: false},
    {key: "scenerySprites", label: "Scenery sprites", on3d: false},
    {key: "objects", label: "Game objects", on3d: false},
    {key: "wallObjects", label: "Wall objects", on3d: false},
];

/** Layer switches under `label`: on the 3D view only those it draws, and nothing when none are left. */
export function LayerSwitches<K extends string>({
    label,
    view,
    rows,
    on,
    onChange,
}: {
    label: string;
    view: ViewKind;
    rows: readonly LayerSwitchRow<K>[];
    on: (key: K) => boolean;
    onChange: (key: K, on: boolean) => void;
}) {
    const shown = view === "world" ? rows.filter((r) => r.on3d) : rows;
    return shown.length > 0 ? <Switches label={label} rows={shown} on={on} onChange={onChange} /> : null;
}

/**
 * The controls over a map's two views, laid out on the overlay's region grid, with `card` in a layer of its own under
 * them: the search field at the top, its results and the pick's `inspector` in the start column, the Layers panel
 * (`layers`, its body) in the end column, the camera rail at the right and `foot` along the bottom. On a narrow screen
 * the Layers while open, else the start column's panels, take the sheet. The results fold to their summary under each
 * new pick where they stack over the inspector. The start column and the rail stop above the chat box (`#chatlog`).
 */
export function MapOverlay({
    view,
    layout,
    hover,
    spawns,
    searchExtra,
    onSearchGo,
    onSearchMarks,
    searchSelectedKey,
    picked,
    inspector,
    onCloseInspector,
    layers,
    railButtons,
    card,
    foot,
    floor,
    onFloor,
    onZoom,
    compassHost,
}: {
    view: ViewKind;
    layout: LayoutClass;
    /** Whether the pointer can hover: the rail's zoom buttons are for a mouse. */
    hover: boolean;
    spawns: readonly NpcSpawnInfo[];
    /** Searched with the spawns; keep its identity while unchanged. */
    searchExtra: readonly SearchEntry[];
    onSearchGo: (entry: SearchEntry) => void;
    onSearchMarks: (marks: SearchMarks) => void;
    /** The search's key of what is selected (`npc:<index>`, `player:<name>`): its row is marked. */
    searchSelectedKey: string | null;
    picked: PickedEntity | null;
    /** The pick's inspector; null while nothing is picked. */
    inspector: ReactNode;
    onCloseInspector: () => void;
    layers: ReactNode;
    /** The host's buttons in the rail, after Layers. */
    railButtons?: ReactNode;
    /** What a click on the map opens beside the thing clicked, such as `useTransports`' card. */
    card?: ReactNode;
    foot?: ReactNode;
    floor: number;
    onFloor: (floor: number) => void;
    onZoom: (factor: number) => void;
    compassHost: (el: HTMLDivElement | null) => void;
}) {
    const [layersOpen, setLayersOpen] = useState(false);
    const narrow = layout === "narrow";
    const [hasQuery, setHasQuery] = useState(false);
    // A new one clears the search's text.
    const [searchEpoch, setSearchEpoch] = useState(0);
    const onCloseResults = () => {
        setSearchEpoch((n) => n + 1);
        setHasQuery(false);
    };
    const [resultsHost, setResultsHost] = useState<HTMLDivElement | null>(null);
    const [unfolded, setUnfolded] = useState(false);
    const [pickedWas, setPickedWas] = useState(picked);
    if (pickedWas !== picked) {
        setPickedWas(picked);
        setUnfolded(false);
    }
    // The results are portalled into their host, so a click on them reaches it only as the DOM's.
    useEffect(() => {
        if (!resultsHost) return;
        const unfold = () => {
            if (resultsHost.classList.contains("folded")) setUnfolded(true);
        };
        resultsHost.addEventListener("click", unfold);
        return () => resultsHost.removeEventListener("click", unfold);
    }, [resultsHost]);
    const results = hasQuery ? (
        <div
            className={"panel surface search-panel" + (picked && !unfolded ? " folded" : "")}
            data-control="search-results"
            ref={setResultsHost}
        />
    ) : null;
    const startPanel: ReactNode =
        results != null ? (
            <>
                {results}
                {inspector}
            </>
        ) : (
            inspector
        );
    const endPanel: ReactNode = layersOpen ? (
        <Panel title="Layers" onClose={() => setLayersOpen(false)} control="layers-panel">
            {layers}
        </Panel>
    ) : null;
    // The sheet shows one panel: the Layers while asked for, else the start column's.
    const sheetShows = layersOpen ? "layers" : inspector != null ? "inspector" : results != null ? "results" : null;
    const sheetPanel = narrow ? (layersOpen ? endPanel : startPanel) : null;
    const closeSheet = () => {
        if (layersOpen) setLayersOpen(false);
        else if (inspector != null) onCloseInspector();
        else onCloseResults();
    };
    const [ov, setOv] = useState<HTMLDivElement | null>(null);
    useChatReserve(ov);
    return (
        <>
            <div className="ov ov-grid map-card-layer map-overlay-cards" data-layout={layout}>
                {card}
            </div>
            <div ref={setOv} className="ov ov-grid map-overlay" data-layout={layout}>
                <div className="r-top" data-region="top">
                    <div className="field search surface" data-control="search-field">
                        <Icon name="search" />
                        <SearchBox
                            key={searchEpoch}
                            spawns={spawns}
                            extra={searchExtra}
                            onGo={onSearchGo}
                            onMarks={onSearchMarks}
                            resultsHost={hasQuery ? resultsHost : null}
                            onQueryChange={setHasQuery}
                            onTextSettled={() => setUnfolded(true)}
                            placeholder="Search"
                            selectedKey={searchSelectedKey}
                            onEscape={() => {
                                if (!picked) return false;
                                onCloseInspector();
                                return true;
                            }}
                        />
                    </div>
                </div>
                {!narrow && startPanel != null && (
                    <div className="r-start" data-region="start">
                        {startPanel}
                    </div>
                )}
                {!narrow && endPanel != null && (
                    <div className="r-end" data-region="end">
                        {endPanel}
                    </div>
                )}
                <CameraRail
                    view={view}
                    compassHost={compassHost}
                    buttons={
                        <>
                            <button
                                type="button"
                                className={"btn" + (layersOpen ? " on" : "")}
                                aria-pressed={layersOpen}
                                aria-label="Layers"
                                data-control="layers"
                                onClick={() => setLayersOpen((o) => !o)}
                            >
                                <Icon name="layers" />
                            </button>
                            {railButtons}
                        </>
                    }
                    floor={floor}
                    onFloor={onFloor}
                    onZoom={hover ? onZoom : undefined}
                />
                <footer className="r-foot foot" data-region="foot">
                    <span className="spacer" />
                    {foot}
                </footer>
                {sheetPanel != null && (
                    <BottomSheet key={sheetShows} onClose={closeSheet}>
                        {sheetPanel}
                    </BottomSheet>
                )}
            </div>
        </>
    );
}

/**
 * Keeps the start column's panels, and the rail where the chat box reaches under it, above the chat box, through
 * `--ov-start-reserve` and `--ov-rail-reserve`.
 */
function useChatReserve(ov: HTMLDivElement | null) {
    useEffect(() => {
        const chat = document.getElementById("chatlog");
        const rail = ov?.querySelector<HTMLElement>(":scope > [data-region=rail]");
        if (!ov || !chat || !rail) return;
        const set = (name: string, px: number) => {
            const value = `${px}px`;
            if (ov.style.getPropertyValue(name) !== value) ov.style.setProperty(name, value);
        };
        // Every box is read before either value is written: a write restyles the overlay.
        const update = () => {
            const box = chat.getBoundingClientRect();
            // The rail spans the start column's row: its bottom is the column's.
            const railBox = rail.getBoundingClientRect();
            const gap = parseFloat(getComputedStyle(ov).getPropertyValue("--ov-gap")) || 0;
            const reserve = box.height > 0 ? Math.max(0, Math.ceil(railBox.bottom - box.top + gap)) : 0;
            const underRail = box.right > railBox.left && box.left < railBox.right;
            set("--ov-start-reserve", reserve);
            set("--ov-rail-reserve", underRail ? reserve : 0);
        };
        update();
        const seen = new ResizeObserver(update);
        seen.observe(chat);
        seen.observe(ov);
        return () => seen.disconnect();
    }, [ov]);
}
