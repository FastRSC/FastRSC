import * as THREE from "three";
import type {OverlayContext, ViewerOverlay} from "./World3DOverlays";
import type {TagContent, TagPool} from "./World3DTags";
import {fetchOccluderField, fetchSpriteSheet, type OccluderField} from "./api";
import type {HiddenTiles} from "./hiddenTiles";
import {spriteCss} from "./spriteCss";
import {
    FOG_CLOUD_SIZE,
    FOG_MAX_LAYERS,
    fogClearings,
    fogCloud,
    fogLook,
    fogLookRevision,
    type FogClearing,
    type FogLook,
} from "./fog";

const FLOOR_HEIGHT = 944;
const FLOORS = 4;
const TILE_UNITS = 128;
/** Points marched along the view into the occluder field, per cloud fragment. */
const MARCH_STEPS = 4;
const viewDir = new THREE.Vector3();

/** Where the label floats over the middle's ground, in engine units. */
const LABEL_LIFT = 320;
/** The sheets' draw order, lowest first, all under the wilderness's level lines (9). */
const CLOUD_ORDER = 8.5;
/** The most clearings drawn at once; past it, the first ones. */
const MAX_CLEARINGS = 32;
/** How far past `tiles` the sheets reach, in tiles: room for half the widest outer fade. */
const OUTER_TILES = 8;
/** The sheets' mesh: a vertex every this many tiles. */
const STEP_TILES = 2;
/** The ground under the sheets, smoothed over this many vertices each way, so they roll over hills, not every bump. */
const SMOOTH_STEPS = 4;
/** Each sheet's drift, as an angle from the first sheet's (radians) and a share of the look's speed. */
const DRIFT_TURN = 0.9;
const DRIFT_SPEEDS = [1, 1.35, 0.8, 1.6, 1.1, 1.9];

const reducedMotion = (): boolean =>
    typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

/**
 * The `tiles` on the floor in view under low cloud ({@link fogLook}): up to {@link FOG_MAX_LAYERS} translucent sheets
 * of drifting billows over the ground smoothed, lit from above, drawn over the scene (`ctx.post`), each fading softly
 * into whatever it meets (the ground, trees, walls: the bake's occluder field, {@link fetchOccluderField}), and
 * thinning and parting over the view of the ground of each tile its data names (absolute tiles, {@link fogClearings}):
 * where the viewer's own characters stand. Labelled `title` under the client's PK skull at its middle, pinned there.
 */
