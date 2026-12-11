// The Map tab: Client_Base's drawUiTabMinimap (orsc/mudclient.java:9170-9308) with C_CUSTOM_UI off
// (docs/2026-12-09-map-client.md §13.4). Positions are tiles; the client's are a tile times 128 plus 64 (tileSize,
// PacketHandler.java:1369-1371), local to its loaded region.
import type {MinimapView} from "./model.ts";
import type {Frame} from "./screen.ts";
import type {Sprite} from "./surface.ts";

const WIDTH = 156;
const HEIGHT = 152;
/** The anti-macro jitter, minimapRandom_1 and _2, left out. */
const SCALE = 192;
/** The terrain sprite's side, the region's 95 drawn tiles at 3 px (World.java:891). */
const TERRAIN = 285;
/** The world's offsets and floor height the server sends (PacketHandler.java:1974-1978): 2304, 1776, 944. */
const OFFSET_X = 2304;
const OFFSET_Z = 1776;
const FLOOR_HEIGHT = 944;

/** FastMath.trigTable_1024 (FastMath.java:28-31): sines, then cosines, of 1024ths of a turn, times 32768. */
const TRIG_1024: Int32Array = (() => {
    const t = new Int32Array(2048);
    for (let i = 0; i < 1024; i++) {
        t[i] = Math.trunc(Math.sin(i * 0.00613592315) * 32768);
        t[1024 + i] = Math.trunc(Math.cos(i * 0.00613592315) * 32768);
    }
    return t;
})();

/** Java's int division. */
function idiv(a: number, b: number): number {
    return (a / b) | 0;
}

/** The client's loaded region (loadNextRegion, mudclient.java:14983-15008), absolute tiles. */
export interface Region {
    plane: number;
    baseX: number;
    baseZ: number;
    /** Its bounds in the client's offset coordinates, past which it loads the next. */
    minX: number;
    maxX: number;
    minZ: number;
    maxZ: number;
}

/** The region the client holds at `x`, `z`, keeping `held` while the tile is inside its bounds. */
export function regionAt(x: number, z: number, held: Region | null): Region {
    const plane = Math.floor(z / FLOOR_HEIGHT);
    const offsetZ = OFFSET_Z - plane * FLOOR_HEIGHT;
    const wantX = x + OFFSET_X;
    const wantZ = z + offsetZ;
    if (
        held !== null &&
        held.plane === plane &&
        held.minX < wantX &&
        held.maxX > wantX &&
        held.minZ < wantZ &&
        wantZ < held.maxZ
    ) {
        return held;
    }
    const midX = idiv(wantX + 24, 48);
    const midZ = idiv(24 + wantZ, 48);
    return {
        plane,
        baseX: midX * 48 - 48 - OFFSET_X,
        baseZ: midZ * 48 - 48 - offsetZ,
        minX: midX * 48 - 32,
        maxX: midX * 48 + 32,
        minZ: midZ * 48 - 32,
        maxZ: midZ * 48 + 32,
    };
}

/** The 156 × 152 box's left and top on a surface `width` wide (:9172-9185). */
function box(width: number): {x: number; y: number} {
    return {x: width - 199 + 40, y: 36};
}

/**
 * Where a dot at `dx`, `dz` client units from the character is drawn (:9204-9241): the client's own pixel, on a surface
 * `width` wide, the camera at `rotation`.
 */
export function dotAt(width: number, rotation: number, dx: number, dz: number): {x: number; y: number} {
    const {x: posX, y: posY} = box(width);
    const r = 255 & rotation;
    const sin = TRIG_1024[1023 & (1024 - r * 4)];
    const cos = TRIG_1024[(1023 & (1024 - r * 4)) + 1024];
    const mX = idiv(SCALE * dx * 3, 2048);
    const mZ = idiv(SCALE * dz * 3, 2048);
    const sx = (cos * mX + sin * mZ) >> 18;
    const sz = (cos * mZ - sin * mX) >> 18;
    return {x: sx + posX + WIDTH / 2, y: posY - sz + HEIGHT / 2};
}

/** The client units from the character a click at `mouseX`, `mouseY` walks towards (:9268-9278). */
export function clickAt(width: number, rotation: number, mouseX: number, mouseY: number): {dx: number; dz: number} {
    const {x: posX, y: posY} = box(width);
    const r = 255 & rotation;
    const mZ = idiv((mouseY - HEIGHT / 2 - posY) * 16384, SCALE * 3);
    const mX = idiv((mouseX + (-(WIDTH / 2) - posX)) * 16384, SCALE * 3);
    const sin = TRIG_1024[(1024 - r * 4) & 1023];
    const cos = TRIG_1024[1024 + (1023 & (1024 - r * 4))];
    const dx = (mZ * sin + cos * mX) >> 15;
    const dz = (cos * mZ - sin * mX) >> 15;
    return {dx, dz: -dz};
}

