import * as THREE from "three";
import type {GameFont, OverheadLine} from "./World3DChatFont";
import {context2d} from "./need";

/** Slot widths in font pixels: a line takes the narrowest it fits, its shadow's pixel included. */
const WIDTHS = [24, 48, 96, 160, 240, 304];
/** The atlas's sides, px: made at the first line, 16 MB, and grown to 64 MB at most. */
const SIDES = [2048, 4096];
/** How long a frame spends drawing lines into the atlas, ms: what is left waits for the next frame. */
const DRAW_BUDGET_MS = 3;

interface Slot {
    x: number;
    y: number;
    cls: number;
    key: string;
    /** The frame it was last drawn in. */
    shown: number;
}

const VERTEX = /* glsl */ `
attribute vec4 rect;
attribute vec4 uvRect;
uniform vec2 view;
uniform vec2 offset;
varying vec2 vUv;
void main() {
    vec2 p = rect.xy + offset + position.xy * rect.zw;
    vUv = mix(uvRect.xy, uvRect.zw, position.xy);
    gl_Position = vec4(p.x / view.x * 2.0 - 1.0, 1.0 - p.y / view.y * 2.0, 0.0, 1.0);
}`;

const FRAGMENT = /* glsl */ `
uniform sampler2D map;
varying vec2 vUv;
void main() {
    vec4 c = texture2D(map, vUv);
    if (c.a < 0.004) discard;
    gl_FragColor = c;
}`;

/**
 * Overhead chat drawn over the scene in one instanced draw: each distinct line is drawn once into a shared atlas and
 * kept while it is shown, the lines shown longest ago making room for new ones when it is full. A frame is
 * {@link begin}, a {@link put} per line, then {@link end}. Positions are CSS pixels of the view.
 */
export class OverheadAtlas {
    private side = 0;
    private texture: THREE.DataTexture | null = null;
    private scale = 1;
    private rowH = 0;
    private rows: number[] = [];
    private readonly free = WIDTHS.map(() => [] as Slot[]);
    private readonly used = WIDTHS.map(() => [] as Slot[]);
    private readonly slots = new Map<string, Slot>();
    private readonly scratch = WIDTHS.map(() => ({
        canvas: null as HTMLCanvasElement | null,
        tex: null as THREE.CanvasTexture | null,
    }));
    private frameNo = 0;
    private full = false;
    private drawUntil = Infinity;
    /** Whether a line new to the atlas has been drawn since {@link begin}: one always is, so lines keep coming. */
    private drewNew = false;
    /** Lines put this frame with no time left to draw them, for {@link drain}. */
    private readonly deferred: {font: GameFont; key: string; line: OverheadLine; x: number; y: number}[] = [];
    private count = 0;
    private rect = new Float32Array(0);
    private uv = new Float32Array(0);
    private readonly geometry = new THREE.InstancedBufferGeometry();
    private readonly material: THREE.ShaderMaterial;
    private readonly mesh: THREE.Mesh;
    private readonly at = new THREE.Vector2();

    constructor(
        scene: THREE.Scene,
        private readonly renderer: THREE.WebGLRenderer,
        /** The layer the scene's own camera draws and no other pass does. */
        layer: number,
    ) {
        const quad = new THREE.BufferGeometry();
        quad.setAttribute("position", new THREE.Float32BufferAttribute([0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 1, 0], 3));
        quad.setIndex([0, 2, 1, 1, 2, 3]);
        this.geometry.setIndex(quad.getIndex());
        this.geometry.setAttribute("position", quad.getAttribute("position"));
        this.material = new THREE.ShaderMaterial({
            side: THREE.DoubleSide,
            vertexShader: VERTEX,
            fragmentShader: FRAGMENT,
            uniforms: {
                map: {value: null},
                view: {value: new THREE.Vector2(1, 1)},
                offset: {value: new THREE.Vector2(0, 0)},
            },
            transparent: true,
            depthTest: false,
            depthWrite: false,
        });
        this.mesh = new THREE.Mesh(this.geometry, this.material);
        this.mesh.frustumCulled = false;
        this.mesh.renderOrder = 1e6;
        this.mesh.layers.set(layer);
        this.mesh.visible = false;
        scene.add(this.mesh);
    }

