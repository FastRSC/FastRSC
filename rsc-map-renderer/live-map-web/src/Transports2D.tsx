import {useEffect, useRef, useState} from "react";
import L from "leaflet";
import {useMap, useMapEvents} from "react-leaflet";
import {
    arcPoints,
    arrowHead,
    dotColour,
    dotLinks,
    drawnLink,
    type LitRoute,
    routeLink,
    type TransportDot,
    type TransportLink,
} from "@world3d";

const DOTS_PANE = "worldTransportsPane";
const LINES_PANE = "worldTransportLinesPane";

// A dot's radius in pixels by the map's zoom (2^zoom pixels to a tile): fine over the whole world, larger close in.
const radiusAt = (zoom: number) => (zoom < 1 ? 2.5 : zoom < 2 ? 3 : zoom < 3 ? 4 : 5);
/** The one highlight a dot takes, hovered or selected: a ring outside it, never over its colour. */
export const DOT_RING = "#ffd76a";

/** What {@link Transports2D} draws and whom it tells, apart from the map's floor and size. */
export interface TransportLayer2D {
    dots: readonly TransportDot[];
    /** The dots ringed, by owner key (all its dots) or a dot's id (that one): the hovered and the selected. */
    emphasised: readonly string[];
    lit: LitRoute | null;
    onPick: (dot: TransportDot) => void;
    onHover: (dot: TransportDot | null) => void;
    /** Told how to find where a point (tiles, z absolute) is on the map, in its container's pixels. */
    onProject?: (f: ((x: number, z: number) => {x: number; y: number} | null) | null) => void;
}

/**
 * The transport dots of the floor shown on the 2D map, one per owner, coloured by its kind, with a line to each landing
 * on the same floor drawn apart from it (an arc for one across the map). The hovered and the selected owner's dots
 * are ringed, their lines lit; a lit route is drawn bright and thick over the rest, dimmed, its landing ringed. A
 * click on a dot picks it, and goes no further; the pointer's coming to a dot and leaving it are told `onHover`.
 */
