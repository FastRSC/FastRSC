import L from "leaflet";
import {useEffect, useMemo, useRef, useState} from "react";
import {useMap} from "react-leaflet";
import {differingObjects, objectOverrides, onAssetsChange, sceneryTileKey} from "@rsc-map-renderer/world3d";
import type {LiveSceneryRow} from "@rsc-map-renderer/world3d";
import type {SceneryPlacement} from "./api";
import {fetchScenery, fetchSceneryAtlasIndex, sceneryAtlasPngUrl} from "./api";
import type {SpriteAtlas, SpriteItem} from "./scenerySprites";
import {onFloor, spriteAtlas, spriteItems} from "./scenerySprites";

interface SceneryData {
    byFloor: Map<number, SceneryPlacement[]>;
    /** Each baked placement by its tile, `plane:x,z`, the first at a tile. */
    byTile: Map<string, SceneryPlacement>;
    atlas: SpriteAtlas;
    img: HTMLImageElement;
}

type Item = SpriteItem;

let sceneryDataPromise: Promise<SceneryData> | null = null;
onAssetsChange(() => {
    sceneryDataPromise = null;
});

async function retrying<T>(f: () => Promise<T>): Promise<T> {
    for (let attempt = 0; ; attempt++) {
        try {
            return await f();
        } catch (e) {
            if (attempt >= 60) throw e;
            await new Promise((res) => setTimeout(res, 5000));
        }
    }
}

function loadSceneryData(): Promise<SceneryData> {
    if (!sceneryDataPromise) {
        sceneryDataPromise = (async () => {
            const [placements, index] = await Promise.all([fetchScenery(), retrying(fetchSceneryAtlasIndex)]);
            const img = new Image();
            img.src = sceneryAtlasPngUrl(index.version);
            await img.decode();

            for (const e of index.entries) {
                if (e.x + e.w > img.naturalWidth || e.y + e.h > img.naturalHeight) {
                    throw new Error(
                        `scenery atlas index v${index.version} does not match the atlas PNG ` +
                            `(${img.naturalWidth}x${img.naturalHeight}) — rect ${e.id}/${e.dir} out of bounds`,
                    );
                }
            }

            const byFloor = new Map<number, SceneryPlacement[]>();
            const byTile = new Map<string, SceneryPlacement>();
            for (const p of placements) {
                let arr = byFloor.get(p.floor);
                if (!arr) byFloor.set(p.floor, (arr = []));
                arr.push(p);
                const k = sceneryTileKey(p.floor, p.x, p.z);
                if (!byTile.has(k)) byTile.set(k, p);
            }
            for (const arr of byFloor.values()) arr.sort((a, b) => a.z - b.z || a.x - b.x);
            return {byFloor, byTile, atlas: spriteAtlas(index.entries), img};
        })();
        sceneryDataPromise.catch(() => {
            sceneryDataPromise = null;
        });
    }
    return sceneryDataPromise;
}

interface RendererInternals {
    initialize(options: L.RendererOptions): void;
    _update(): void;
}
const rendererBase = L.Renderer.prototype as unknown as RendererInternals;

interface SceneryCanvas {
    _map: L.Map;
    _bounds: L.Bounds;
    _container: HTMLCanvasElement | undefined;
    _items: Item[];
    _img: HTMLImageElement;
    initialize(items: Item[], img: HTMLImageElement, options: L.RendererOptions): void;
    setItems(items: Item[]): void;
    _initContainer(): void;
    _destroyContainer(): void;
    _update(): void;
    _draw(): void;
}

const sceneryCanvasMethods: Pick<
    SceneryCanvas,
    "initialize" | "setItems" | "_initContainer" | "_destroyContainer" | "_update" | "_draw"