export function wildernessBlankOverlay(
    title: string,
    tiles: HiddenTiles,
): ViewerOverlay<readonly {x: number; z: number}[] | null> {
    const middle = {x: (tiles.x0 + tiles.x1) / 2, z: (tiles.z0 + tiles.z1) / 2};
    let shared: Shared | null = null;
    let sheets: THREE.Mesh[] = [];
    let geometry: THREE.BufferGeometry | null = null;
    let tags: TagPool | null = null;
    let drawnFloor = Number.NaN;
    let drawnHeights = Number.NaN;
    let clearedFor = "";
    let lookFor = -1;
    // Each floor's occluder field as a texture, once in, and the floor whose field the sheets fade into.
    const fields = new Map<number, THREE.DataTexture | null>();
    let fadedFloor = Number.NaN;
    const start = performance.now();
    const at = new THREE.Vector3();
    // The client's PK skull over the word, once the sprite sheet is in; the word alone until then.
    let sheetAsked = false;
    const labelOf = (skullCss: string | null): TagContent => ({
        stamp: `${title}\n${skullCss ?? ""}`,
        build(div) {
            div.style.display = "flex";
            div.style.flexDirection = "column";
            div.style.alignItems = "center";
            if (skullCss) {
                const icon = document.createElement("div");
                icon.style.cssText = skullCss + "margin-bottom:.2em;";
                div.append(icon);
            }
            const word = document.createElement("div");
            word.textContent = title;
            word.style.cssText = "text-transform:uppercase;letter-spacing:.22em;";
            div.append(word);
        },
    });
    let label = labelOf(null);
    const placeLabel = (ctx: OverlayContext): void => {
        ctx.toWorld(middle.x, ctx.floor * FLOOR_HEIGHT + middle.z, at);
        at.y += LABEL_LIFT;
    };
    return {
        mount(ctx: OverlayContext) {
            drawnFloor = Number.NaN;
            drawnHeights = Number.NaN;
            clearedFor = "";
            lookFor = -1;
            fadedFloor = Number.NaN;
            for (let floor = 0; floor < FLOORS; floor++) {
                fetchOccluderField(floor).then(
                    (field) => {
                        if (shared) fields.set(floor, field && fieldTexture(field, shared));
                    },
                    () => undefined,
                );
            }
            const common = sharedUniforms(tiles);
            const g = new THREE.BufferGeometry();
            shared = common;
            geometry = g;
            sheets = Array.from({length: FOG_MAX_LAYERS}, (_, i) => {
                const m = new THREE.Mesh(g, sheetMaterial(common, i));
                m.renderOrder = CLOUD_ORDER + i * 0.01;
                m.frustumCulled = false;
                m.userData.noPick = true;
                ctx.post.add(m);
                return m;
            });
            tags = ctx.tags({
                css:
                    "font:700 22px system-ui,sans-serif;text-align:center;line-height:1.25;" +
                    "color:#dfe3ea;text-shadow:0 1px 3px rgba(0,0,0,.9);",
                anchor: "centre",
            });
        },
        frame(ctx: OverlayContext, sight) {
            if (!shared || !geometry || !tags) return;
            if (ctx.floor !== drawnFloor || ctx.heightsRev !== drawnHeights) {
                drawnFloor = ctx.floor;
                drawnHeights = ctx.heightsRev;
                const next = deck(ctx, tiles);
                for (const m of sheets) m.geometry = next;
                geometry.dispose();
                geometry = next;
            }
            const field = fields.get(ctx.floor);
            if (field !== undefined && ctx.floor !== fadedFloor) {
                fadedFloor = ctx.floor;
                shared.uOccluder.value = field;
                shared.uHasOccluder.value = field ? 1 : 0;
            }
            const look = fogLook();
            if (fogLookRevision() !== lookFor) {
                lookFor = fogLookRevision();
                setLook(shared, sheets, look);
            }
            // Off screen, the deck is not drawn, and the frame needs no depth.
            const layers = Math.max(1, Math.min(FOG_MAX_LAYERS, Math.round(look.layers)));
            if (!geometry.boundingBox) geometry.computeBoundingBox();
            const box = geometry.boundingBox;
            const inView = box != null && inFrustum(ctx.camera, box, look.baseHeight + (layers - 1) * look.layerGap);
            sheets.forEach((m, i) => {
                m.visible = inView && i < layers;
            });
            const clearings = fogClearings(sight ?? [], ctx.floor).slice(0, MAX_CLEARINGS);
            const key = clearings.map((c) => `${c.x0},${c.z0}`).join(";");
            if (key !== clearedFor) {
                clearedFor = key;
                setClearings(shared, clearings);
            }
            const seconds = reducedMotion() ? 0 : (performance.now() - start) / 1000;
            sheets.forEach((m, i) => {
                const u = (m.material as THREE.ShaderMaterial).uniforms;
                const angle = 0.7 + i * DRIFT_TURN;
                const tilesMoved = seconds * look.drift * DRIFT_SPEEDS[i % DRIFT_SPEEDS.length];
                const scale = look.scale * (1 + 0.31 * i);
                // Kept within one repeat, so the offset never grows past a float's precision.
                (u.uDrift.value as THREE.Vector2).set(
                    fract((Math.cos(angle) * tilesMoved) / scale),
                    fract((Math.sin(angle) * tilesMoved) / scale),
                );
            });
            // The view's direction, a unit of it as tiles across and units up, for the march into the field.
            ctx.camera.getWorldDirection(viewDir);
            (shared.uView.value as THREE.Vector3).set(-viewDir.x / TILE_UNITS, viewDir.y, viewDir.z / TILE_UNITS);
            tags.begin(ctx.view, ctx.camera);
            if (!sheetAsked) {
                sheetAsked = true;
                fetchSpriteSheet().then(
                    (sheet) => {
                        label = labelOf(spriteCss(sheet, "skull", 1.6));
                    },
                    () => {
                        sheetAsked = false;
                    },
                );
            }
            placeLabel(ctx);
            tags.put("wilderness", at, label);
            tags.end();
        },
        dispose() {
            for (const tex of fields.values()) tex?.dispose();
            fields.clear();
            geometry?.dispose();
            (shared?.uCloudMap.value as THREE.Texture | undefined)?.dispose();
            for (const m of sheets) (m.material as THREE.Material).dispose();
            sheets = [];
            geometry = null;
            shared = null;
            tags = null;
        },
    };
}

