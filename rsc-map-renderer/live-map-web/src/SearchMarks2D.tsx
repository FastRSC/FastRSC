import {Fragment, useMemo} from "react";
import L from "leaflet";
import {Pane, Rectangle, Tooltip} from "react-leaflet";
import {markLabel, type SearchEntry, type SearchMarks} from "@rsc-map-renderer/world3d";

// Every match is a canvas outline: one letter can match thousands of tiles.
const MATCH_RENDERER = L.canvas({pane: "searchMarksPane", padding: 0.5});
const LIT_RENDERER = L.svg({pane: "searchMarksPane", padding: 0.5});

const MATCH: L.PathOptions = {color: "#ffc857", weight: 1, opacity: 0.8, fill: false, interactive: false};
const LIT: L.PathOptions = {color: "#fff1a8", weight: 2, opacity: 1, fill: false, interactive: false};
const WANDER: L.PathOptions = {
    color: "#fff1a8",
    weight: 1,
    opacity: 0.9,
    dashArray: "4 3",
    fill: false,
    interactive: false,
};
// The lit entries named on the map at most.
const MAX_LABELS = 40;

function tileBounds(x0: number, z0: number, x1: number, z1: number, width: number): L.LatLngBounds {
    return L.latLngBounds([z0, width - x1 - 1], [z1 + 1, width - x0]);
}

// An entry's tiles, a scenery object's whole footprint, on the floor `base` starts.
function entryBounds(e: SearchEntry, base: number, width: number): L.LatLngBounds {
    const f = e.foot ?? {x0: e.x, z0: e.z, x1: e.x, z1: e.z};
    return tileBounds(f.x0, f.z0 - base, f.x1, f.z1 - base, width);
}

/**
 * What the search shows on the 2D map, as its 3D overlay shows it: every match's tile on the floor shown, each lit
 * entry's tile, an NPC spawn's wander box and its name, and the selected NPC's spawn tile and wander box, unnamed.
 */
export function SearchMarks2D({
    marks,
    width,
    floorHeight,
    floor,
}: {
    marks: SearchMarks;
    width: number;
    floorHeight: number;
    floor: number;
}) {
    const onFloor = (e: SearchEntry) => e.floor === floor;
    const matches = useMemo(
        () =>
            marks.matches
                .filter((e) => e.floor === floor)
                .map((e) => {
                    return {key: e.key, bounds: entryBounds(e, floor * floorHeight, width)};
                }),
        [marks.matches, floor, floorHeight, width],
    );
    const lit = marks.lit.filter(onFloor);
    const focus = marks.focus && onFloor(marks.focus) ? marks.focus : null;
    return (
        <Pane name="searchMarksPane" style={{zIndex: 655}}>
            {focus?.npc && (
                <>
                    <Rectangle
                        bounds={tileBounds(
                            focus.npc.box.x0,
                            focus.npc.box.z0 - floor * floorHeight,
                            focus.npc.box.x1,
                            focus.npc.box.z1 - floor * floorHeight,
                            width,
                        )}
                        pathOptions={WANDER}
                        renderer={LIT_RENDERER}
                    />
                    <Rectangle
                        bounds={entryBounds(focus, floor * floorHeight, width)}
                        pathOptions={LIT}
                        renderer={LIT_RENDERER}
                    />
                </>
            )}
            {matches.map((m) => (
                <Rectangle key={m.key} bounds={m.bounds} pathOptions={MATCH} renderer={MATCH_RENDERER} />
            ))}
            {lit.map((e, i) => {
                const box = e.npc?.box;
                const name = markLabel(e, marks.plain === true);
                return (
                    <Fragment key={e.key}>
                        {box && (
                            <Rectangle
                                bounds={tileBounds(
                                    box.x0,
                                    box.z0 - floor * floorHeight,
                                    box.x1,
                                    box.z1 - floor * floorHeight,
                                    width,
                                )}
                                pathOptions={WANDER}
                                renderer={LIT_RENDERER}
                            />
                        )}
                        <Rectangle
                            bounds={entryBounds(e, floor * floorHeight, width)}
                            pathOptions={LIT}
                            renderer={LIT_RENDERER}
                        >
                            {i < MAX_LABELS && (
                                <Tooltip permanent direction="top" offset={[0, -6]} className="search-mark-label">
                                    {name}
                                </Tooltip>
                            )}
                        </Rectangle>
                    </Fragment>
                );
            })}
        </Pane>
    );
}
