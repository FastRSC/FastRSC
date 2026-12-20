import {useCallback, useMemo, useSyncExternalStore} from "react";
import type L from "leaflet";
import {enginePlanPoints, type RoutePoint} from "@rsc-map-renderer/world3d";
import {RouteLine} from "@rsc-map-renderer/livemap";
import {gameTile, gameTileText} from "../gameTile.ts";
import type {WalkTo, WalkToStatus} from "./walkTo.ts";

/** A walk's status, kept up as it changes; null for none. */
export function useWalkTo(walk: WalkTo | null): WalkToStatus | null {
    const subscribe = useCallback((listener: () => void) => (walk ? walk.subscribe(listener) : noop), [walk]);
    return useSyncExternalStore(subscribe, () => walk?.status ?? null);
}

const noop = () => undefined;

/** The route still to walk and the planner's own, as both views draw routes (World3DView's `route` and `plan`). */
export interface WalkToRoutes {
    route: RoutePoint[] | null;
    plan: RoutePoint[] | null;
}

const NO_ROUTES: WalkToRoutes = {route: null, plan: null};

export function useWalkToRoutes(status: WalkToStatus | null): WalkToRoutes {
    return useMemo(
        () => (status?.route ? {route: status.route, plan: enginePlanPoints(status.planFrom, status.plan)} : NO_ROUTES),
        [status],
    );
}

// The runner's and the session proxy's colours for a walk and its plan (live-map-web app/App.tsx).
const PATH_STYLE: L.PolylineOptions = {color: "#4da3ff", weight: 3.5, opacity: 0.95};
const PLAN_STYLE: L.PolylineOptions = {color: "#ff6ad5", weight: 2.5, opacity: 0.85, dashArray: "2 6"};

/** The walk's routes on the 2D map, inside `WorldMap`'s overlays. */
export function WalkToRoute2D({
    routes,
    width,
    floorHeight,
    floor,
}: {
    routes: WalkToRoutes;
    width: number;
    floorHeight: number;
    floor: number;
}) {
    return (
        <>
            <RouteLine route={routes.plan} style={PLAN_STYLE} width={width} floorHeight={floorHeight} floor={floor} />
            <RouteLine route={routes.route} style={PATH_STYLE} width={width} floorHeight={floorHeight} floor={floor} />
        </>
    );
}

/**
 * The walk's control, in an `.ov` layer: where it goes and Cancel while it goes on; why it stopped and OK after. Nothing
 * once it arrived.
 */
export function WalkToBar({
    status,
    onCancel,
    onDismiss,
}: {
    status: WalkToStatus;
    onCancel: () => void;
    onDismiss: () => void;
}) {
    if (status.state === "arrived") return null;
    const stopped = status.state === "stopped";
    const where = gameTileText(gameTile(status.target));
    const text = stopped
        ? sentence(status.reason ?? "stopped")
        : status.state === "planning"
          ? `Planning to ${where}`
          : `Walking to ${where}`;
    return (
        <div className="chip surface walk-to" data-control="walk-to" data-state={status.state}>
            <span data-control="walk-to-status">{text}</span>
            {stopped ? (
                <button type="button" className="btn ghost" data-control="walk-to-dismiss" onClick={onDismiss}>
                    OK
                </button>
            ) : (
                <button type="button" className="btn ghost" data-control="walk-to-cancel" onClick={onCancel}>
                    Cancel
                </button>
            )}
        </div>
    );
}

const sentence = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