export class MinimapTab {
    private region: Region | null = null;

    /**
     * One frame of the tab. `mustDrawMenu` is the client's: false while its right-click menu is open, when the tab
     * takes no click.
     */
    draw(f: Frame, mustDrawMenu = true): void {
        const {s, a, model} = f;
        const view = model.minimap;
        const posX = s.width - 199;
        s.drawSprite(a.gui("GUI:2"), posX - 49, 3);
        const {x, y} = box(s.width);
        s.drawBox(x, y, WIDTH, HEIGHT, 0);
        const relX = f.pointer.x - posX;
        const relY = f.pointer.y - y;
        const pointed = mustDrawMenu && relX >= 40 && relY >= 0 && relX < 196 && relY < 152;
        if (view === null) {
            if (pointed) f.click = 0;
            return;
        }
        const region = regionAt(view.self.x, view.self.z, this.region);
        this.region = region;
        s.setBounds(x, y, x + WIDTH, y + HEIGHT);
        const rotation = 255 & view.rotation;
        this.drawTerrain(f, view, region, rotation);
        const dot = (tx: number, tz: number, colour: number) => {
            const p = dotAt(s.width, rotation, (tx - view.self.x) * 128, (tz - view.self.z) * 128);
            // drawMinimapEntity (:6452), its cross of five pixels.
            s.setPixel(p.x, p.y, colour);
            s.setPixel(p.x - 1, p.y, colour);
            s.setPixel(1 + p.x, p.y, colour);
            s.setPixel(p.x, p.y - 1, colour);
            s.setPixel(p.x, p.y + 1, colour);
        };
        for (const o of view.objects ?? []) dot(o.x, o.z, 0x00ffff);
        for (const i of view.items) dot(i.x, i.z, 0xff0000);
        for (const n of view.npcs) dot(n.x, n.z, 0xffff00);
        // The character first, as the client creates its own player first (PacketHandler.java:1380); a friend online
        // green (:9240-9247); an online member of the party blue, its circle drawn under its cross (:9256-9263). The
        // clans' circles are the custom client's too, which neither realm has.
        dot(view.self.x, view.self.z, 0xffffff);
        for (const p of view.players) {
            let colour = p.friend ? 0x00ff00 : 0xffffff;
            if (p.party === true) {
                colour = 0x0b5394;
                const c = dotAt(s.width, rotation, (p.x - view.self.x) * 128, (p.z - view.self.z) * 128);
                s.drawCircle(c.x, c.y, 2, colour, 255);
            }
            dot(p.x, p.z, colour);
        }
        s.drawCircle(x + WIDTH / 2, HEIGHT / 2 + y, 2, 0xffffff, 255);
        s.drawMinimapSprite(a.gui("GUI:21"), y + 19, x + 19, 128, 255 & (rotation + 128));
        s.resetBounds();
        if (!pointed) return;
        if (f.click === 1) {
            const {dx, dz} = clickAt(s.width, rotation, f.pointer.x, f.pointer.y);
            const localX = (view.self.x - region.baseX) * 128 + 64 + dx;
            const localZ = (view.self.z - region.baseZ) * 128 + 64 + dz;
            f.host.command({
                kind: "walk_minimap",
                x: region.baseX + idiv(localX, 128),
                z: region.baseZ + idiv(localZ, 128),
            });
        }
        f.click = 0;
    }

    /** The region's minimap sprite, turned with the camera round the character (:9191-9202). */
    private drawTerrain(f: Frame, view: MinimapView, region: Region, rotation: number): void {
        const terrain = f.model.terrain;
        if (terrain === null) return;
        const pixels = terrain(region.plane, region.baseX, region.baseZ);
        if (pixels === null) return;
        const sprite: Sprite = {
            width: TERRAIN,
            height: TERRAIN,
            requiresShift: false,
            xShift: 0,
            yShift: 0,
            boxWidth: TERRAIN,
            boxHeight: TERRAIN,
            pixels,
        };
        const {s} = f;
        const {x, y} = box(s.width);
        const currentX = (view.self.x - region.baseX) * 128 + 64;
        const currentZ = (view.self.z - region.baseZ) * 128 + 64;
        let mX = idiv(SCALE * (currentX - 6040) * 3, 2048);
        let mZ = idiv(SCALE * (currentZ - 6040) * 3, 2048);
        const sin = TRIG_1024[1023 & (1024 - rotation * 4)];
        const cos = TRIG_1024[(1023 & (1024 - rotation * 4)) + 1024];
        const turned = (mX * cos + sin * mZ) >> 18;
        mZ = (mZ * cos - mX * sin) >> 18;
        mX = turned;
        s.drawMinimapSprite(sprite, y + HEIGHT / 2 + mZ, WIDTH / 2 + x - mX, SCALE, 255 & (64 + rotation));
    }
}
