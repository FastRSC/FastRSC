import {useEffect, useRef} from "react";
import L from "leaflet";
import {useMap} from "react-leaflet";
import type {MapEntity} from "./api";
import {Glider} from "./glide";

/** The fewest pixels a tile spans for its mobs to be drawn gliding. */
const MIN_GLIDE_PX = 2;

/** How many tiles apart the two points are that the map's scale is read from. */
const SCALE_SPAN = 1 << 14;

/** How the map's mobs move between updates: a step glides over a tick, anything else is placed. */
export interface Glide {
    /** How long one step is drawn over, in milliseconds: the feed's tick. */
    tickMs: number;
    /** A move of more than this many tiles along either axis in one update is placed, not glided. */
    stepTiles: number;
    /** A change forgets every mob: the next entities are placed as new (another world, or a full snapshot). */
    epoch: number;
}

export interface DotStyle {
    stroke: string;
    weight: number;
    fill: string;
    fillOpacity: number;
}

/** Mobs as dots on one canvas in a pane of the map, gliding as a {@link Glider} says. */
class DotLayer extends L.Layer {
    private readonly canvas = document.createElement("canvas");
    private readonly glider = new Glider(640);
    private frame = 0;
    floor = 0;
    width = 0;
    floorHeight = 944;
    radius: (zoom: number) => number = () => 4;
    style: DotStyle = {stroke: "#000", weight: 1, fill: "#fff", fillOpacity: 1};
    combatFill: string | null = null;

    private readonly pane: string;

    constructor(pane: string) {
        super();
        this.pane = pane;
        this.canvas.style.position = "absolute";
        this.canvas.style.pointerEvents = "none";
    }

    override onAdd(map: L.Map): this {
        map.getPane(this.pane)?.appendChild(this.canvas);
        map.on("move zoom viewreset resize zoomend moveend", this.schedule);
        map.on("zoomanim", this.hide);
        this.schedule();
        return this;
    }

    override onRemove(map: L.Map): this {
        map.off("move zoom viewreset resize zoomend moveend", this.schedule);
        map.off("zoomanim", this.hide);
        cancelAnimationFrame(this.frame);
        this.frame = 0;
        this.canvas.remove();
        return this;
    }

    /** Forgets every mob. */
    reset() {
        this.glider.reset();
    }

    /** The mobs now, at `now` (performance time, ms), each step lasting `tickMs`. */
    update(entities: readonly MapEntity[], now: number, tickMs: number, stepTiles: number) {
        this.glider.tickMs = tickMs;
        this.glider.update(entities, now, stepTiles);
        this.schedule();
    }

    readonly schedule = () => {
        if (this.frame === 0) this.frame = requestAnimationFrame(this.draw);
    };

    private readonly hide = () => {
        this.canvas.style.visibility = "hidden";
    };

    private readonly stamps = new Map<string, HTMLCanvasElement>();

    /** A dot of `fill` and radius `r` in CSS pixels, drawn once and stamped for each mob. */
    private stamp(fill: string, r: number, dpr: number): HTMLCanvasElement {
        const s = this.style;
        const key = `${fill}|${r}|${dpr}|${s.stroke}|${s.weight}|${s.fillOpacity}`;
        let c = this.stamps.get(key);
        if (c) return c;
        const side = Math.ceil((2 * r + 2 * s.weight + 2) * dpr);
        c = document.createElement("canvas");
        c.width = c.height = side;
        const ctx = c.getContext("2d");
        if (ctx) {
            ctx.scale(dpr, dpr);
            const mid = side / dpr / 2;
            ctx.beginPath();
            ctx.arc(mid, mid, r, 0, 2 * Math.PI);
            ctx.globalAlpha = s.fillOpacity;
            ctx.fillStyle = fill;
            ctx.fill();
            ctx.globalAlpha = 1;
            if (s.weight > 0) {
                ctx.lineWidth = s.weight;
                ctx.strokeStyle = s.stroke;
                ctx.stroke();
            }
        }
        if (this.stamps.size > 64) this.stamps.clear();
        this.stamps.set(key, c);
        return c;
    }

    private readonly draw = (now: number) => {
        this.frame = 0;
        const map = this._map as L.Map | undefined;
        if (!map) return;
        const size = map.getSize();
        const dpr = window.devicePixelRatio || 1;
        const canvas = this.canvas;
        canvas.style.visibility = "";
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
        // The map's projection is affine: a tile's container point is a scale and an offset of its lat and lng. Leaflet
        // rounds a container point to whole pixels, so the scale is read across many tiles, where that rounding is lost.
        const o = map.latLngToContainerPoint([0, 0]);
        const far = map.latLngToContainerPoint([SCALE_SPAN, SCALE_SPAN]);
        const sx = (far.x - o.x) / SCALE_SPAN;
        const sy = (far.y - o.y) / SCALE_SPAN;
        const r = this.radius(map.getZoom());
        const plain = this.stamp(this.style.fill, r, dpr);
        const fighting = this.combatFill ? this.stamp(this.combatFill, r, dpr) : plain;
        const half = plain.width / dpr / 2;
        const side = plain.width / dpr;
        // A step shorter than a couple of pixels is not seen gliding: such a map is drawn once an update.
        const glides = Math.abs(sx) >= MIN_GLIDE_PX;
        const zBase = this.floor * this.floorHeight;
        let gliding = false;
        for (const t of this.glider.mobs.values()) {
            if (Math.floor(t.toZ / this.floorHeight) !== this.floor) continue;
            let x = t.toX;
            let z = t.toZ;
            if (glides) {
                const at = this.glider.at(t, now);
                x = at[0];
                z = at[1];
                if (at[2] < 1) gliding = true;
            }
            const px = o.x + sx * (this.width - x - 0.5);
            const py = o.y + sy * (z - zBase + 0.5);
            if (px < -half || py < -half || px > size.x + half || py > size.y + half) continue;
            ctx.drawImage(t.combat ? fighting : plain, px - half, py - half, side, side);
        }
        if (gliding) this.schedule();
    };
}

/**
 * NPCs or players drawn as gliding dots ({@link Glide}) in `pane`: what the map draws in place of a marker each when the
 * page asks for gliding mobs.
 */
export function GlidingDots({
    entities,
    width,
    floorHeight,
    floor,
    pane,
    radius,
    style,
    combatFill,
    glide,
}: {
    entities: readonly MapEntity[];
    width: number;
    floorHeight: number;
    floor: number;
    pane: string;
    /** The dot's radius in pixels at a zoom. */
    radius: (zoom: number) => number;
    style: DotStyle;
    /** The fill of a mob in combat; null for its usual one. */
    combatFill: string | null;
    glide: Glide;
}) {
    const map = useMap();
    const layerRef = useRef<DotLayer | null>(null);
    const epochRef = useRef(glide.epoch);
    useEffect(() => {
        const layer = new DotLayer(pane);
        layerRef.current = layer;
        layer.addTo(map);
        return () => {
            layer.remove();
            layerRef.current = null;
        };
    }, [map, pane]);
    useEffect(() => {
        const layer = layerRef.current;
        if (!layer) return;
        layer.width = width;
        layer.floorHeight = floorHeight;
        layer.floor = floor;
        layer.radius = radius;
        layer.style = style;
        layer.combatFill = combatFill;
        if (epochRef.current !== glide.epoch) {
            epochRef.current = glide.epoch;
            layer.reset();
        }
        layer.update(entities, performance.now(), glide.tickMs, glide.stepTiles);
    }, [entities, width, floorHeight, floor, radius, style, combatFill, glide]);
    return null;
}
