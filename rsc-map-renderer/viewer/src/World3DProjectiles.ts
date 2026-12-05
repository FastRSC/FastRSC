import * as THREE from "three";
import {fetchSpriteSheet, type SpriteSheet} from "./api";

// The client flies a projectile over 40 of its frames.
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L203
export const PROJECTILE_FLIGHT_MS = 800;

/**
 * One projectile in flight, `start` on the frame clock. `fromKey` and `toKey` name the shooter and
 * the target ("npc:12", "pl:34", "bot:name"); the tile fields hold their last known positions,
 * kept when either leaves view.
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
     * Places every flight still in the air at `now`, removing the rest. `resolve` gives an entity's
     * current tile or null, `toWorld` a tile's ground position, and `halfH` an entity's half height in
     * world units.
     */
    frame(
        now: number,
        flights: ProjectileFlight[],
        resolve: (key: string) => {x: number; z: number} | null,
        toWorld: (x: number, z: number) => THREE.Vector3,
        halfH: (key: string) => number,
    ) {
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
            const wp = toWorld(f.fx + (f.tx - f.fx) * t, f.fz + (f.tz - f.fz) * t);
            // From 110 units above the shooter's ground to the target's middle, as the client draws it.
            // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L5065
            const y0 = toWorld(f.fx, f.fz).y + 110;
            const y1 = toWorld(f.tx, f.tz).y + halfH(f.toKey);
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
                s.scale.set(44, 44, 1);
                s.renderOrder = 14;
                s.userData.noPick = true;
                this.scene.add(s);
                this.sprites.set(f.key, s);
            }
            s.position.copy(wp);
            used.add(f.key);
        }
        for (const [k, s] of this.sprites) {
            if (!used.has(k)) {
                this.scene.remove(s);
                (s.material as THREE.Material).dispose();
                this.sprites.delete(k);
            }
        }
        window.__projectiles = {fed: flights.length, live: this.sprites.size};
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