    /**
     * Opens a frame of a view `w` by `h` CSS pixels, drawn at `pixelRatio` device pixels to one; font pixels at
     * `scale`. An `unhurried` frame draws every line put, however long that takes.
     */
    begin(font: GameFont, w: number, h: number, pixelRatio: number, scale: number, unhurried = false): void {
        this.frameNo++;
        const rowH = font.lineBox * scale + 1;
        // New glyph sizes start every line afresh; an atlas full last frame grows, keeping what it holds.
        if (this.texture && (scale !== this.scale || rowH !== this.rowH)) {
            this.reset(SIDES[0], scale, rowH);
        } else if (this.full && this.side < SIDES[SIDES.length - 1]) {
            this.enlarge(SIDES[SIDES.indexOf(this.side) + 1]);
        }
        this.scale = scale;
        this.rowH = rowH;
        this.full = false;
        this.deferred.length = 0;
        this.drawUntil = unhurried ? Infinity : performance.now() + DRAW_BUDGET_MS;
        this.drewNew = false;
        this.count = 0;
        const filter = Number.isInteger(pixelRatio / scale) ? THREE.NearestFilter : THREE.LinearFilter;
        if (this.texture && this.texture.magFilter !== filter) {
            this.texture.magFilter = filter;
            this.texture.needsUpdate = true;
        }
        (this.material.uniforms.view.value as THREE.Vector2).set(w * pixelRatio, h * pixelRatio);
        this.pixelRatio = pixelRatio;
        this.shift(0, 0);
    }

    /** Moves every line put since {@link begin} by `dx`, `dy` CSS pixels, rounded to whole device pixels. */
    shift(dx: number, dy: number): void {
        const pr = this.pixelRatio;
        (this.material.uniforms.offset.value as THREE.Vector2).set(Math.round(dx * pr), Math.round(dy * pr));
    }

    private pixelRatio = 1;

    /**
     * Draws `line` with its top left at `x`, `y`; `key` names its text and starting colour, so a line drawn before is
     * drawn from the atlas. A line in a random colour is drawn anew each frame, under a key of its own. False when
     * there is no room for it this frame, or no time to draw it: then {@link drain} draws it later.
     */
    put(font: GameFont, key: string, line: OverheadLine, x: number, y: number): boolean {
        if (!this.texture) this.reset(SIDES[0], this.scale, this.rowH);
        let slot = this.slots.get(key);
        if (slot && line.random && slot.shown !== this.frameNo && this.drawDue()) this.draw(font, slot, line);
        if (!slot) {
            if (this.drewNew && !this.drawDue()) {
                this.deferred.push({font, key, line, x, y});
                return false;
            }
            const cls = WIDTHS.findIndex((w) => w >= line.width + 1);
            if (cls < 0) return false;
            const taken = this.take(cls, key);
            if (!taken) {
                this.full = true;
                return false;
            }
            slot = taken;
            this.draw(font, slot, line);
            this.drewNew = true;
        }
        slot.shown = this.frameNo;
        const i = this.count++;
        if (i * 4 + 4 > this.rect.length) this.grow();
        const pr = this.pixelRatio;
        const w = (line.width + 1) * this.scale;
        const h = font.lineBox * this.scale;
        const dw = (w * pr) / this.scale;
        const dh = (h * pr) / this.scale;
        this.rect[i * 4] = Math.round(x * pr);
        this.rect[i * 4 + 1] = Math.round(y * pr);
        this.rect[i * 4 + 2] = dw;
        this.rect[i * 4 + 3] = dh;
        const s = this.side;
        this.uv[i * 4] = slot.x / s;
        this.uv[i * 4 + 1] = slot.y / s;
        this.uv[i * 4 + 2] = (slot.x + w) / s;
        this.uv[i * 4 + 3] = (slot.y + h) / s;
        return true;
    }

    end(): void {
        this.geometry.instanceCount = this.count;
        this.mesh.visible = this.count > 0;
        for (const name of ["rect", "uvRect"]) {
            const a = this.geometry.getAttribute(name) as THREE.InstancedBufferAttribute | undefined;
            if (!a) continue;
            a.clearUpdateRanges();
            a.addUpdateRange(0, this.count * 4);
            a.needsUpdate = true;
        }
    }

    /** The GPU memory the atlas holds, bytes. */
    get bytes(): number {
        return this.side * this.side * 4;
    }

    dispose(scene: THREE.Scene): void {
        scene.remove(this.mesh);
        this.geometry.dispose();
        this.material.dispose();
        this.texture?.dispose();
        for (const s of this.scratch) s.tex?.dispose();
    }

