import {useEffect, useRef} from "react";
import L from "leaflet";
import {useMap} from "react-leaflet";
import {bubbleLook, TILE_UNITS, type TeleportBubbles} from "@rsc-map-renderer/world3d";

const PANE = "teleportBubblesPane";
/** How many tiles apart the two points are that the map's scale is read from. */
const SCALE_SPAN = 1 << 14;
/** The fewest pixels a bubble's radius is drawn, so one still shows on a map zoomed far out. */
const MIN_RADIUS_PX = 2;

/** The bubbles of the floor shown, on one canvas over the mobs, drawn every frame while any is. */
class BubbleLayer extends L.Layer {
    private readonly canvas = document.createElement("canvas");
    private frame = 0;
    private unsubscribe: (() => void) | null = null;
    floor = 0;
    width = 0;
    floorHeight = 944;

    constructor(private readonly store: TeleportBubbles) {
        super();
        this.canvas.style.position = "absolute";
        this.canvas.style.pointerEvents = "none";
    }

    override onAdd(map: L.Map): this {
        const pane = map.getPane(PANE) ?? map.createPane(PANE);
        pane.style.zIndex = "480";
        pane.style.pointerEvents = "none";
        pane.appendChild(this.canvas);
        map.on("move zoom viewreset resize zoomend moveend", this.schedule);
        this.unsubscribe = this.store.subscribe(this.schedule);
        this.schedule();
        return this;
    }

    override onRemove(map: L.Map): this {
        map.off("move zoom viewreset resize zoomend moveend", this.schedule);
        this.unsubscribe?.();
        this.unsubscribe = null;
        cancelAnimationFrame(this.frame);
        this.frame = 0;
        this.canvas.remove();
        return this;
    }

    readonly schedule = () => {
        if (this.frame === 0) this.frame = requestAnimationFrame(this.draw);
    };

    private readonly draw = () => {
        this.frame = 0;
        const map = this._map as L.Map | undefined;
        if (!map) return;
        const size = map.getSize();
        const dpr = window.devicePixelRatio || 1;
        const canvas = this.canvas;
        if (canvas.width !== Math.round(size.x * dpr) || canvas.height !== Math.round(size.y * dpr)) {
            canvas.width = Math.round(size.x * dpr);
            canvas.height = Math.round(size.y * dpr);
            canvas.style.width = `${size.x}px`;
            canvas.style.height = `${size.y}px`;
        }
        L.DomUtil.setPosition(canvas, map.containerPointToLayerPoint([0, 0]));
        const ctx = canvas.getContext("2d");
        if (!ctx) return;
        ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
        ctx.clearRect(0, 0, size.x, size.y);
        const now = performance.now();
        const bubbles = this.store.live(now);
        if (bubbles.length === 0) return;
        // The map's projection is affine; read across many tiles, Leaflet's rounding to whole pixels is lost.
        const o = map.latLngToContainerPoint([0, 0]);
        const far = map.latLngToContainerPoint([SCALE_SPAN, SCALE_SPAN]);
        const sx = (far.x - o.x) / SCALE_SPAN;
        const sy = (far.y - o.y) / SCALE_SPAN;
        const zBase = this.floor * this.floorHeight;
        for (const b of bubbles) {
            if (Math.floor(b.z / this.floorHeight) !== this.floor) continue;
            const look = bubbleLook(b.kind, now - b.start);
            if (!look) continue;
            // A tile x spans [width - x - 1, width - x] east to west, a floor-local z [z, z + 1]: its centre.
            const px = o.x + sx * (this.width - b.x - 0.5);
            const py = o.y + sy * (b.z - zBase + 0.5);
            const r = Math.max(MIN_RADIUS_PX, (look.radius / TILE_UNITS) * Math.abs(sx));
            if (px < -r || py < -r || px > size.x + r || py > size.y + r) continue;
            ctx.globalAlpha = look.opacity;
            ctx.fillStyle = `#${look.colour.toString(16).padStart(6, "0")}`;
            ctx.beginPath();
            ctx.arc(px, py, r, 0, 2 * Math.PI);
            ctx.fill();
        }
        ctx.globalAlpha = 1;
        this.schedule();
    };
}

/**
 * The teleport and telegrab bubbles of `store` on the 2D map, each a disc at its tile's centre as wide and as long
 * shown as the game's client draws it ({@link bubbleLook}), over the players and NPCs.
 */
export function TeleportBubbles2D({
    store,
    width,
    floorHeight,
    floor,
}: {
    store: TeleportBubbles;
    width: number;
    floorHeight: number;
    floor: number;
}) {
    const map = useMap();
    const layerRef = useRef<BubbleLayer | null>(null);
    useEffect(() => {
        const layer = new BubbleLayer(store);
        layerRef.current = layer;
        layer.addTo(map);
        return () => {
            layer.remove();
            layerRef.current = null;
        };
    }, [map, store]);
    useEffect(() => {
        const layer = layerRef.current;
        if (!layer) return;
        layer.width = width;
        layer.floorHeight = floorHeight;
        layer.floor = floor;
        layer.schedule();
    }, [width, floorHeight, floor]);
    return null;
}
