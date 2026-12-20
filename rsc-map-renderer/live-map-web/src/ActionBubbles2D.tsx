import {useEffect, useRef} from "react";
import L from "leaflet";
import {useMap} from "react-leaflet";
import {
    asset,
    fetchSpriteSheet,
    getItemAtlas,
    OVERHEAD_MS,
    shownUntil,
    type ItemAtlasIndex,
    type SpriteSheet,
} from "@rsc-map-renderer/world3d";
import type {MapEntity} from "./api";
import type {Glide} from "./GlidingDots";
import {Glider} from "./glide";

const PANE = "actionBubblesPane";
/** How many tiles apart the two points are that the map's scale is read from. */
const SCALE_SPAN = 1 << 14;
/** The least square an item's sprite is fitted to, in CSS pixels: the 3D view's name tag icon's. */
export const ICON_PX = 14;
/** The pixels between a dot's edge and the icon over it. */
const GAP_PX = 2;
/** The most tiles the map may show top to bottom for icons to show: the 3D view's limit for a player's name tag. */
const MAX_VIEW_TILES = 120;

/**
 * Where an item sprite `w` by `h` px goes over a dot of radius `r` centred at `px`, `py`: fitted to a square as wide as
 * the dot, at least {@link ICON_PX}, centred over the dot, its foot {@link GAP_PX} above the dot's top. CSS pixels.
 */
export function iconBox(px: number, py: number, r: number, w: number, h: number) {
    const side = Math.max(ICON_PX, 2 * r);
    const k = Math.min(side / w, side / h);
    const iw = w * k;
    const ih = h * k;
    return {x: px - iw / 2, y: py - r - GAP_PX - ih, w: iw, h: ih};
}

/**
 * The players' action bubbles on one canvas over their dots, each following its dot's glide, and a skulled player's
 * skull while it shows none, as the game's client draws it over the head (mudclient.java:6822-6853).
 */
class ActionBubbleLayer extends L.Layer {
    private readonly canvas = document.createElement("canvas");
    private readonly glider = new Glider(640);
    /** By player key: the item shown and until when, performance time. */
    private readonly shown = new Map<number, {id: number; until: number}>();
    /** By player key: the tick of the last bubble taken, so a row sent again does not show it anew. */
    private readonly seen = new Map<number, number>();
    private frame = 0;
    private timer = 0;
    private sheet: {atlas: ItemAtlasIndex; img: HTMLImageElement} | null = null;
    private sprites: {index: SpriteSheet; img: HTMLImageElement} | null = null;
    /** The skulled players' keys. */
    private skulled = new Set<number>();
    floor = 0;
    width = 0;
    floorHeight = 944;
    radius: (zoom: number) => number = () => 5;

    constructor() {
        super();
        this.canvas.style.position = "absolute";
        this.canvas.style.pointerEvents = "none";
        void getItemAtlas().then((atlas) => {
            if (!atlas) return;
            const img = new Image();
            img.onload = () => {
                this.sheet = {atlas, img};
                this.schedule();
            };
            img.src = asset(`/api/world3d/item-atlas.png?v=${atlas.baked}`);
        });
        this.askSprites();
    }

    /** Fetches the sprite sheet the skull is in, again 5 s after a failure. */
    private askSprites() {
        fetchSpriteSheet().then(
            (index) => {
                const img = new Image();
                img.onload = () => {
                    this.sprites = {index, img};
                    this.schedule();
                };
                img.src = index.url;
            },
            () => window.setTimeout(() => this.askSprites(), 5000),
        );
    }

    override onAdd(map: L.Map): this {
        const pane = map.getPane(PANE) ?? map.createPane(PANE);
        pane.style.zIndex = "470";
        pane.style.pointerEvents = "none";
        pane.appendChild(this.canvas);
        map.on("move zoom viewreset resize zoomend moveend", this.schedule);
        map.on("zoomanim", this.hide);
        this.schedule();
        return this;
    }

    override onRemove(map: L.Map): this {
        map.off("move zoom viewreset resize zoomend moveend", this.schedule);
        map.off("zoomanim", this.hide);
        cancelAnimationFrame(this.frame);
        clearTimeout(this.timer);
        this.frame = 0;
        this.canvas.remove();
        return this;
    }

    /** Forgets every player: another world, or a full snapshot of this one. */
    reset() {
        this.glider.reset();
        this.shown.clear();
        this.seen.clear();
        this.skulled.clear();
    }

    /** The players now, at `now` (performance time, ms); `ageMs` gives how long ago a tick was. */
    update(
        players: readonly MapEntity[],
        now: number,
        tickMs: number,
        stepTiles: number,
        ageMs?: (tick: number) => number,
    ) {
        this.glider.tickMs = tickMs;
        this.glider.update(players, now, stepTiles);
        const here = new Set<number>();
        this.skulled = new Set(players.filter((p) => p.skulled).map((p) => p.serverIndex));
        for (const p of players) {
            here.add(p.serverIndex);
            if (p.bubble == null || p.bubbleTick == null || this.seen.get(p.serverIndex) === p.bubbleTick) continue;
            this.seen.set(p.serverIndex, p.bubbleTick);
            const until = shownUntil(now, p.bubbleTick, OVERHEAD_MS.bubble, ageMs);
            if (until != null) this.shown.set(p.serverIndex, {id: p.bubble, until});
        }
        for (const k of this.seen.keys()) {
            if (!here.has(k)) {
                this.seen.delete(k);
                this.shown.delete(k);
            }
        }
        this.schedule();
    }

