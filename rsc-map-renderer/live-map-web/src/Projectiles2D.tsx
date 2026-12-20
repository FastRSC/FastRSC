import {useEffect, useRef} from "react";
import L from "leaflet";
import {useMap} from "react-leaflet";
import {
    fetchSpriteSheet,
    PROJECTILE_FLIGHT_MS,
    type SpriteBox,
    type SpriteSheet,
    type WorldProjectiles,
} from "@rsc-map-renderer/world3d";
import type {MapEntity} from "./api";
import type {Glide} from "./GlidingDots";
import {Glider} from "./glide";

const PANE = "projectilesPane";
/** How many tiles apart the two points are that the map's scale is read from. */
const SCALE_SPAN = 1 << 14;
/** The client's projectile sprite, a quarter of a tile square (mudclient.java:5116); at least this many CSS pixels. */
const SPRITE_TILES = 32 / 128;
const MIN_SPRITE_PX = 8;
/** The most tiles the map may show top to bottom for projectiles to show: the action bubbles' limit. */
const MAX_VIEW_TILES = 120;

/** The projectiles of `store` on one canvas, each flown from its caster's dot to its victim's as both glide. */
class ProjectileLayer2D extends L.Layer {
    private readonly canvas = document.createElement("canvas");
    private readonly players = new Glider(640);
    private readonly npcs = new Glider(640);
    private sheet: {index: SpriteSheet; img: HTMLImageElement} | null = null;
    private frame = 0;
    private unsubscribe: (() => void) | null = null;
    floor = 0;
    width = 0;
    floorHeight = 944;

    constructor(private readonly store: WorldProjectiles) {
        super();
        this.canvas.style.position = "absolute";
        this.canvas.style.pointerEvents = "none";
        this.askSheet();
    }

    /** Fetches the sprite sheet, again 5 s after a failure. */
    private askSheet() {
        fetchSpriteSheet().then(
            (index) => {
                const img = new Image();
                img.onload = () => {
                    this.sheet = {index, img};
                    this.schedule();
                };
                img.src = index.url;
            },
            () => window.setTimeout(() => this.askSheet(), 5000),
        );
    }

    override onAdd(map: L.Map): this {
        const pane = map.getPane(PANE) ?? map.createPane(PANE);
        pane.style.zIndex = "475";
        pane.style.pointerEvents = "none";
        pane.appendChild(this.canvas);
        map.on("move zoom viewreset resize zoomend moveend", this.schedule);
        map.on("zoomanim", this.hide);
        this.unsubscribe = this.store.subscribe(this.schedule);
        this.schedule();
        return this;
    }

    override onRemove(map: L.Map): this {
        map.off("move zoom viewreset resize zoomend moveend", this.schedule);
        map.off("zoomanim", this.hide);
        this.unsubscribe?.();
        this.unsubscribe = null;
        cancelAnimationFrame(this.frame);
        this.frame = 0;
        this.canvas.remove();
        return this;
    }

    /** Forgets every mob: another world, or a full snapshot of this one. */
    reset() {
        this.players.reset();
        this.npcs.reset();
    }

    update(players: readonly MapEntity[], npcs: readonly MapEntity[], now: number, glide: Glide) {
        this.players.tickMs = glide.tickMs;
        this.npcs.tickMs = glide.tickMs;
        this.players.update(players, now, glide.stepTiles);
        this.npcs.update(npcs, now, glide.stepTiles);
        this.schedule();
    }

    readonly schedule = () => {
        if (this.frame === 0) this.frame = requestAnimationFrame(this.draw);
    };

    private readonly hide = () => {
        this.canvas.style.visibility = "hidden";
    };

    /** By flight: its caster's and victim's last places drawn, kept for when either is gone. */
    private readonly ends = new Map<string, {from: [number, number] | null; to: [number, number] | null}>();