const fract = (v: number): number => v - Math.floor(v);

const frustum = new THREE.Frustum();
const projScreen = new THREE.Matrix4();
const lifted = new THREE.Box3();

/** Whether `box`, raised by up to `lift` units, is in `camera`'s view. */
function inFrustum(camera: THREE.Camera, box: THREE.Box3, lift: number): boolean {
    camera.updateMatrixWorld();
    projScreen.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
    frustum.setFromProjectionMatrix(projScreen);
    lifted.copy(box);
    lifted.max.y += lift;
    return frustum.intersectsBox(lifted);
}

/** The uniforms every sheet shares, one object each, so a change reaches them all. */
type Shared = Record<
    | "uColor"
    | "uDensity"
    | "uCoverage"
    | "uSoftness"
    | "uLight"
    | "uShadow"
    | "uCloudMap"
    | "uBounds"
    | "uEdge"
    | "uClear"
    | "uClearCount"
    | "uPart"
    | "uPartSoft"
    | "uOccluder"
    | "uHasOccluder"
    | "uOccluderAt"
    | "uOccluderRes"
    | "uView"
    | "uDepthSoft",
    THREE.IUniform
>;

function sharedUniforms(tiles: HiddenTiles): Shared {
    return {
        uColor: {value: new THREE.Color()},
        uDensity: {value: 0},
        uCoverage: {value: 0},
        uSoftness: {value: 0.2},
        uLight: {value: 0},
        uShadow: {value: 0},
        uCloudMap: {value: cloudTexture()},
        uBounds: {value: new THREE.Vector4(tiles.x0 - 0.5, tiles.z0 - 0.5, tiles.x1 + 0.5, tiles.z1 + 0.5)},
        uEdge: {value: 1},
        uClear: {value: Array.from({length: MAX_CLEARINGS}, () => new THREE.Vector4(0, 0, -1, -1))},
        uClearCount: {value: 0},
        uPart: {value: 0},
        uPartSoft: {value: 1},
        uOccluder: {value: null},
        uHasOccluder: {value: 0},
        uOccluderAt: {value: new THREE.Vector4(0, 0, 1, 1)},
        uOccluderRes: {value: 1},
        uView: {value: new THREE.Vector3(0, -1, 0)},
        uDepthSoft: {value: 1},
    };
}

function setLook(shared: Shared, sheets: THREE.Mesh[], look: FogLook): void {
    (shared.uColor.value as THREE.Color).set(look.color).convertSRGBToLinear();
    shared.uDensity.value = look.density;
    shared.uCoverage.value = look.coverage;
    shared.uSoftness.value = Math.max(0.01, look.softness);
    shared.uLight.value = look.light;
    shared.uShadow.value = look.shadow;
    shared.uEdge.value = Math.min(look.edgeTiles, 2 * OUTER_TILES);
    shared.uPart.value = look.partTiles;
    shared.uPartSoft.value = Math.max(0.5, look.partSoftTiles);
    shared.uDepthSoft.value = Math.max(1, look.depthSoft);
    const layers = Math.max(1, Math.min(FOG_MAX_LAYERS, Math.round(look.layers)));
    sheets.forEach((m, i) => {
        const u = (m.material as THREE.ShaderMaterial).uniforms;
        u.uLift.value = look.baseHeight + i * look.layerGap;
        u.uLayer.value = layers > 1 ? i / (layers - 1) : 1;
        u.uScale.value = look.scale * (1 + 0.31 * i);
    });
}