> &
    ThisType<SceneryCanvas> = {
    initialize(items: Item[], img: HTMLImageElement, options: L.RendererOptions) {
        rendererBase.initialize.call(this, options);
        this._items = items;
        this._img = img;
    },

    setItems(items: Item[]) {
        this._items = items;
        if (this._container) this._update();
    },

    _initContainer() {
        this._container = document.createElement("canvas");
        this._container.style.pointerEvents = "none";
    },

    _destroyContainer() {
        this._container?.remove();
        this._container = undefined;
    },

    _update() {
        rendererBase._update.call(this);
        const b = this._bounds;
        const canvas = this._container;
        if (!canvas || !b.min) return;
        const size = b.getSize();
        if (canvas.width !== size.x || canvas.height !== size.y) {
            canvas.width = size.x;
            canvas.height = size.y;
        }
        L.DomUtil.setPosition(canvas, b.min);
        this._draw();
    },

    _draw() {
        const map = this._map;
        const canvas = this._container;
        const ctx = canvas?.getContext("2d");
        const min = this._bounds.min;
        if (!canvas || !ctx || !min) return;
        ctx.clearRect(0, 0, canvas.width, canvas.height);

        const zoom = map.getZoom();
        const pxPerTile = Math.pow(2, zoom);
        const origin = map.latLngToLayerPoint([0, 0]);
        const ox = origin.x - min.x;
        const oy = origin.y - min.y;
        const cw = canvas.width;
        const ch = canvas.height;

        for (const it of this._items) {
            const e = it.e;
            const s = (pxPerTile / e.ppt) * it.fit;
            const w = e.w * s;
            const h = e.h * s;
            if (w < 2 && h < 2) continue;
            const x = ox + it.lng * pxPerTile - e.ax * s;
            const y = oy + it.lat * pxPerTile - e.ay * s;
            if (x + w < 0 || y + h < 0 || x > cw || y > ch) continue;
            ctx.drawImage(this._img, e.x, e.y, e.w, e.h, x, y, w, h);
        }
    },
};

const SceneryCanvas = L.Renderer.extend(sceneryCanvasMethods) as new (
    items: Item[],
    img: HTMLImageElement,
    options: L.RendererOptions,
) => L.Renderer & {setItems(items: Item[]): void};

export interface ScenerySpriteLayerProps {
    floor: number;
    width: number;
    pane: string;
    /**
     * Live scenery over the bake (`WorldPools.objects`): a baked sprite at a tile a row names is not drawn, and a live
     * object's is drawn in its place, as baked ones are.
     */
    objects?: readonly LiveSceneryRow[];
}

const NO_OBJECTS: readonly LiveSceneryRow[] = [];

export function ScenerySpriteLayer({floor, width, pane, objects = NO_OBJECTS}: ScenerySpriteLayerProps) {
    const map = useMap();
    const [data, setData] = useState<SceneryData | null>(null);

    useEffect(() => {
        let alive = true;
        loadSceneryData().then(
            (d) => alive && setData(d),
            (e: unknown) => console.error("scenery sprite layer disabled:", e),
        );
        return () => {
            alive = false;
        };
    }, []);

    const live = useMemo(
        () =>
            data
                ? onFloor(
                      differingObjects(objectOverrides(objects), (k) => data.byTile.get(k)),
                      floor,
                  )
                : null,
        [data, objects, floor],
    );
    const layerRef = useRef<InstanceType<typeof SceneryCanvas> | null>(null);
    const liveRef = useRef(live);
    const drawnRef = useRef(live);
    // Before the layer's effect, which builds a new layer with the live scenery as it stands.
    useEffect(() => {
        liveRef.current = live;
    }, [live]);

    useEffect(() => {
        if (!data) return;
        const items = spriteItems(data.byFloor.get(floor) ?? [], data.atlas, width, liveRef.current ?? new Map());
        const layer = new SceneryCanvas(items, data.img, {pane, padding: 0.3});
        layerRef.current = layer;
        drawnRef.current = liveRef.current;
        map.addLayer(layer);
        return () => {
            layerRef.current = null;
            map.removeLayer(layer);
        };
    }, [map, data, floor, width, pane]);

    // A change of the live scenery redraws the layer in place, the baked sprites of the floor kept.
    useEffect(() => {
        const layer = layerRef.current;
        if (!data || !layer || !live || sameOverrides(drawnRef.current, live)) return;
        drawnRef.current = live;
        layer.setItems(spriteItems(data.byFloor.get(floor) ?? [], data.atlas, width, live));
    }, [data, live, floor, width]);

    return null;
}

function sameOverrides(
    a: ReadonlyMap<string, {id: number; dir: number}> | null,
    b: ReadonlyMap<string, {id: number; dir: number}>,
) {
    if (a?.size !== b.size) return false;
    for (const [k, o] of b) {
        const w = a.get(k);
        if (w?.id !== o.id || w.dir !== o.dir) return false;
    }
    return true;
}