    /** Where the mob of `key` is drawn at `now`, floor-local tiles; null while it is not on the floor shown. */
    private at(key: string, now: number): [number, number] | null {
        const npc = key.startsWith("npc:");
        const m = (npc ? this.npcs : this.players).mobs.get(Number(key.slice(npc ? 4 : 3)));
        if (!m || Math.floor(m.toZ / this.floorHeight) !== this.floor) return null;
        const [x, z] = (npc ? this.npcs : this.players).at(m, now);
        return [x, z - this.floor * this.floorHeight];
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
        const flights = this.store.live(now, PROJECTILE_FLIGHT_MS);
        for (const k of this.ends.keys()) {
            if (!flights.some((f) => f.key === k)) this.ends.delete(k);
        }
        const sheet = this.sheet;
        if (flights.length === 0 || !sheet) return;
        // The map's projection is affine; read across many tiles, Leaflet's rounding to whole pixels is lost.
        const o = map.latLngToContainerPoint([0, 0]);
        const far = map.latLngToContainerPoint([SCALE_SPAN, SCALE_SPAN]);
        const sx = (far.x - o.x) / SCALE_SPAN;
        const sy = (far.y - o.y) / SCALE_SPAN;
        if (size.y / Math.abs(sy) > MAX_VIEW_TILES) return;
        const side = Math.max(MIN_SPRITE_PX, SPRITE_TILES * Math.abs(sx));
        ctx.imageSmoothingEnabled = false;
        let drawn = 0;
        for (const f of flights) {
            const ends = this.ends.get(f.key) ?? {from: null, to: null};
            this.ends.set(f.key, ends);
            ends.from = this.at(f.fromKey, now) ?? ends.from;
            ends.to = this.at(f.toKey, now) ?? ends.to;
            const {from, to} = ends;
            const box = sheet.index.sprites[`projectile-${f.sprite}`] as SpriteBox | undefined;
            if (!from || !to || !box) continue;
            // The client's range counts down from 40 a 20 ms frame: the sprite moves from caster to victim in steps.
            const u = Math.min(40, Math.floor((now - f.start) / (PROJECTILE_FLIGHT_MS / 40))) / 40;
            const x = from[0] + (to[0] - from[0]) * u;
            const z = from[1] + (to[1] - from[1]) * u;
            // A tile x spans [width - x - 1, width - x] east to west, a floor-local z [z, z + 1]: its centre.
            const px = o.x + sx * (this.width - x - 0.5);
            const py = o.y + sy * (z + 0.5);
            if (px < -side || py < -side || px > size.x + side || py > size.y + side) continue;
            ctx.drawImage(sheet.img, box.x, box.y, box.w, box.h, px - side / 2, py - side / 2, side, side);
            drawn++;
        }
        // Once none is drawn, this frame cleared the last; a new one, a move or a glide's update draws again.
        if (drawn > 0) this.schedule();
    };
}

/**
 * The projectiles of `store` on the 2D map: each the client's sprite, flown from its caster's dot to its victim's over
 * the client's 40 frames, while both are on the floor shown and the map shows at most an action bubble's span.
 */
export function Projectiles2D({
    store,
    players,
    npcs,
    width,
    floorHeight,
    floor,
    glide,
}: {
    store: WorldProjectiles;
    players: readonly MapEntity[];
    npcs: readonly MapEntity[];
    width: number;
    floorHeight: number;
    floor: number;
    glide: Glide;
}) {
    const map = useMap();
    const layerRef = useRef<ProjectileLayer2D | null>(null);
    const epochRef = useRef(glide.epoch);
    useEffect(() => {
        const layer = new ProjectileLayer2D(store);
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
        if (epochRef.current !== glide.epoch) {
            epochRef.current = glide.epoch;
            layer.reset();
        }
        layer.update(players, npcs, performance.now(), glide);
    }, [map, store, players, npcs, width, floorHeight, floor, glide]);
    return null;
}