function setClearings(shared: Shared, clearings: readonly FogClearing[]): void {
    const boxes = shared.uClear.value as THREE.Vector4[];
    boxes.forEach((b, i) => {
        const c = clearings.at(i);
        if (c) b.set(c.x0, c.z0, c.x1, c.z1);
        else b.set(0, 0, -1, -1);
    });
    shared.uClearCount.value = Math.min(MAX_CLEARINGS, clearings.length);
}

/** {@link fogCloud} as a texture that repeats, sampled smoothly. */
function cloudTexture(): THREE.DataTexture {
    const texels = fogCloud();
    const rgba = new Uint8Array(texels.length * 4);
    texels.forEach((v, i) => rgba.fill(v, i * 4, i * 4 + 4));
    const tex = new THREE.DataTexture(rgba, FOG_CLOUD_SIZE, FOG_CLOUD_SIZE, THREE.RGBAFormat);
    tex.wrapS = THREE.RepeatWrapping;
    tex.wrapT = THREE.RepeatWrapping;
    tex.magFilter = THREE.LinearFilter;
    tex.minFilter = THREE.LinearFilter;
    tex.needsUpdate = true;
    return tex;
}

/**
 * Sheet `index`'s look, per fragment by its floor-local tile:
 *
 * - its billows: two scales of the clouds ({@link fogCloud}), drifted by `uDrift`, cut at `1 - coverage` with a soft
 *   edge `softness` wide; thinner and then parted near the clearings, the edge ragged by the billows themselves;
 * - lit: brighter where the billow falls away toward the light and on the higher sheets, darker in the lower ones'
 *   bellies;
 * - faded across the outer edge, and into what it meets, the ground or anything standing on it (the occluder field),
 *   over `depthSoft` units on along the view.
 */
