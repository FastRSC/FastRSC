import * as THREE from "three";
import {fetchSpriteSheet, type SpriteSheet} from "./api";

// The client flies a projectile over 40 of its 20 ms frames.
// https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L203
export const PROJECTILE_FLIGHT_MS = 800;
/** The client's projectile sprite, world units square (mudclient.java:5116). */
export const PROJECTILE_UNITS = 32;

/**
 * One projectile in flight, `start` on the frame clock. `fromKey` and `toKey` name the shooter and
 * the target ("npc:12", "pl:34", "bot:name"); the tile fields hold their last known positions,
 * kept when either leaves view, NaN before either was seen.
 */
export interface ProjectileFlight {
    key: string;
    sprite: number;
    fromKey: string;
    toKey: string;
    start: number;
    fx: number;
    fz: number;
    tx: number;
    tz: number;
}

/** Draws projectile sprites flying between their two entities' current positions. */
export class ProjectileLayer {
    private readonly scene: THREE.Scene;
    private readonly sprites = new Map<string, THREE.Sprite>();
    /** By flight: half its caster's height, kept for when the caster is no longer drawn. */
    private readonly heights = new Map<string, number>();
    private readonly textures = new Map<number, THREE.Texture>();
    // The sprite sheet's image, which each projectile's texture views a box of.
    private sheet: {index: SpriteSheet; image: THREE.Texture} | null = null;
    // When the sheet may next be asked for: at the first flight, and again 5 s after a failure.
    private sheetAskAt = 0;
    private disposed = false;

    constructor(scene: THREE.Scene) {
        this.scene = scene;
    }

    private askSheet(): void {
        const now = performance.now();
        if (this.sheet || now < this.sheetAskAt) return;
        this.sheetAskAt = Infinity;
        fetchSpriteSheet().then(
            (index) => {
                if (this.disposed) return;
                const image = new THREE.TextureLoader().load(index.url);
                image.magFilter = THREE.NearestFilter;
                image.minFilter = THREE.NearestFilter;
                image.colorSpace = THREE.SRGBColorSpace;
                this.sheet = {index, image};
            },
            () => {
                this.sheetAskAt = performance.now() + 5000;
            },
        );
    }

    // Projectile `n`'s box of the sheet; null until the sheet's index is in, or without one.
    private texFor(n: number): THREE.Texture | null {
        let t = this.textures.get(n);
        if (t) return t;
        this.askSheet();
        const sheet = this.sheet;
        const box = sheet?.index.sprites[`projectile-${n}`];
        if (!sheet || !box) return null;
        // Shares the sheet's image: one upload for every projectile.
        t = sheet.image.clone();
        const {width, height} = sheet.index;
        t.repeat.set(box.w / width, box.h / height);
        t.offset.set(box.x / width, 1 - (box.y + box.h) / height);
        this.textures.set(n, t);
        return t;
    }

    /**
     * Places every flight still in the air at `now`, removing the rest, and returns how many there are. `resolve`
     * gives an entity's current tile or null, `toWorld` a tile's ground position, and `casterHalfH` half the height of
     * the caster's NPC in world units, null while unknown: a flight keeps the last its caster had. A flight `drawnAt`
     * refuses where it is now is placed but hidden.
     */
    frame(
        now: number,
        flights: ProjectileFlight[],
        resolve: (key: string) => {x: number; z: number} | null,
        toWorld: (x: number, z: number) => THREE.Vector3,
        casterHalfH: (key: string) => number | null,
        drawnAt: (at: THREE.Vector3) => boolean = () => true,
    ): number {
        const used = new Set<string>();
        for (const f of flights) {
            const t = (now - f.start) / PROJECTILE_FLIGHT_MS;
            if (t < 0 || t >= 1) continue;
            const from = resolve(f.fromKey);
            if (from) {
                f.fx = from.x;
                f.fz = from.z;
            }
            const to = resolve(f.toKey);
            if (to) {
                f.tx = to.x;
                f.tz = to.z;
            }
            const halfH = casterHalfH(f.fromKey) ?? this.heights.get(f.key) ?? null;
            if (Number.isNaN(f.fx) || Number.isNaN(f.tx) || halfH == null) continue;
            this.heights.set(f.key, halfH);
            const wp = toWorld(f.fx + (f.tx - f.fx) * t, f.fz + (f.tz - f.fz) * t);
            // From 110 units above the shooter's ground to half the caster's NPC height above the target's, as the
            // client draws it. https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L5050-L5116
            const y0 = toWorld(f.fx, f.fz).y + 110;
            const y1 = toWorld(f.tx, f.tz).y + halfH;
            wp.y = y0 + (y1 - y0) * t;
            let s = this.sprites.get(f.key);
            if (!s) {
                const map = this.texFor(f.sprite);
                if (!map) continue;
                s = new THREE.Sprite(
                    new THREE.SpriteMaterial({
                        map,
                        transparent: true,
                        alphaTest: 0.05,
                        depthWrite: false,
                    }),
                );
                s.scale.set(PROJECTILE_UNITS, PROJECTILE_UNITS, 1);
                s.renderOrder = 14;
                s.userData.noPick = true;
                this.scene.add(s);
                this.sprites.set(f.key, s);
            }
            s.position.copy(wp);
            s.visible = drawnAt(wp);
            used.add(f.key);
        }
        for (const [k, s] of this.sprites) {
            if (!used.has(k)) {
                this.scene.remove(s);
                (s.material as THREE.Material).dispose();
                this.sprites.delete(k);
            }
        }
        for (const k of this.heights.keys()) {
            if (!used.has(k)) this.heights.delete(k);
        }
        window.__projectiles = {fed: flights.length, live: this.sprites.size};
        return this.sprites.size;
    }

    dispose() {
        for (const [, s] of this.sprites) {
            this.scene.remove(s);
            (s.material as THREE.Material).dispose();
        }
        this.sprites.clear();
        for (const [, t] of this.textures) t.dispose();
        this.textures.clear();
        this.sheet?.image.dispose();
        this.sheet = null;
        this.disposed = true;
    }
}