export function Transports2D({
    dots,
    floor,
    width,
    floorHeight,
    emphasised,
    lit,
    onPick,
    onHover,
    onProject,
}: TransportLayer2D & {floor: number; width: number; floorHeight: number}) {
    const map = useMap();
    // The dots are paths, which take the pointer only where they are painted: a canvas would take it everywhere, from
    // the NPCs and players under it. The lines take none, on a canvas under them.
    const [renderers] = useState(() => {
        if (!map.getPane(DOTS_PANE)) {
            // Over the players, NPCs and their spawns, so a ferryman's dot shows and takes the click on him.
            map.createPane(DOTS_PANE).style.zIndex = "495";
            const lines = map.createPane(LINES_PANE);
            lines.style.zIndex = "335";
            lines.style.pointerEvents = "none";
        }
        return {dots: L.svg({pane: DOTS_PANE, padding: 0.5}), lines: L.canvas({pane: LINES_PANE, padding: 0.5})};
    });
    const [zoom, setZoom] = useState(() => map.getZoom());
    useMapEvents({zoomend: () => setZoom(map.getZoom())});
    const pickRef = useRef(onPick);
    const hoverRef = useRef(onHover);
    useEffect(() => {
        pickRef.current = onPick;
        hoverRef.current = onHover;
    }, [onPick, onHover]);
    const dotsRef = useRef<L.CircleMarker[]>([]);
    const linesRef = useRef<L.Path[]>([]);

    const ll = (x: number, z: number) => L.latLng(z - floor * floorHeight + 0.5, width - x - 0.5);
    // A route's line from where it is taken and its arrowhead where it lands, about `px` pixels long at this zoom, as
    // its dots are drawn; none for one too short to show.
    const linkPaths = (link: TransportLink, px: number): [L.LatLng[], L.LatLng[]] | null => {
        const pxPerTile = 2 ** map.getZoom();
        const l = drawnLink(link, pxPerTile, radiusAt(map.getZoom()));
        if (!l) return null;
        const pts = l.arc ? arcPoints(l.from, l.to) : [l.from, l.to];
        const size = Math.min(0.45 * Math.hypot(l.to.x - l.from.x, l.to.z - l.from.z), px / pxPerTile);
        const head = arrowHead(pts[pts.length - 2], l.to, size);
        return [pts.map((q) => ll(q.x, q.z)), head.map((q) => ll(q.x, q.z))];
    };

    useEffect(() => {
        if (!onProject) return;
        onProject((x, z) => {
            const p = map.latLngToContainerPoint(ll(x, z));
            return {x: p.x, y: p.y};
        });
        return () => onProject(null);
        // eslint-disable-next-line react-hooks/exhaustive-deps -- `ll` is this floor's and width's
    }, [onProject, map, floor, floorHeight, width]);

    useEffect(() => {
        const group = L.layerGroup();
        const circles: L.CircleMarker[] = [];
        // A dot taken away under the pointer is never left by it: the hover it began ends with it.
        let hovered = false;
        const shown = dots.filter((d) => d.floor === floor);
        for (const d of shown) {
            const dot = L.circleMarker(ll(d.x, d.z), {
                renderer: renderers.dots,
                radius: radiusAt(map.getZoom()),
                // A light rim, where the NPCs' and players' dots have a dark one.
                color: "#f0f6fc",
                weight: 1,
                fillColor: dotColour(d.kind),
                fillOpacity: 0.95,
                bubblingMouseEvents: false,
            });
            dot.on("mouseover", () => {
                hovered = true;
                hoverRef.current(d);
            });
            dot.on("mouseout", () => {
                hovered = false;
                hoverRef.current(null);
            });
            dot.on("click", (e) => {
                L.DomEvent.stop(e);
                pickRef.current(d);
            });
            dot.addTo(group);
            circles.push(dot);
        }
        dotsRef.current = circles;
        group.addTo(map);
        return () => {
            group.remove();
            dotsRef.current = [];
            if (hovered) hoverRef.current(null);
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps -- the coordinates follow the floor and the map's size
    }, [map, renderers, dots, floor, width, floorHeight]);

    // The lines, drawn again at each zoom: they keep their sides and stop at their dots in pixels.
    useEffect(() => {
        const group = L.layerGroup();
        const lines: L.Path[] = [];
        const shown = dots.filter((d) => d.floor === floor);
        for (const l of dotLinks(shown, floor, shown)) {
            const paths = linkPaths(l, 7);
            if (!paths) continue;
            const [line, head] = paths;
            lines.push(
                L.polyline(line, {
                    renderer: renderers.lines,
                    color: dotColour(l.kind),
                    weight: 1,
                    opacity: 0.5,
                    interactive: false,
                }).addTo(group),
                L.polyline(head, {
                    renderer: renderers.lines,
                    color: dotColour(l.kind),
                    weight: 1,
                    opacity: 0.7,
                    interactive: false,
                }).addTo(group),
            );
        }
        linesRef.current = lines;
        group.addTo(map);
        return () => {
            group.remove();
            linesRef.current = [];
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps -- the coordinates follow the floor and the map's size
    }, [map, renderers, dots, floor, width, floorHeight, zoom]);

    useEffect(() => {
        const r = radiusAt(zoom);
        for (const d of dotsRef.current) d.setRadius(r);
    }, [zoom, dots, floor]);

    useEffect(() => {
        const group = L.layerGroup();
        const r = radiusAt(zoom);
        const ringed = dots.filter(
            (d) => d.floor === floor && (emphasised.includes(d.key) || emphasised.includes(d.id)),
        );
        window.__map2dTransports = {
            dots: dots.filter((d) => d.floor === floor).map((d) => d.id),
            ringed: ringed.map((d) => d.id),
        };
        const litDot = lit ? dots.find((d) => d.places.some((p) => p.key === lit.place)) : undefined;
        const litPlace = litDot?.places.find((p) => p.key === lit?.place);
        const route = litPlace?.routes.at(lit?.route ?? -1);
        // The ringed dots' lines at full strength, unless a route is lit over everything.
        if (!route) {
            for (const l of dotLinks(
                ringed,
                floor,
                dots.filter((d) => d.floor === floor),
            )) {
                for (const pts of linkPaths(l, 9) ?? []) {
                    L.polyline(pts, {
                        renderer: renderers.lines,
                        color: "#ffffff",
                        weight: 2.5,
                        opacity: 0.9,
                        interactive: false,
                    }).addTo(group);
                }
            }
        }
        // The ring sits outside the dot, its colour always showing.
        for (const d of ringed) {
            L.circleMarker(ll(d.x, d.z), {
                renderer: renderers.dots,
                radius: r + 4,
                color: DOT_RING,
                weight: 2.5,
                fill: false,
                interactive: false,
            }).addTo(group);
        }
        for (const line of linesRef.current) {
            line.setStyle({opacity: route ? 0.15 : 0.6});
        }
        if (litDot && litPlace && route) {
            const link = routeLink(litPlace.kind, route, floor);
            if (link) {
                // Its landing is ringed: the arrow stops at the ring, as at a dot.
                for (const pts of linkPaths({...link, toDot: true}, 12) ?? []) {
                    L.polyline(pts, {
                        renderer: renderers.lines,
                        color: "#ffffff",
                        weight: 4,
                        opacity: 1,
                        interactive: false,
                    }).addTo(group);
                }
            }
            if (Math.floor(route.z / floorHeight) === floor) {
                L.circleMarker(ll(route.x, route.z), {
                    renderer: renderers.dots,
                    radius: r + 4,
                    color: DOT_RING,
                    weight: 2.5,
                    fill: false,
                    interactive: false,
                }).addTo(group);
            }
        }
        group.addTo(map);
        return () => {
            group.remove();
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps -- the coordinates follow the floor and the map's size
    }, [map, renderers, dots, emphasised, lit, floor, width, floorHeight, zoom]);

    return null;
}