function sheetMaterial(shared: Shared, index: number): THREE.ShaderMaterial {
    return new THREE.ShaderMaterial({
        uniforms: {
            ...shared,
            uLift: {value: 0},
            uLayer: {value: 0},
            uScale: {value: 48},
            uSeed: {value: new THREE.Vector2(0.137 * index, 0.291 * index)},
            uDrift: {value: new THREE.Vector2()},
        },
        vertexShader: `
            attribute vec2 tile;
            uniform float uLift;
            varying vec2 vTile;
            varying float vHeight;
            void main() {
                vTile = tile;
                vHeight = position.y + uLift;
                gl_Position = projectionMatrix * modelViewMatrix * vec4(position + vec3(0.0, uLift, 0.0), 1.0);
            }`,
        fragmentShader: `
            uniform vec3 uColor;
            uniform float uDensity;
            uniform float uCoverage;
            uniform float uSoftness;
            uniform float uLight;
            uniform float uShadow;
            uniform sampler2D uCloudMap;
            uniform vec4 uBounds;
            uniform float uEdge;
            uniform vec4 uClear[${MAX_CLEARINGS}];
            uniform int uClearCount;
            uniform float uPart;
            uniform float uPartSoft;
            uniform sampler2D uOccluder;
            uniform float uHasOccluder;
            uniform vec4 uOccluderAt;
            uniform float uOccluderRes;
            uniform vec3 uView;
            uniform float uDepthSoft;
            uniform float uLayer;
            uniform float uScale;
            uniform vec2 uSeed;
            uniform vec2 uDrift;
            varying vec2 vTile;
            varying float vHeight;
            // How far inside what is drawn the point at tile t, height y lies: under the ground, or between the lowest
            // and highest of what stands there; less than 0 out in the open.
            float inside(vec2 t, float y) {
                vec3 o = texture2D(uOccluder, ((t - uOccluderAt.xy) * uOccluderRes + 0.5) * uOccluderAt.zw).rgb;
                return max(o.r - y, min(y - o.g, o.b - y));
            }
            float billow(vec2 t) {
                vec2 p = t / uScale + uSeed + uDrift;
                float a = texture2D(uCloudMap, p).r;
                float b = texture2D(uCloudMap, p * 2.37 + vec2(0.31, 0.17) - uDrift * 1.7).r;
                return a * 0.68 + b * 0.32;
            }
            float outside(vec2 p, vec4 b) {
                vec2 d = max(vec2(b.x, b.y) - p, p - vec2(b.z, b.w));
                return length(max(d, 0.0));
            }
            void main() {
                float inner = min(min(vTile.x - uBounds.x, uBounds.z - vTile.x), min(vTile.y - uBounds.y, uBounds.w - vTile.y));
                float edge = smoothstep(-0.5 * uEdge, 0.5 * uEdge, inner);
                if (edge <= 0.0) discard;
                float n = billow(vTile);
                float away = 1e4;
                for (int i = 0; i < ${MAX_CLEARINGS}; i++) {
                    if (i >= uClearCount) break;
                    away = min(away, outside(vTile, uClear[i]));
                }
                // Toward a clearing the deck thins, then parts: less of the sky covered, then none, its edge ragged.
                float part = smoothstep(uPart, uPart + uPartSoft, away + (n - 0.5) * 0.6 * uPartSoft);
                float cut = 1.0 - uCoverage * part;
                float d = smoothstep(cut - uSoftness, cut + uSoftness, n) * part;
                // Lit from above and to one side: a billow falling away toward the light faces it.
                float toward = billow(vTile + vec2(1.6, -1.6));
                float lit = clamp(0.5 + (n - toward) * 5.0, 0.0, 1.0);
                float shade = mix(-uShadow, uLight, clamp(0.55 * lit + 0.65 * uLayer - 0.1, 0.0, 1.0));
                vec3 col = uColor * (1.0 + shade);
                float a = d * uDensity * edge;
                if (uHasOccluder > 0.5) {
                    // How far on along the view what is drawn is met, as the scene's depth behind the cloud would be:
                    // between the marched points either side of it; 0 for a cloud inside it.
                    float met = 0.0;
                    float was = inside(vTile, vHeight);
                    if (was < 0.0) {
                        met = uDepthSoft;
                        for (int k = 1; k <= ${MARCH_STEPS}; k++) {
                            float t = uDepthSoft * float(k) / ${MARCH_STEPS}.0;
                            float now = inside(vTile + uView.xz * t, vHeight + uView.y * t);
                            if (now >= 0.0) {
                                met = t - uDepthSoft / ${MARCH_STEPS}.0 * now / (now - was);
                                break;
                            }
                            was = now;
                        }
                    }
                    a *= smoothstep(0.0, uDepthSoft, met);
                }
                if (a <= 0.004) discard;
                gl_FragColor = vec4(col, a);
                #include <colorspace_fragment>
            }`,
        transparent: true,
        depthWrite: false,
        depthTest: true,
        // Seen from above or, at a low pitch, from under a higher sheet's edge.
        side: THREE.DoubleSide,
    });
}

/**
 * The sheets' mesh: the hidden tiles and {@link OUTER_TILES} about them, a vertex every {@link STEP_TILES} tiles at the
 * ground's height there smoothed, each carrying its floor-local tile for the shader; a sheet lifts it by its height.
 */
