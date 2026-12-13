import {useLayoutEffect, useRef, useState} from "react";
import {type CardBox, placeCard} from "./cardPlace";
import {isLit, type OwnedRoute} from "./transportOwners";
import type {LitRoute} from "./transportPlaces";
import {routeLine} from "./transportText";
import {copyWithFlash} from "./ui/copyFlash";
import "./routeRows.css";

/**
 * A thing's ways on, one row each as the player would put it: what to do and where it lands, then beneath it, each
 * on its own line, its fare and what it needs. The whole row is the target: hovering it lights its route on the map,
 * a click picks it; with `copyable`, a click on the landing's coordinates copies them instead.
 */
export function RouteRows({
    routes,
    lit,
    copyable,
    onHoverRoute,
    onPickRoute,
}: {
    routes: readonly OwnedRoute[];
    lit: LitRoute | null;
    copyable: boolean;
    onHoverRoute: (route: LitRoute | null) => void;
    onPickRoute: (route: LitRoute) => void;
}) {
    return (
        <ul className="insp-routes">
            {routes.map((r) => {
                const line = routeLine(r.place.kind, r.route);
                const key = {place: r.place.key, route: r.index};
                return (
                    <li
                        key={`${r.place.key}#${r.index}`}
                        className={"route-row" + (isLit(lit, r) ? " on" : "")}
                        onMouseEnter={() => onHoverRoute(key)}
                        onMouseLeave={() => onHoverRoute(null)}
                        onClick={() => onPickRoute(key)}
                    >
                        <div className="route-line">
                            {line.action} →{" "}
                            {copyable ? (
                                <span
                                    className="copyable"
                                    onClick={(e) => {
                                        e.stopPropagation();
                                        copyWithFlash(`${r.route.x}, ${r.route.z}`, e.currentTarget);
                                    }}
                                >
                                    {line.to}
                                </span>
                            ) : (
                                line.to
                            )}
                        </div>
                        {line.fare && <div className="route-fare">{line.fare}</div>}
                        {r.route.needs && <div className="route-needs">Needs {r.route.needs}</div>}
                    </li>
                );
            })}
        </ul>
    );
}

// The page's controls in view: the boxes a card keeps clear of.
function chromeBoxes(): CardBox[] {
    // The controls, and the bars that hold them: a card under the top bar or the rail would be hidden or out of reach.
    const chrome = ".ov:not(.map-card-layer)";
    return [...document.querySelectorAll<HTMLElement>(`${chrome} [data-control], ${chrome} .r-top, ${chrome} .r-rail`)]
        .map((e) => e.getBoundingClientRect())
        .filter((r) => r.width > 0 && r.height > 0);
}

/**
 * A thing's ways on, beside `at` (the thing on the page, and where it was clicked) and clear of it and of the page's
 * controls, whose rows light and pick routes as the inspector's do. It stays where it was placed until it is taken
 * away.
 */
export function RouteCard({
    routes,
    at,
    lit,
    onHoverRoute,
    onPickRoute,
}: {
    routes: readonly OwnedRoute[];
    at: CardBox;
    lit: LitRoute | null;
    onHoverRoute: (route: LitRoute | null) => void;
    onPickRoute: (route: LitRoute) => void;
}) {
    const boxRef = useRef<HTMLDivElement>(null);
    const [placed, setPlaced] = useState<{key: string; left: number; top: number} | null>(null);
    // Laid out at the window's corner, hidden, at its own width whatever it shows, then measured and placed before it
    // is painted: again for every box and every change of its rows.
    const key = `${at.left},${at.top},${at.right},${at.bottom}|${routes.map((r) => `${r.place.key}#${r.index}`).join(";")}`;
    const spot = placed?.key === key ? placed : null;
    useLayoutEffect(() => {
        const el = boxRef.current;
        if (!el) return;
        const p = placeCard(at, el.offsetWidth, el.offsetHeight, chromeBoxes(), {
            width: window.innerWidth,
            height: window.innerHeight,
        });
        setPlaced({key, ...p});
        // eslint-disable-next-line react-hooks/exhaustive-deps -- the key names everything the placing reads
    }, [key]);
    if (routes.length === 0) return null;
    return (
        <div
            ref={boxRef}
            className="route-card surface"
            data-control="route-card"
            style={spot ? {left: spot.left, top: spot.top} : {left: 0, top: 0, visibility: "hidden"}}
            onMouseLeave={() => onHoverRoute(null)}
        >
            <RouteRows
                routes={routes}
                lit={lit}
                copyable={false}
                onHoverRoute={onHoverRoute}
                onPickRoute={onPickRoute}
            />
        </div>
    );
}
