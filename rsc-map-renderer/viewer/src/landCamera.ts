import {useCallback, useEffect, useLayoutEffect, useRef, useState} from "react";
import {fetchLandExtent} from "./api";
import {compassCamera, sameCamera} from "./camera";
import {viewportHeight} from "./viewportHeight";
import type {SharedCamera} from "./World3DView";

/** The world's width in tiles, as every map of it has it. */
const WORLD_WIDTH = 1008;
/** A floor's depth in tiles. */
const FLOOR_DEPTH = 944;

/** The pixels of a view's height its bars cover: `covered` in all, `top` of them along its top. */
export interface ViewBars {
    covered: number;
    top: number;
}

/**
 * The bars over `view` of the region grid (overlay.css `.ov-grid`) under `root`: its top region, and its foot where
 * that shows. None where there is no grid.
 */
export function gridBars(view: Element | null, root: ParentNode | null = view): ViewBars {
    const topRegion = root?.querySelector(".ov-grid > .r-top");
    if (!view || !topRegion) return {covered: 0, top: 0};
    const box = view.getBoundingClientRect();
    const top = Math.max(0, topRegion.getBoundingClientRect().bottom - box.top);
    const footRegion = root?.querySelector(".ov-grid > .r-foot");
    const foot =
        footRegion && getComputedStyle(footRegion).display !== "none"
            ? Math.max(0, box.bottom - footRegion.getBoundingClientRect().top)
            : 0;
    return {covered: top + foot, top};
}

/**
 * The camera a map opens on and its compass returns to, for `view` in `stage`: {@link compassCamera}'s about the ground
 * floor's land ({@link fetchLandExtent}), else the whole world `worldWidth` tiles across, under the bars of the region
 * grid under `root` ({@link gridBars}). Never rejects.
 */
export async function landCamera(
    view: "map" | "world",
    stage: Element | null,
    root: ParentNode | null = stage,
    worldWidth = WORLD_WIDTH,
): Promise<SharedCamera> {
    const land = await fetchLandExtent().catch(() => null);
    const box = land ?? {x0: 0, z0: 0, x1: worldWidth - 1, z1: FLOOR_DEPTH - 1};
    const bars = gridBars(stage, root);
    // A stage not laid out yet is the page's.
    const width = stage && stage.clientWidth > 0 ? stage.clientWidth : innerWidth;
    const height = stage && stage.clientHeight > 0 ? stage.clientHeight : viewportHeight();
    return compassCamera(box, view, width, height, bars.covered, worldWidth, bars.top);
}

/**
 * Places the camera a map's views share before they mount, so they open on it: one `shared` holds already, the URL's,
 * is kept; else, once the element given to `stage` is in and a `view` is shown (null while neither is), it takes
 * {@link landCamera}'s for that view in it. `placed` once it has. Until the camera is moved off it, the land camera is
 * placed afresh for each change of `view` or of the stage's size, and `onRefit` told it, to show it in the view shown.
 * `home` is the 3D view's compass camera, after which that holds again. Not `wanted` (a view that places its own
 * camera), it is placed at once, as it is.
 */
export function useOpeningCamera(
    shared: {current: SharedCamera | null},
    view: "map" | "world" | null,
    {wanted = true, onRefit}: {wanted?: boolean; onRefit?: (cam: SharedCamera) => void} = {},
): {placed: boolean; stage: (el: Element | null) => void; home: () => Promise<SharedCamera>} {
    const [placed, setPlaced] = useState(() => !wanted || shared.current != null);
    const [stage, setStage] = useState<Element | null>(null);
    const viewRef = useRef(view);
    const onRefitRef = useRef(onRefit);
    useLayoutEffect(() => {
        viewRef.current = view;
        onRefitRef.current = onRefit;
    });
    // The land camera placed last, while the shared camera is still it.
    const fittedRef = useRef<SharedCamera | null>(null);
    const refitRef = useRef<(() => void) | null>(null);
    useEffect(() => {
        if (placed || !wanted || !stage || !view) return;
        let alive = true;
        void landCamera(view, stage).then((cam) => {
            if (!alive) return;
            if (shared.current == null) {
                shared.current = cam;
                fittedRef.current = cam;
            }
            setPlaced(true);
        });
        return () => {
            alive = false;
        };
    }, [placed, wanted, stage, view, shared]);
    useEffect(() => {
        if (!placed || !wanted || !stage) return;
        let alive = true;
        const refit = () => {
            const was = fittedRef.current;
            const v = viewRef.current;
            if (!was || !v) return;
            void landCamera(v, stage).then((cam) => {
                // A refit begun since, for another view, places that view's.
                if (!alive || fittedRef.current !== was || viewRef.current !== v) return;
                // A view that keeps no yaw or pitch (the 2D map) compares on centre and zoom.
                const now = shared.current && {yaw: was.yaw, pitch: was.pitch, ...shared.current};
                if (!sameCamera(now, was)) {
                    fittedRef.current = null;
                    return;
                }
                shared.current = cam;
                fittedRef.current = cam;
                onRefitRef.current?.(cam);
            });
        };
        refitRef.current = refit;
        const resized = new ResizeObserver(refit);
        resized.observe(stage);
        return () => {
            alive = false;
            resized.disconnect();
            refitRef.current = null;
        };
    }, [placed, wanted, stage, shared]);
    useEffect(() => refitRef.current?.(), [view]);
    const home = useCallback(
        () =>
            landCamera("world", stage).then((cam) => {
                fittedRef.current = cam;
                return cam;
            }),
        [stage],
    );
    return {placed, stage: setStage, home};
}
