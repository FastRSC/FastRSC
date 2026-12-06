import {useEffect, useRef, useState, type ReactNode} from "react";
import {fetchFloors, floorImage, floorWalls, type Floors} from "./api";
import {floorPoint} from "./logic";
import {SkFill} from "./Skeleton";

/** The floor image's pixels a tile takes, as the bake draws it. */
const PX_PER_TILE = 3;

const floorsCache = new Map<string, Promise<Floors>>();
function floorsOf(root: string): Promise<Floors> {
    let p = floorsCache.get(root);
    if (!p) {
        p = fetchFloors(root);
        floorsCache.set(root, p);
        p.catch(() => floorsCache.delete(root));
    }
    return p;
}

/** `then` once `img`, loaded, is decoded too: ready to paint with no wait. */
function decoded(img: HTMLImageElement, then: () => void): void {
    img.decode().then(then, then);
}

/**
 * A window on a realm's ground floor, centred on `center` (shares of the floor's width and height) at `scale` of the
 * image's own size; `pins` lie over it, placed by tile. A `focus` tile centres it in place of `center`; a tile above or
 * below the ground floor is placed where it lies on the ground floor's grid. Until the floor and its images are in
 * (decoded, or failed), the window is still to come; `onReady` once they are.
 */
export function RealmMap({
    root,
    center,
    scale,
    focus,
    pins,
    onReady,
    children,
}: {
    root: string;
    center: {x: number; y: number};
    scale: number;
    focus?: {x: number; z: number};
    pins?: {x: number; z: number; node: ReactNode}[];
    onReady?: () => void;
    children?: ReactNode;
}) {
    const boxRef = useRef<HTMLDivElement>(null);
    const [size, setSize] = useState<{w: number; h: number} | null>(null);
    const [floors, setFloors] = useState<Floors | null>(null);
    const [floorIn, setFloorIn] = useState<string | null>(null);
    const [wallsIn, setWallsIn] = useState<string | null>(null);
    const [failed, setFailed] = useState<string | null>(null);

    useEffect(() => {
        let alive = true;
        floorsOf(root).then(
            (f) => alive && setFloors(f),
            () => alive && setFailed(root),
        );
        return () => {
            alive = false;
        };
    }, [root]);

    const ready = floors != null && floorIn === root && wallsIn === root;
    const onReadyRef = useRef(onReady);
    useEffect(() => {
        onReadyRef.current = onReady;
    });
    useEffect(() => {
        if (ready) onReadyRef.current?.();
    }, [ready]);

    useEffect(() => {
        const el = boxRef.current;
        if (!el) return;
        const ro = new ResizeObserver(() => setSize({w: el.clientWidth, h: el.clientHeight}));
        ro.observe(el);
        return () => ro.disconnect();
    }, []);

    // The floor always covers the window: scaled up to it if need be, and slid back where centring would show an edge.
    const baseW = (floors?.width ?? 1008) * PX_PER_TILE;
    const baseH = (floors?.floorHeight ?? 944) * PX_PER_TILE;
    const fit = size ? Math.max(scale, size.w / baseW, size.h / baseH) : scale;
    const imgW = baseW * fit;
    const imgH = baseH * fit;
    const at = floors && focus ? floorPoint(focus.x, focus.z % floors.floorHeight, floors) : null;
    const view = at ?? center;
    const left = size ? Math.min(0, Math.max(size.w - imgW, size.w / 2 - view.x * imgW)) : 0;
    const top = size ? Math.min(0, Math.max(size.h - imgH, size.h / 2 - view.y * imgH)) : 0;

    return (
        <div className="rmap" ref={boxRef} aria-hidden>
            <div
                className="rmap-floor"
                style={{width: imgW, height: imgH, transform: `translate(${left}px, ${top}px)`}}
            >
                <img
                    src={floorImage(root)}
                    alt=""
                    draggable={false}
                    onLoad={(e) => decoded(e.currentTarget, () => setFloorIn(root))}
                    onError={() => setFloorIn(root)}
                />
                <img
                    src={floorWalls(root)}
                    alt=""
                    draggable={false}
                    className="walls"
                    onLoad={(e) => decoded(e.currentTarget, () => setWallsIn(root))}
                    onError={() => setWallsIn(root)}
                />
                {floors &&
                    pins?.map((p, i) => {
                        const pin = floorPoint(p.x, p.z % floors.floorHeight, floors);
                        return (
                            pin && (
                                <div
                                    key={i}
                                    className="rmap-pin"
                                    style={{left: `${pin.x * 100}%`, top: `${pin.y * 100}%`}}
                                >
                                    {p.node}
                                </div>
                            )
                        );
                    })}
            </div>
            {failed !== root && (floorIn !== root || floors == null) && <SkFill />}
            {children}
        </div>
    );
}
