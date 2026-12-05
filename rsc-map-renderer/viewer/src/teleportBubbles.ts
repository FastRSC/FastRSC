import * as THREE from "three";
import {OVERLAY_BAND, type OverlayContext, type ViewerOverlay} from "./World3DOverlays";

/**
 * A teleport or telegrab bubble as the game's client draws it: a flat disc facing the camera, drawn for 51 of its
 * 20 ms cycles (time 0 to 50, one more each cycle), growing, its colour going from blue (a teleport) or red (a
 * telegrab) towards cyan or yellow, and fading.
 *
 * - colour `255 + time * 1280` for a teleport, `0xff0000 + time * 1280` for a telegrab: green rises 5 a cycle;
 * - alpha `255 - time * 5` of 256;
 * - radius `20 + time * 2` pixels for a teleport, `10 + time` for a telegrab, round the middle of a sprite one tile wide
 *   (128 units) standing on the tile's centre, 256 units tall for a teleport and 64 for a telegrab;
 * - the radius is in the client's pixels, not scaled by distance, which this gives in world units at its camera
 *   outdoors, where it stands `cameraZoom` 750 doubled, 1500 units, from what it looks at, 512 pixels a unit away
 *   (a projection shift of 9).
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L7086-L7110
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L5160-L5175
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L12329-L12341
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L314
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L516
 */
export const BUBBLE_CYCLE_MS = 20;
/** The last cycle drawn: one past it, the client drops the bubble. */
export const BUBBLE_LAST_CYCLE = 50;
export const BUBBLE_SHOWN_MS = (BUBBLE_LAST_CYCLE + 1) * BUBBLE_CYCLE_MS;
/**
 * The most bubbles the client draws at once; it ignores one that comes while it has as many.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/PacketHandler.java#L2459
 */
export const BUBBLE_CAP = 50;
/** World units a client pixel spans at its outdoor camera's distance: 1500 units, 512 pixels a unit away. */
export const UNITS_PER_PIXEL = 1500 / 512;
export const TILE_UNITS = 128;

/** A bubble the page was sent: `kind` 0 a teleport, 1 a telegrab; `start` when its frame landed, performance ms. */
export interface TeleportBubble {
    x: number;
    z: number;
    kind: number;
    start: number;
}

/** How a bubble looks at one cycle: its colour as 0xrrggbb, its opacity 0 to 1, its radius and height in world units. */
export interface BubbleLook {
    colour: number;
    opacity: number;
    radius: number;
    /** How far above the tile's ground its middle is, measured up the screen as the client's sprites stand. */
    height: number;
}

/** A bubble of `kind` `elapsedMs` after it came; null once the client no longer draws it, or for a kind it has not. */
export function bubbleLook(kind: number, elapsedMs: number): BubbleLook | null {
    if (elapsedMs < 0 || elapsedMs >= BUBBLE_SHOWN_MS || (kind !== 0 && kind !== 1)) return null;
    const time = Math.floor(elapsedMs / BUBBLE_CYCLE_MS);
    const opacity = (255 - time * 5) / 256;
    if (kind === 0) {
        return {colour: 255 + time * 1280, opacity, radius: (20 + time * 2) * UNITS_PER_PIXEL, height: 256 / 2};
    }
    return {colour: 0xff0000 + time * 1280, opacity, radius: (10 + time) * UNITS_PER_PIXEL, height: 64 / 2};
}

/**
 * The bubbles a page is drawing: added as their frames land, each gone {@link BUBBLE_SHOWN_MS} later. Both views read
 * it every frame they draw; a listener hears of each bubble added, to start drawing.
 */
export class TeleportBubbles {
    private bubbles: TeleportBubble[] = [];
    private readonly listeners = new Set<() => void>();

    add(bubbles: readonly {x: number; z: number; kind: number}[], now: number): void {
        if (bubbles.length === 0) return;
        const live = this.live(now);
        const room = Math.max(0, BUBBLE_CAP - live.length);
        if (room === 0) return;
        this.bubbles = live.concat(bubbles.slice(0, room).map((b) => ({x: b.x, z: b.z, kind: b.kind, start: now})));
        for (const l of this.listeners) l();
    }

    /** The bubbles still drawn at `now`. */
    live(now: number): TeleportBubble[] {
        if (this.bubbles.some((b) => now - b.start >= BUBBLE_SHOWN_MS)) {
            this.bubbles = this.bubbles.filter((b) => now - b.start < BUBBLE_SHOWN_MS);
        }
        return this.bubbles;
    }

    /** Drops every bubble: another world, or a full snapshot of this one. */
    clear(): void {
        this.bubbles = [];
        for (const l of this.listeners) l();
    }

    subscribe(changed: () => void): () => void {
        this.listeners.add(changed);
        return () => {
            this.listeners.delete(changed);
        };
    }
}

let discTexture: THREE.Texture | null = null;

/** A white disc filling its square, edge to edge, shared by every bubble. */
function disc(): THREE.Texture {
    if (discTexture) return discTexture;
    const side = 128;
    const c = document.createElement("canvas");
    c.width = c.height = side;
    const g = c.getContext("2d");
    if (g) {
        g.fillStyle = "#fff";
        g.beginPath();
        g.arc(side / 2, side / 2, side / 2, 0, 2 * Math.PI);
        g.fill();
    }
    discTexture = new THREE.CanvasTexture(c);
    discTexture.colorSpace = THREE.SRGBColorSpace;
    return discTexture;
}

/**
 * The 3D view's bubbles on the floor shown: each a disc facing the camera, as wide as the client draws it, its middle
 * raised from the tile's ground up the screen, as the client stands its sprites up in screen space rather than in the
 * world. It is depth-tested at that one depth, as the client's painter sorts its sprite: ground and walls nearer the
 * camera cover it, farther ones do not.
 */
export function teleportBubblesOverlay(): ViewerOverlay<TeleportBubbles> {
    const sprites: THREE.Sprite[] = [];
    const at = new THREE.Vector3();
    const up = new THREE.Vector3();
    return {
        frame(ctx: OverlayContext, store: TeleportBubbles) {
            const now = performance.now();
            up.setFromMatrixColumn(ctx.camera.matrixWorld, 1).normalize();
            let n = 0;
            let dueMs: number | undefined;
            for (const b of store.live(now)) {
                if (Math.floor(b.z / 944) !== ctx.floor) continue;
                const look = bubbleLook(b.kind, now - b.start);
                if (!look) continue;
                dueMs = Math.min(dueMs ?? Infinity, BUBBLE_CYCLE_MS - ((now - b.start) % BUBBLE_CYCLE_MS));
                let s = n < sprites.length ? sprites[n] : null;
                if (!s) {
                    s = new THREE.Sprite(
                        new THREE.SpriteMaterial({map: disc(), transparent: true, depthWrite: false, fog: false}),
                    );
                    s.renderOrder = OVERLAY_BAND.chrome - 1;
                    s.userData.noPick = true;
                    sprites.push(s);
                    ctx.group.add(s);
                }
                ctx.toWorld(b.x, b.z, at);
                s.position.copy(at).addScaledVector(up, look.height);
                s.scale.set(2 * look.radius, 2 * look.radius, 1);
                const m = s.material;
                m.color.setHex(look.colour);
                m.opacity = look.opacity;
                s.visible = true;
                s.updateMatrix();
                s.updateMatrixWorld();
                n++;
            }
            for (let i = n; i < sprites.length; i++) sprites[i].visible = false;
            return dueMs;
        },
        dispose() {
            for (const s of sprites) s.material.dispose();
            sprites.length = 0;
        },
    };
}