    private create(side: number): THREE.DataTexture {
        const t = new THREE.DataTexture(null, side, side, THREE.RGBAFormat, THREE.UnsignedByteType);
        t.magFilter = this.texture?.magFilter ?? THREE.NearestFilter;
        t.minFilter = THREE.NearestFilter;
        t.generateMipmaps = false;
        t.needsUpdate = true;
        this.renderer.initTexture(t);
        this.material.uniforms.map.value = t;
        return t;
    }

    /** A side of `side`, its lines where they were, the rows from here on as wide as it. */
    private enlarge(side: number): void {
        const old = this.texture;
        if (!old) return;
        const t = this.create(side);
        this.renderer.copyTextureToTexture(old, t, null, this.at.set(0, 0));
        old.dispose();
        this.texture = t;
        this.side = side;
    }

    private reset(side: number, scale: number, rowH: number): void {
        const old = this.texture;
        this.texture = this.create(side);
        old?.dispose();
        this.side = side;
        this.scale = scale;
        this.rowH = rowH;
        this.rows = [];
        this.slots.clear();
        for (const l of this.free) l.length = 0;
        for (const l of this.used) l.length = 0;
        for (const s of this.scratch) {
            s.tex?.dispose();
            s.canvas = null;
            s.tex = null;
        }
    }

    /** A slot of width class `cls` for `key`: a free one, a new row's, else the one of that width shown longest ago. */
    private take(cls: number, key: string): Slot | null {
        let slot = this.free[cls].pop();
        if (!slot && (this.rows.length + 1) * this.rowH <= this.side) {
            const y = this.rows.length * this.rowH;
            this.rows.push(cls);
            const w = WIDTHS[cls] * this.scale + 1;
            for (let x = Math.floor(this.side / w - 1) * w; x >= 0; x -= w) {
                this.free[cls].push({x, y, cls, key: "", shown: 0});
            }
            slot = this.free[cls].pop();
        }
        if (slot) {
            this.used[cls].push(slot);
        } else {
            let oldest: Slot | null = null;
            for (const s of this.used[cls])
                if (s.shown < this.frameNo && (!oldest || s.shown < oldest.shown)) oldest = s;
            if (!oldest) return null;
            this.slots.delete(oldest.key);
            slot = oldest;
        }
        slot.key = key;
        this.slots.set(key, slot);
        return slot;
    }

    /** Whether lines put since {@link begin} still wait to be drawn. */
    get pending(): boolean {
        return this.deferred.length > 0;
    }

    /** Draws what lines put since {@link begin} it has time for, where they were put, and shows them. */
    drain(): void {
        if (this.deferred.length === 0) return;
        this.drawUntil = performance.now() + DRAW_BUDGET_MS;
        const waiting = this.deferred.splice(0);
        for (const d of waiting) {
            if (this.deferred.length > 0) this.deferred.push(d);
            else this.put(d.font, d.key, d.line, d.x, d.y);
        }
        this.end();
    }

    private drawDue(): boolean {
        return performance.now() < this.drawUntil;
    }

    private draw(font: GameFont, slot: Slot, line: OverheadLine): void {
        const s = this.scratch[slot.cls];
        if (!s.canvas || !s.tex) {
            s.canvas = document.createElement("canvas");
            s.canvas.width = WIDTHS[slot.cls] * this.scale;
            s.canvas.height = this.rowH - 1;
            s.tex = new THREE.CanvasTexture(s.canvas);
        }
        const g = context2d(s.canvas);
        g.clearRect(0, 0, s.canvas.width, s.canvas.height);
        font.drawLine(g, line, this.scale);
        this.at.set(slot.x, slot.y);
        if (this.texture) this.renderer.copyTextureToTexture(s.tex, this.texture, null, this.at);
    }

    private grow(): void {
        const n = Math.max(256, (this.rect.length / 4) * 2);
        const rect = new Float32Array(n * 4);
        const uv = new Float32Array(n * 4);
        rect.set(this.rect);
        uv.set(this.uv);
        this.rect = rect;
        this.uv = uv;
        const ra = new THREE.InstancedBufferAttribute(rect, 4);
        const ua = new THREE.InstancedBufferAttribute(uv, 4);
        ra.setUsage(THREE.DynamicDrawUsage);
        ua.setUsage(THREE.DynamicDrawUsage);
        this.geometry.setAttribute("rect", ra);
        this.geometry.setAttribute("uvRect", ua);
    }
}
