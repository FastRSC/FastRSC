import type {ReactNode} from "react";
import {FLOOR_NAME} from "../search/worldSearch";
import {Icon} from "./icons";
import {Tooltip} from "./Tooltip";

/** A map's two views: the 2D map and the 3D world. */
export type ViewKind = "map" | "world";

/** Floors from the top down, as the rail steps them and draws them. */
export const FLOOR_ORDER: readonly number[] = [2, 1, 0, 3];

/** The floor a step up or down from `floor` in {@link FLOOR_ORDER}; null past either end. */
export function floorStep(floor: number, up: boolean): number | null {
    const i = FLOOR_ORDER.indexOf(floor) + (up ? -1 : 1);
    return i >= 0 && i < FLOOR_ORDER.length ? FLOOR_ORDER[i] : null;
}

/**
 * The 2D/3D switch: a segmented control in a bar, or stacked as a rail group (under the compass in 3D). The 3D choice
 * is disabled without a 3D view.
 */
export function ViewToggle({
    view,
    has3d,
    stacked,
    onPick,
}: {
    view: ViewKind;
    has3d: boolean;
    stacked: boolean;
    onPick: (view: ViewKind) => void;
}) {
    return (
        <div
            className={stacked ? "rail-group surface" + (view === "world" ? " under-compass" : "") : "seg"}
            role="radiogroup"
            aria-label="map view"
            data-control="view-toggle"
        >
            {(["map", "world"] as const).map((v) => (
                <button
                    type="button"
                    key={v}
                    role="radio"
                    className={stacked ? "btn" + (view === v ? " on" : "") : undefined}
                    aria-checked={view === v}
                    aria-disabled={v === "world" && !has3d}
                    onClick={() => onPick(v)}
                >
                    {v === "map" ? "2D" : "3D"}
                </button>
            ))}
        </div>
    );
}

/** The 3D view's free camera switch, for a rail group's `buttons`: pressed while the camera flies free. */
export function FreeCameraButton({on, onToggle}: {on: boolean; onToggle: () => void}) {
    return (
        <Tooltip content="Free camera" placement="left">
            <button
                type="button"
                className={"btn" + (on ? " on" : "")}
                aria-pressed={on}
                aria-label="Free camera"
                data-control="free-camera"
                onClick={onToggle}
            >
                <Icon name="eye" />
            </button>
        </Tooltip>
    );
}

/**
 * The camera's controls, for a grid's rail region (overlay.css `.r-rail`): the compass's host at the top in 3D, then
 * `top` (a view toggle, say) and one group under the compass of the Layers button, when `onLayers` is given, and the
 * host's own buttons (`buttons`); at the foot the floor stepper and, when `onZoom` is given, zoom in and out. `onZoom`
 * takes the factor the view's height in tiles is multiplied by.
 */
export function CameraRail({
    view,
    compassHost,
    top,
    layersOpen = false,
    onLayers,
    buttons,
    floor,
    onFloor,
    onZoom,
}: {
    view: ViewKind;
    /** Receives the compass's slot, for the 3D view's `compassHost`. */
    compassHost: (el: HTMLDivElement | null) => void;
    top?: ReactNode;
    /** Whether the Layers panel is open: the Layers button shows pressed. */
    layersOpen?: boolean;
    /** A press on the Layers button, which opens or closes the host's Layers panel. */
    onLayers?: () => void;
    buttons?: ReactNode;
    floor: number;
    onFloor: (floor: number) => void;
    onZoom?: (factor: number) => void;
}) {
    const step = (up: boolean) => {
        const f = floorStep(floor, up);
        if (f != null) onFloor(f);
    };
    return (
        <nav className="r-rail" data-region="rail" aria-label="Map controls">
            <div className="rail-stack">
                <div
                    ref={compassHost}
                    className="compass surface"
                    data-control="compass"
                    style={view === "world" ? undefined : {display: "none"}}
                />
                {top}
                {(onLayers != null || buttons != null) && (
                    <div className={"rail-group surface" + (view === "world" ? " under-compass" : "")}>
                        {onLayers && (
                            <button
                                type="button"
                                className={"btn" + (layersOpen ? " on" : "")}
                                aria-pressed={layersOpen}
                                aria-label="Layers"
                                data-control="layers"
                                onClick={onLayers}
                            >
                                <Icon name="layers" />
                            </button>
                        )}
                        {buttons}
                    </div>
                )}
            </div>
            <div className="rail-stack">
                <div
                    className="rail-group surface"
                    role="group"
                    aria-label={`Floor: ${FLOOR_NAME[floor]}`}
                    data-control="floor"
                >
                    <button
                        type="button"
                        className="btn"
                        aria-label="up a floor"
                        disabled={floorStep(floor, true) == null}
                        onClick={() => step(true)}
                    >
                        <Icon name="up" />
                    </button>
                    <Tooltip content={FLOOR_NAME[floor]} placement="left">
                        <div className="floor-dots" aria-hidden="true">
                            {FLOOR_ORDER.map((f) => (
                                <i key={f} className={f === floor ? "on" : undefined} />
                            ))}
                        </div>
                    </Tooltip>
                    <button
                        type="button"
                        className="btn"
                        aria-label="down a floor"
                        disabled={floorStep(floor, false) == null}
                        onClick={() => step(false)}
                    >
                        <Icon name="chev" />
                    </button>
                </div>
                {onZoom && (
                    <div className="rail-group surface" data-control="zoom">
                        <button type="button" className="btn" aria-label="zoom in" onClick={() => onZoom(1 / 1.6)}>
                            <Icon name="plus" />
                        </button>
                        <button type="button" className="btn" aria-label="zoom out" onClick={() => onZoom(1.6)}>
                            <Icon name="minus" />
                        </button>
                    </div>
                )}
            </div>
        </nav>
    );
}