function deck(ctx: OverlayContext, tiles: HiddenTiles): THREE.BufferGeometry {
    const x0 = Math.max(0, tiles.x0 - OUTER_TILES);
    const z0 = Math.max(0, tiles.z0 - OUTER_TILES);
    const x1 = tiles.x1 + OUTER_TILES;
    const z1 = Math.min(FLOOR_HEIGHT - 1, tiles.z1 + OUTER_TILES);
    const cols = Math.ceil((x1 - x0) / STEP_TILES) + 1;
    const rows = Math.ceil((z1 - z0) / STEP_TILES) + 1;
    const base = ctx.floor * FLOOR_HEIGHT;
    const p = new THREE.Vector3();
    const ground = new Float32Array(cols * rows);
    const xs = new Float32Array(cols);
    const zs = new Float32Array(rows);
    for (let j = 0; j < rows; j++) {
        for (let i = 0; i < cols; i++) {
            const x = Math.min(x1, x0 + i * STEP_TILES);
            const z = Math.min(z1, z0 + j * STEP_TILES);
            ctx.toWorld(x, base + z, p);
            ground[j * cols + i] = p.y;
            xs[i] = p.x;
            zs[j] = p.z;
        }
    }
    const smooth = blur(blur(ground, cols, rows, 1, cols), rows, cols, cols, 1);
    const pos = new Float32Array(cols * rows * 3);
    const at = new Float32Array(cols * rows * 2);
    for (let j = 0; j < rows; j++) {
        for (let i = 0; i < cols; i++) {
            const k = j * cols + i;
            pos.set([xs[i], smooth[k], zs[j]], k * 3);
            at.set([Math.min(x1, x0 + i * STEP_TILES), Math.min(z1, z0 + j * STEP_TILES)], k * 2);
        }
    }
    const idx = new Uint32Array((cols - 1) * (rows - 1) * 6);
    let o = 0;
    for (let j = 0; j + 1 < rows; j++) {
        for (let i = 0; i + 1 < cols; i++) {
            const a = j * cols + i;
            idx.set([a, a + cols, a + 1, a + 1, a + cols, a + cols + 1], o);
            o += 6;
        }
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
    g.setAttribute("tile", new THREE.BufferAttribute(at, 2));
    g.setIndex(new THREE.BufferAttribute(idx, 1));
    g.computeBoundingSphere();
    return g;
}

/** A box blur of {@link SMOOTH_STEPS} each way along one axis of a grid: `lines` of `length`, strided as given. */
function blur(src: Float32Array, length: number, lines: number, step: number, lineStep: number): Float32Array {
    const out = new Float32Array(src.length);
    for (let l = 0; l < lines; l++) {
        for (let i = 0; i < length; i++) {
            let sum = 0;
            let n = 0;
            for (let k = Math.max(0, i - SMOOTH_STEPS); k <= Math.min(length - 1, i + SMOOTH_STEPS); k++) {
                sum += src[l * lineStep + k * step];
                n++;
            }
            out[l * lineStep + i * step] = sum / n;
        }
    }
    return out;
}

/**
 * `field` as a texture sampled between texels, its ground, lowest and highest in red, green and blue, which the shared
 * uniforms then place: texel `(i, j)` at tile `x0 + i / res`, floor row `z0 + j / res`.
 */
function fieldTexture(field: OccluderField, shared: Shared): THREE.DataTexture {
    const texels = field.width * field.height;
    const rgba = new Float32Array(texels * 4);
    for (let i = 0; i < texels; i++) {
        rgba[i * 4] = field.heights[i];
        rgba[i * 4 + 1] = field.heights[texels + i];
        rgba[i * 4 + 2] = field.heights[2 * texels + i];
    }
    const tex = new THREE.DataTexture(rgba, field.width, field.height, THREE.RGBAFormat, THREE.FloatType);
    // Half floats filter between texels on every WebGL2 device; whole units are kept up to 2048, past any top.
    tex.internalFormat = "RGBA16F";
    tex.magFilter = THREE.LinearFilter;
    tex.minFilter = THREE.LinearFilter;
    tex.wrapS = THREE.ClampToEdgeWrapping;
    tex.wrapT = THREE.ClampToEdgeWrapping;
    tex.needsUpdate = true;
    (shared.uOccluderAt.value as THREE.Vector4).set(field.x0, field.z0, 1 / field.width, 1 / field.height);
    shared.uOccluderRes.value = field.res;
    return tex;
}