    readonly schedule = () => {
        if (this.frame === 0) this.frame = requestAnimationFrame(this.draw);
    };

    private readonly hide = () => {
        this.canvas.style.visibility = "hidden";
    };

    private readonly draw = (now: number) => {
        this.frame = 0;
        clearTimeout(this.timer);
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
        for (const [k, b] of this.shown) {
            if (now > b.until) this.shown.delete(k);
        }
        const sheet = this.sheet;
        const skull = this.sprites?.index.sprites.skull;
        if ((!sheet || this.shown.size === 0) && (!skull || this.skulled.size === 0)) return;
        // The map's projection is affine; read across many tiles, Leaflet's rounding to whole pixels is lost.
        const o = map.latLngToContainerPoint([0, 0]);
        const far = map.latLngToContainerPoint([SCALE_SPAN, SCALE_SPAN]);
        const sx = (far.x - o.x) / SCALE_SPAN;
        const sy = (far.y - o.y) / SCALE_SPAN;
        let next = Infinity;
        for (const b of this.shown.values()) next = Math.min(next, b.until);
        if (next < Infinity) this.timer = window.setTimeout(this.schedule, Math.max(0, next - now) + 1);
        if (size.y / Math.abs(sy) > MAX_VIEW_TILES) return;
        const r = this.radius(map.getZoom()) + 1;
        const zBase = this.floor * this.floorHeight;
        let gliding = false;
        ctx.imageSmoothingEnabled = false;
        const sprites = this.sprites;
        for (const k of skull && sprites ? this.skulled : []) {
            const m = this.glider.mobs.get(k);
            if (!skull || !sprites || !m || this.shown.has(k) || Math.floor(m.toZ / this.floorHeight) !== this.floor) {
                continue;
            }
            const [x, z, u] = this.glider.at(m, now);
            if (u < 1) gliding = true;
            const box = iconBox(o.x + sx * (this.width - x - 0.5), o.y + sy * (z - zBase + 0.5), r, skull.w, skull.h);
            if (box.x + box.w < 0 || box.y + box.h < 0 || box.x > size.x || box.y > size.y) continue;
            ctx.drawImage(sprites.img, skull.x, skull.y, skull.w, skull.h, box.x, box.y, box.w, box.h);
        }
        for (const [k, b] of sheet ? this.shown : []) {
            const m = this.glider.mobs.get(k);
            const f = sheet?.atlas.frames.get(b.id);
            if (!m || !f || Math.floor(m.toZ / this.floorHeight) !== this.floor) continue;
            const [x, z, u] = this.glider.at(m, now);
            if (u < 1) gliding = true;
            // A tile x spans [width - x - 1, width - x] east to west, a floor-local z [z, z + 1]: its centre.
            const box = iconBox(o.x + sx * (this.width - x - 0.5), o.y + sy * (z - zBase + 0.5), r, f.w, f.h);
            if (box.x + box.w < 0 || box.y + box.h < 0 || box.x > size.x || box.y > size.y) continue;
            if (sheet) ctx.drawImage(sheet.img, f.x, f.y, f.w, f.h, box.x, box.y, box.w, box.h);
        }
        if (gliding) this.schedule();
    };
}

/**
 * The players' action bubbles on the 2D map: the item each shows over its head, as the 3D view's name tag shows it,
 * centred over its dot for as long as the game's client shows it, and a skulled player's skull while it shows none,
 * while the map shows at most a name tag's span.
 */
export function ActionBubbles2D({
    players,
    width,
    floorHeight,
    floor,
    radius,
    glide,
    worldTick,
}: {
    players: readonly MapEntity[];
    width: number;
    floorHeight: number;
    floor: number;
    /** The players' dots' radius in pixels at a zoom. */
    radius: (zoom: number) => number;
    glide: Glide;
    /** The tick of the frame the players are of; null when the feed gives none. */
    worldTick: number | null;
}) {
    const map = useMap();
    const layerRef = useRef<ActionBubbleLayer | null>(null);
    const epochRef = useRef(glide.epoch);
    useEffect(() => {
        const layer = new ActionBubbleLayer();
        layerRef.current = layer;
        layer.addTo(map);
        return () => {
            layer.remove();
            layerRef.current = null;
        };
    }, [map]);
    useEffect(() => {
        const layer = layerRef.current;
        if (!layer) return;
        layer.width = width;
        layer.floorHeight = floorHeight;
        layer.floor = floor;
        layer.radius = radius;
        if (epochRef.current !== glide.epoch) {
            epochRef.current = glide.epoch;
            layer.reset();
        }
        const ageMs = worldTick == null ? undefined : (tick: number) => (worldTick - tick) * glide.tickMs;
        layer.update(players, performance.now(), glide.tickMs, glide.stepTiles, ageMs);
    }, [players, width, floorHeight, floor, radius, glide, worldTick]);
    return null;
}
