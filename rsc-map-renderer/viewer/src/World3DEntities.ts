import * as THREE from "three";
import {freezeTransform} from "./staticTransform";
import {uploadPrefix} from "./bufferUpload";
import type {GameFont, OverheadText} from "./World3DChatFont";
import {OverheadAtlas} from "./World3DOverheadAtlas";
import {stackOverheads} from "./overheadStack";
import {respawnSuffix} from "./respawnLabel";
import {RSC_OVERHEAD_COLOR} from "./rscMarkup";
import {fetchSpriteSheet, type SpriteSheet} from "./api";
import {hitsShare, OVERHEAD_MS, shownUntil} from "./overheadTiming";
import type {InView} from "./viewCull";

export type EntityKind = "bot" | "npc" | "player";

/**
 * One bot, NPC or player for the entity layer, at a floor-local tile (fractions allowed). The event
 * fields (`dmg`, `msg`, `bubble`) show once per server tick stamped beside them; the ring and tag
 * fields mean what they mean on MapEntity.
 */
export interface Entity3D {
    key: string;
    kind: EntityKind;
    x: number;
    z: number;
    name?: string | null;
    selected?: boolean;
    inCombat?: boolean;
    npcId?: number;
    appearance?: string | null;
    combatLvl?: number | null;
    skulled?: boolean;
    /** The shop this NPC keeps; its nameplate gets a clickable shop glyph carrying it as `data-shop-id`. */
    shopId?: string;
    /** The server's facing, 0-7, or 8 and 9 for the combat stances. */
    dir?: number | null;
    hp?: number | null;
    maxHp?: number | null;
    dmg?: number | null;
    dmgTick?: number | null;
    msg?: string | null;
    msgTick?: number | null;
    bubble?: number | null;
    bubbleTick?: number | null;
    sleeping?: boolean | null;
    /** A jump counter: when it changes the entity is placed, not glided. */
    snapSeq?: number;
    ringColor?: number;
    ringColorFirst?: boolean;
    tagColor?: number;
    tagAlways?: boolean;
    /** Its view of the world is drawn round it ({@link SightLayer}), as a live bot's is. */
    sees?: boolean;
    tagOutline?: number;
    tagStrong?: boolean;
    /** A bot no longer live, at the tile it was last seen on: grey ring and plate. */
    offline?: boolean;
    /** A spawn whose NPC is dead: no ring, a faint plate with the respawn countdown. */
    ghost?: boolean;
    /**
     * The respawn window in ticks from now, `respawnTicksMin` to `respawnTicks` (0 overdue);
     * `respawnAssumed` when nobody saw the death, `respawnCheckedAgo` ticks since the spawn was last seen.
     */
    respawnTicks?: number | null;
    respawnTicksMin?: number | null;
    respawnAssumed?: boolean | null;
    respawnCheckedAgo?: number | null;
}

const COLORS: Record<EntityKind, THREE.Color> = {
    bot: new THREE.Color(0x49a6ff),
    npc: new THREE.Color(0xff6a4d),
    player: new THREE.Color(0xffb1e0),
};
const SELECTED = new THREE.Color(0xffffff);
const OFFLINE = new THREE.Color(0x6b7280);
const COMBAT = new THREE.Color(0xff2222);
const HOVERED = new THREE.Color(0xffe45c);
const RING_COLOURS = new Map<number, THREE.Color>();
function ringColour(hex: number): THREE.Color {
    let c = RING_COLOURS.get(hex);
    if (!c) RING_COLOURS.set(hex, (c = new THREE.Color(hex)));
    return c;
}

const RADIUS: Record<EntityKind, number> = {
    bot: 0.62,
    npc: 0.45,
    player: 0.52,
};

// Rings drawn at most; more are skipped.
const CAP = 6144;
// A ring's band, in its own units before the per-kind RADIUS scales it.
const RING_INNER = 46;
const RING_OUTER = 62;

/**
 * Patches a ring material to draw its flat quad as the band, with each pixel covered by as much of the band as its
 * footprint holds, so a band thinner than a pixel, or a ring smaller than one, shows faint and steady rather than
 * flickering on the pixels it happens to cross. The quad reaches `pad.value` world units past the band.
 */
function bandCoverage<M extends THREE.Material>(material: M, pad: {value: number}): M {
    material.onBeforeCompile = (shader) => {
        shader.uniforms.uRingPad = pad;
        shader.vertexShader =
            "uniform float uRingPad;\nvarying vec2 vRing;\n" +
            shader.vertexShader.replace(
                "#include <begin_vertex>",
                `#include <begin_vertex>
                vRing = transformed.xz * (${RING_OUTER}.0 + uRingPad / length(instanceMatrix[0].xyz));
                transformed.xz = vRing;`,
            );
        shader.fragmentShader =
            "varying vec2 vRing;\n" +
            shader.fragmentShader.replace(
                "#include <color_fragment>",
                `#include <color_fragment>
                float ringD = length(vRing);
                float ringW = max(fwidth(ringD), 1e-3);
                float ringCover = max(0.0, min(ringD + 0.5 * ringW, ${RING_OUTER}.0) - max(ringD - 0.5 * ringW, ${RING_INNER}.0));
                ringCover = min(1.0, ringCover / ringW);
                if (ringCover <= 0.0) discard;
                diffuseColor.a *= ringCover;`,
            );
    };
    material.customProgramCacheKey = () => "ringBand";
    return material;
}

// The server's tick: how long one step's movement is drawn over by default.
const LERP_MS = 640;
const {splat: SPLAT_MS, chat: CHAT_MS, bubble: BUBBLE_MS, healthBar: BAR_MS} = OVERHEAD_MS;

// View heights in tiles under which nameplates show: bots first while zooming in, then players, then NPCs.
const BOT_PLATE_ZOOM = 250;
/** The bands' z-indices among the view's other tags: under every tag, at a bot's plate, and over the chips. */
const BAND_LOW = 800000;
const BAND_PLATES = 900000;
const BAND_TOP = 990000;
const PLAYER_PLATE_ZOOM = 120;
const NPC_PLATE_ZOOM = 60;

// The item whose sprite marks a sleeping bot's nameplate.
const SLEEPING_BAG_ITEM = 1263;

const _feet = new THREE.Vector3();
const _normal = new THREE.Vector3();

type Cached = HTMLElement & {__lastWritten?: Record<string, string>};

// Positions through transform, which is not a layout input, unlike left and top.
function place(el: HTMLElement, x: number, y: number, centre?: string) {
    setStyle(el, "transform", centre ? `translate(${x}px,${y}px) ${centre}` : `translate(${x}px,${y}px)`);
}

function setStyle(
    el: HTMLElement,
    prop: "outline" | "zIndex" | "color" | "background" | "display" | "transform" | "font" | "padding" | "width",
    value: string,
) {
    const c = el as Cached;
    const seen = c.__lastWritten ?? (c.__lastWritten = {});
    const key = "s:" + prop;
    if (seen[key] === value) return;
    seen[key] = value;
    el.style[prop] = value;
}

/** One tracked entity as {@link EntityLayer.snapshot} gives it: where it stands now and how it moves. */
export interface EntitySnapshot {
    key: string;
    npcId?: number;
    appearance?: string | null;
    dir?: number | null;
    ghost?: boolean;
    offline?: boolean;
    x: number;
    z: number;
    moving: boolean;
    dx: number;
    dz: number;
}

interface Tracked extends Entity3D {
    fromX: number;
    fromZ: number;
    toX: number;
    toZ: number;
    t0: number;
    curX: number;
    curZ: number;
    /** Where it stands and how its ring tilts, for the ground of {@link EntityLayer.groundRev} at `curX`, `curZ`. */
    ground?: {x: number; z: number; rev: number; at: THREE.Vector3; tilt: THREE.Quaternion; tilted: boolean};
}

/**
 * Live entities as ground rings, glided between the tiles they arrive at, plus their DOM nameplates,
 * health bars, hit splats and overhead chat, placed as the client places them. Rings draw again
 * faintly where something hides them.
 */
export class EntityLayer {
    /** How long one step's movement is drawn over, in milliseconds: the host's tick. */
    lerpMs = LERP_MS;
    /** The ground's version: {@link frame}'s heights and normals hold until it changes or an entity moves. */
    groundRev = 0;
    /** Set, a move of more than this many tiles along either axis in one update is placed, not glided. */
    stepTiles: number | null = null;
    private readonly rings: THREE.InstancedMesh;
    private readonly ghosts: THREE.InstancedMesh;
    // World units the ring quads reach past their band: a pixel and a half, set each frame.
    private readonly ringPad = {value: 0};
    private readonly tracked = new Map<string, Tracked>();
    private readonly plates = new Map<string, HTMLDivElement>();
    // The plates a frame placed, kept between frames rather than made anew.
    private readonly platesUsed = new Set<string>();
    private readonly bars = new Map<string, HTMLDivElement>();
    private readonly splatDivs = new Map<string, HTMLDivElement>();
    private readonly skullDivs = new Map<string, HTMLDivElement>();
    private readonly splats = new Map<string, {dmg: number; until: number; seq: number}>();
    private splatSeq = 0;
    private readonly splatSeen = new Map<string, number>();
    private readonly barUntil = new Map<string, number>();
    private readonly barSeen = new Map<string, number>();
    private readonly bubbles = new Map<
        string,
        {
            msg: string;
            until: number;
            /** Its lines, laid out the first time it shows. */
            text: OverheadText | null;
        }
    >();
    private readonly bubbleSeen = new Map<string, number>();
    private readonly actionBubbles = new Map<string, {id: number; until: number}>();
    private readonly actionBubbleSeen = new Map<string, number>();
    private overheads: OverheadAtlas | null = null;
    private renderer: THREE.WebGLRenderer | null = null;
    private readonly scene: THREE.Scene;
    /**
     * The overlays' stacking bands, each moved as a whole by {@link pan}: hits bars and splats under every tag, plates
     * among the tags, and plates tagged or hovered over the chips.
     */
    private readonly bands: {low: HTMLDivElement; plates: HTMLDivElement; top: HTMLDivElement};
    hoverKey: string | null = null;
    selectedEntityKey: string | null = null;
    private readonly ringColors = new THREE.InstancedBufferAttribute(new Float32Array(CAP * 3), 3);
    /**
     * Counts the updates and resets, and the changes to what the overlays show: what was drawn before a change may be
     * stale.
     */
    revision = 0;
    private readonly shows = {
        chatFont: null as GameFont | null,
        showPlates: true,
        plateFor: null as ((e: {kind: string; name?: string | null}) => boolean) | null,
        plainPlates: false,
        barsAfterHits: false,
    };

    private show<K extends keyof typeof this.shows>(key: K, value: (typeof this.shows)[K]): void {
        if (this.shows[key] === value) return;
        this.shows[key] = value;
        this.revision++;
    }

    /** The font overhead chat is drawn in; none until it has loaded. */
    get chatFont(): GameFont | null {
        return this.shows.chatFont;
    }
    set chatFont(v: GameFont | null) {
        this.show("chatFont", v);
    }
    get showPlates(): boolean {
        return this.shows.showPlates;
    }
    set showPlates(v: boolean) {
        this.show("showPlates", v);
    }
    /** Which entities get a nameplate while plates show; null for every one. */
    get plateFor(): ((e: {kind: string; name?: string | null}) => boolean) | null {
        return this.shows.plateFor;
    }
    set plateFor(v: ((e: {kind: string; name?: string | null}) => boolean) | null) {
        this.show("plateFor", v);
    }
    /** Plates without ids: an NPC's its name alone, a player without a name "Player". */
    get plainPlates(): boolean {
        return this.shows.plainPlates;
    }
    set plainPlates(v: boolean) {
        this.show("plainPlates", v);
    }
    /**
     * Hits bars as the client draws them, for {@link OVERHEAD_MS.healthBar} after each hit (`dmgTick`) alone; else
     * whenever a mob is hurt or fighting.
     */
    get barsAfterHits(): boolean {
        return this.shows.barsAfterHits;
    }
    set barsAfterHits(v: boolean) {
        this.show("barsAfterHits", v);
    }
    /** NPC sprite size in engine units, so overlays sit at each sprite's own top and middle. */
    npcDims: ((npcId: number) => {w: number; h: number} | null) | null = null;
    /** An item's frame in the item atlas, for a nameplate icon; `src` must be the atlas's stamped URL. */
    itemFrame:
        | ((
              itemId: number,
          ) => {x: number; y: number; w: number; h: number; atlasW: number; atlasH: number; src: string} | null)
        | null = null;

    // The damage bubbles' sheet, asked for at the first bubble (and again 5 s after a failure): until it is in, a
    // bubble is its number alone.
    private spriteSheet: SpriteSheet | null = null;
    private sheetAskAt = 0;

    private askSheet(): void {
        const now = performance.now();
        if (this.spriteSheet || now < this.sheetAskAt) return;
        this.sheetAskAt = Infinity;
        fetchSpriteSheet().then(
            (sheet) => {
                this.spriteSheet = sheet;
            },
            () => {
                this.sheetAskAt = performance.now() + 5000;
            },
        );
    }

    constructor(scene: THREE.Scene, plateHost: HTMLElement) {
        this.scene = scene;
        const band = (z: number) => {
            const div = document.createElement("div");
            div.style.cssText = `position:absolute;left:0;top:0;pointer-events:none;will-change:transform;z-index:${z};`;
            plateHost.appendChild(div);
            return div;
        };
        this.bands = {low: band(BAND_LOW), plates: band(BAND_PLATES), top: band(BAND_TOP)};
        const geo = new THREE.PlaneGeometry(2, 2);
        geo.rotateX(-Math.PI / 2);

        const solid = bandCoverage(
            new THREE.MeshBasicMaterial({
                transparent: true,
                opacity: 0.95,
                polygonOffset: true,
                polygonOffsetFactor: -2,
                polygonOffsetUnits: -2,
                depthWrite: false,
            }),
            this.ringPad,
        );
        this.rings = new THREE.InstancedMesh(geo, solid, CAP);
        this.rings.renderOrder = 10;

        const ghost = bandCoverage(
            new THREE.MeshBasicMaterial({
                transparent: true,
                opacity: 0.33,
                // depthWrite, so rings stacked on one tile do not build up into an opaque ring through walls.
                depthFunc: THREE.GreaterDepth,
                depthWrite: true,
            }),
            this.ringPad,
        );
        this.ghosts = new THREE.InstancedMesh(geo, ghost, CAP);
        this.ghosts.renderOrder = 11;

        // The ghosts draw the rings' instances: one buffer of each, uploaded once.
        this.rings.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
        this.ringColors.setUsage(THREE.DynamicDrawUsage);
        this.rings.instanceColor = this.ringColors;
        this.ghosts.instanceMatrix = this.rings.instanceMatrix;
        this.ghosts.instanceColor = this.ringColors;
        for (const m of [this.rings, this.ghosts]) {
            m.count = 0;
            m.frustumCulled = false;
            m.userData.noPick = true;
            scene.add(freezeTransform(m));
        }
    }

    /**
     * Replaces the entity set. `snap` places every entity at once instead of gliding, for a jump in time.
     * A hit splat lasts 1 s, chat 3 s and an action bubble 3 s from its last emit, as in the client. `ageMs` gives
     * how long ago a tick was, where it is known: what a line, bubble or splat has left of its time is counted from
     * its tick, so one from before the world was first seen, as a seed carries, shows only while it would still.
     *
     * @see https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/PacketHandler.java#L2614 PacketHandler.drawNearbyPlayers
     */
    update(list: Entity3D[], now: number, snap = false, ageMs?: (tick: number) => number) {
        this.revision++;
        const seen = new Set<string>();
        const until = (tick: number, ms: number) => shownUntil(now, tick, ms, ageMs);
        for (const e of list) {
            seen.add(e.key);
            if (e.dmg != null && e.dmgTick != null && this.splatSeen.get(e.key) !== e.dmgTick) {
                this.splatSeen.set(e.key, e.dmgTick);
                const end = until(e.dmgTick, SPLAT_MS);
                if (end != null) this.splats.set(e.key, {dmg: e.dmg, until: end, seq: this.splatSeq++});
            }
            if (e.dmgTick != null && this.barSeen.get(e.key) !== e.dmgTick) {
                this.barSeen.set(e.key, e.dmgTick);
                const end = until(e.dmgTick, BAR_MS);
                if (end != null) this.barUntil.set(e.key, end);
            }
            let msgEnd: number | null = null;
            if (e.msg != null && e.msgTick != null && this.bubbleSeen.get(e.key) !== e.msgTick) {
                this.bubbleSeen.set(e.key, e.msgTick);
                msgEnd = until(e.msgTick, CHAT_MS);
            }
            if (e.msg != null && msgEnd != null) {
                this.bubbles.set(e.key, {
                    msg: e.msg,
                    until: msgEnd,
                    text: null,
                });
            }
            if (e.bubble != null && e.bubbleTick != null && this.actionBubbleSeen.get(e.key) !== e.bubbleTick) {
                this.actionBubbleSeen.set(e.key, e.bubbleTick);
                const end = until(e.bubbleTick, BUBBLE_MS);
                if (end != null) this.actionBubbles.set(e.key, {id: e.bubble, until: end});
            }
            const t = this.tracked.get(e.key);
            if (!t) {
                this.tracked.set(e.key, {
                    ...e,
                    fromX: e.x,
                    fromZ: e.z,
                    toX: e.x,
                    toZ: e.z,
                    curX: e.x,
                    curZ: e.z,
                    t0: now,
                });
            } else {
                if (snap || e.snapSeq !== t.snapSeq) {
                    t.fromX = t.toX = t.curX = e.x;
                    t.fromZ = t.toZ = t.curZ = e.z;
                    t.t0 = now - this.lerpMs;
                    // A change between ghost and live, or online and offline, is a change of representation, not movement.
                } else if ((t.ghost ?? false) !== (e.ghost ?? false) || (t.offline ?? false) !== (e.offline ?? false)) {
                    t.fromX = t.toX = t.curX = e.x;
                    t.fromZ = t.toZ = t.curZ = e.z;
                    t.t0 = now - this.lerpMs;
                } else if (
                    this.stepTiles != null &&
                    (Math.abs(e.x - t.toX) > this.stepTiles || Math.abs(e.z - t.toZ) > this.stepTiles)
                ) {
                    t.fromX = t.toX = t.curX = e.x;
                    t.fromZ = t.toZ = t.curZ = e.z;
                    t.t0 = now - this.lerpMs;
                    // Retargeted from where the glide is now, so an entity whose target moves every frame still moves.
                } else if (t.toX !== e.x || t.toZ !== e.z) {
                    const u = Math.min(1, (now - t.t0) / this.lerpMs);
                    t.curX = t.fromX + (t.toX - t.fromX) * u;
                    t.curZ = t.fromZ + (t.toZ - t.fromZ) * u;
                    t.fromX = t.curX;
                    t.fromZ = t.curZ;
                    t.toX = e.x;
                    t.toZ = e.z;
                    t.t0 = now;
                }
                t.name = e.name;
                t.selected = e.selected;
                t.inCombat = e.inCombat;
                t.kind = e.kind;
                t.npcId = e.npcId;
                t.shopId = e.shopId;
                t.appearance = e.appearance;
                t.combatLvl = e.combatLvl;
                t.skulled = e.skulled;
                t.dir = e.dir;
                t.hp = e.hp;
                t.maxHp = e.maxHp;
                t.bubble = e.bubble;
                t.sleeping = e.sleeping;
                t.ghost = e.ghost;
                t.offline = e.offline;
                t.ringColor = e.ringColor;
                t.ringColorFirst = e.ringColorFirst;
                t.tagColor = e.tagColor;
                t.tagAlways = e.tagAlways;
                t.tagOutline = e.tagOutline;
                t.tagStrong = e.tagStrong;
                t.snapSeq = e.snapSeq;
                t.respawnTicks = e.respawnTicks;
                t.respawnTicksMin = e.respawnTicksMin;
                t.respawnAssumed = e.respawnAssumed;
                t.respawnCheckedAgo = e.respawnCheckedAgo;
            }
        }
        for (const key of [...this.tracked.keys()]) {
            if (!seen.has(key)) {
                this.tracked.delete(key);
                for (const pool of [this.plates, this.bars, this.splatDivs, this.skullDivs]) {
                    const d = pool.get(key);
                    if (d) {
                        d.remove();
                        pool.delete(key);
                    }
                }
                this.splats.delete(key);
                this.splatSeen.delete(key);
                this.barUntil.delete(key);
                this.barSeen.delete(key);
                this.bubbles.delete(key);
                this.bubbleSeen.delete(key);
                this.actionBubbles.delete(key);
                this.actionBubbleSeen.delete(key);
            }
        }
    }

    /**
     * Glides every entity to `now`, writes the rings and places the overlays. `toWorld` maps a tile to its ground
     * position; `canvasW` and `canvasH` are CSS pixels; `zoomTiles` the view's height in tiles, which gates the
     * nameplates (through a perspective camera, the view's height at each entity's depth). An entity `view` rules out gets neither. The overlays reach `margin` of the canvas's half-size past
     * each edge, for a {@link pan} that far to bring in.
     */
    frame(
        now: number,
        toWorld: (x: number, z: number, out?: THREE.Vector3) => THREE.Vector3,
        groundNormal: (x: number, z: number, out: THREE.Vector3) => THREE.Vector3,
        camera: THREE.Camera,
        canvasW: number,
        canvasH: number,
        zoomTiles: number,
        view: InView = () => true,
        margin = 0,
    ) {
        this.pan(0, 0);
        const edge = 1.05 + margin;
        camera.updateMatrixWorld();
        const oc = camera as THREE.OrthographicCamera;
        const orthoPxPerUnit = oc.isOrthographicCamera ? canvasW / Math.max(1, oc.right - oc.left) : 0;
        this.ringPad.value = orthoPxPerUnit > 0 ? 1.5 / orthoPxPerUnit : 0;
        // In perspective a unit spans the more pixels the nearer it is: half the canvas's height times the projection's
        // vertical scale, over the depth.
        const pc = camera as THREE.PerspectiveCamera;
        const perspScale = pc.isPerspectiveCamera ? (canvasH / 2) * pc.projectionMatrix.elements[5] : 0;
        const m = new THREE.Matrix4();
        const q = new THREE.Quaternion();
        const sc = new THREE.Vector3();
        const UP = new THREE.Vector3(0, 1, 0);
        let i = 0;
        const platesUsed = this.platesUsed;
        platesUsed.clear();
        const platePlacements: {
            div: HTMLDivElement;
            x: number;
            top: number;
            kind: EntityKind;
            key: string;
            group: string;
        }[] = [];
        const bubblePlacements: {
            key: string;
            text: OverheadText;
            x: number;
            y: number;
            halfWidth: number;
            height: number;
            baseline: number;
            midX: number;
            hidden?: boolean;
        }[] = [];
        for (const t of this.tracked.values()) {
            const u = Math.min(1, (now - t.t0) / this.lerpMs);
            t.curX = t.fromX + (t.toX - t.fromX) * u;
            t.curZ = t.fromZ + (t.toZ - t.fromZ) * u;
            if (!view(t.curX, t.curZ)) {
                // Its plate goes with the unused ones below; its bar and splat stay, hidden, for when it is back.
                const bar = this.bars.get(t.key);
                if (bar) setStyle(bar, "display", "none");
                const sd = this.splatDivs.get(t.key);
                if (sd) setStyle(sd, "display", "none");
                const kd = this.skullDivs.get(t.key);
                if (kd) setStyle(kd, "display", "none");
                continue;
            }
            const ringed = !t.ghost && i < CAP;
            // Kept and written over, so a gliding entity allocates nothing per frame.
            const g = (t.ground ??= {
                x: NaN,
                z: NaN,
                rev: -1,
                at: new THREE.Vector3(),
                tilt: new THREE.Quaternion(),
                tilted: false,
            });
            if (g.x !== t.curX || g.z !== t.curZ || g.rev !== this.groundRev) {
                g.x = t.curX;
                g.z = t.curZ;
                g.rev = this.groundRev;
                toWorld(t.curX, t.curZ, g.at).y += 6;
                g.tilted = false;
            }
            const p = g.at;
            // Spawn markers get no ring: thousands of them would swamp the cap.
            if (ringed) {
                if (!g.tilted) {
                    g.tilt.setFromUnitVectors(UP, groundNormal(t.curX, t.curZ, _normal));
                    g.tilted = true;
                }
                q.copy(g.tilt);
                const r =
                    RADIUS[t.kind] * (t.selected ? 1.35 : t.key === this.hoverKey && t.ringColor != null ? 1.25 : 1);
                sc.set(r, 1, r);
                m.compose(p, q, sc);
                this.rings.setMatrixAt(i, m);
                const c =
                    t.key === this.hoverKey
                        ? HOVERED
                        : t.selected || t.key === this.selectedEntityKey
                          ? SELECTED
                          : t.ringColorFirst && t.ringColor != null
                            ? ringColour(t.ringColor)
                            : t.offline
                              ? OFFLINE
                              : t.inCombat
                                ? COMBAT
                                : t.ringColor != null
                                  ? ringColour(t.ringColor)
                                  : COLORS[t.kind];
                this.rings.setColorAt(i, c);
                i++;
            }

            const dims = t.kind === "npc" && t.npcId != null ? this.npcDims?.(t.npcId) : null;
            const spriteH = dims ? dims.h : t.appearance ? 220 : 130;
            // Overlays hang off the projected feet by screen pixels, since sprites stand along screen-vertical.
            const pxPerUnit =
                perspScale > 0
                    ? perspScale / Math.max(1, -_feet.copy(p).applyMatrix4(camera.matrixWorldInverse).z)
                    : orthoPxPerUnit;
            const feet = _feet.copy(p).project(camera);
            const feetX = (feet.x * 0.5 + 0.5) * canvasW;
            const feetY = (-feet.y * 0.5 + 0.5) * canvasH;

            const plateZoomMax =
                t.kind === "bot" ? BOT_PLATE_ZOOM : t.kind === "player" ? PLAYER_PLATE_ZOOM : NPC_PLATE_ZOOM;
            const onView = feet.z < 1 && Math.abs(feet.x) <= edge + 0.15 && Math.abs(feet.y) <= edge + 0.15;
            const offView = feet.z > 1 || Math.abs(feet.x) > edge || Math.abs(feet.y) > edge;
            const plateText =
                !onView ||
                (!t.tagAlways &&
                    (!this.showPlates ||
                        // In perspective, the view's height in tiles where the entity stands.
                        (perspScale > 0 ? canvasH / pxPerUnit / 128 : zoomTiles) > plateZoomMax ||
                        (this.plateFor != null && !this.plateFor(t))))
                    ? null
                    : t.kind === "player"
                      ? (t.name ?? (this.plainPlates ? "Player" : "player")) + (t.combatLvl ? ` (${t.combatLvl})` : "")
                      : t.kind === "bot"
                        ? (t.name ?? "player") + (t.offline ? " · off" : "")
                        : t.npcId != null && this.plainPlates
                          ? (t.name ?? "NPC") + respawnSuffix(t)
                          : t.npcId != null
                            ? `${t.name ?? "npc"} (${t.npcId}) #${t.key.slice(4)}` + respawnSuffix(t)
                            : null;
            if (plateText) {
                platesUsed.add(t.key);
                let div = this.plates.get(t.key);
                if (!div) {
                    div = document.createElement("div");
                    const common =
                        "position:absolute;left:0;top:0;" +
                        "pointer-events:auto;cursor:pointer;white-space:nowrap;" +
                        "border-radius:4px;";
                    if (t.kind === "bot") {
                        div.style.cssText =
                            common +
                            "font:11px monospace;color:#e8f2ff;" +
                            "background:rgba(10,14,24,.72);padding:1px 5px;" +
                            "z-index:900000;";
                    } else if (t.kind === "player") {
                        div.style.cssText =
                            common +
                            "font:10px monospace;color:rgba(255,216,240,.85);" +
                            "background:rgba(10,14,24,.45);padding:0 4px;" +
                            "z-index:890000;";
                    } else {
                        div.style.cssText =
                            common +
                            "font:10px monospace;color:rgba(255,196,172,.8);" +
                            "background:rgba(10,14,24,.4);padding:0 4px;" +
                            "z-index:880000;";
                    }
                    div.dataset.entityKey = t.key;
                    this.bands.plates.appendChild(div);
                    this.plates.set(t.key, div);
                }
                const ab = this.actionBubbles.get(t.key);
                if (ab && now > ab.until) {
                    this.actionBubbles.delete(t.key);
                }
                // The client draws an action bubble over the head; here it is an icon in the nameplate.
                const bubbleId = t.sleeping
                    ? SLEEPING_BAG_ITEM
                    : t.kind !== "npc" && ab && now <= ab.until
                      ? ab.id
                      : null;
                const contentKey = `${plateText}|${bubbleId ?? ""}|${this.itemFrame ? 1 : 0}` + `|${t.shopId ?? ""}`;
                if (div.dataset.content !== contentKey) {
                    div.dataset.content = contentKey;
                    div.textContent = "";
                    const f = bubbleId != null ? this.itemFrame?.(bubbleId) : null;
                    if (f) {
                        const k = Math.min(14 / f.w, 14 / f.h);
                        const icon = document.createElement("span");
                        icon.style.cssText =
                            "display:inline-block;vertical-align:-2px;" +
                            `margin-right:3px;width:${f.w * k}px;` +
                            `height:${f.h * k}px;` +
                            `background-image:url(${f.src});` +
                            `background-position:${-f.x * k}px ${-f.y * k}px;` +
                            `background-size:${f.atlasW * k}px ${f.atlasH * k}px;` +
                            "image-rendering:pixelated;";
                        div.appendChild(icon);
                    }
                    div.appendChild(document.createTextNode(plateText));
                    if (t.shopId) {
                        const shop = document.createElement("span");
                        shop.dataset.shopId = t.shopId;
                        shop.dataset.tip = "Shop";
                        shop.style.cssText = "margin-left:4px;cursor:pointer;color:#ffd27a;";
                        shop.textContent = "⚖";
                        div.appendChild(shop);
                    }
                }
                if (offView) {
                    setStyle(div, "display", "none");
                } else {
                    // A fighter's bar and plate shift 20% of 256 units with its sprite, the splat 10%, as the client's.
                    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L6798
                    const plateShift = t.dir === 8 ? -51.2 : t.dir === 9 ? 51.2 : 0;
                    setStyle(div, "display", "");
                    platePlacements.push({
                        div,
                        x: feetX + plateShift * pxPerUnit,
                        top: feetY - spriteH * pxPerUnit - 12,
                        kind: t.kind,
                        key: t.key,
                        group:
                            `${Math.round(t.curX)},${Math.round(t.curZ)}` +
                            `:${t.dir === 8 ? "a" : t.dir === 9 ? "b" : "-"}`,
                    });
                    setStyle(
                        div,
                        "outline",
                        t.key === this.hoverKey
                            ? t.tagColor != null
                                ? "1px solid #fff"
                                : t.tagOutline != null
                                  ? "2px solid #ffe45c"
                                  : "1px solid #ffe45c"
                            : t.selected || t.key === this.selectedEntityKey
                              ? t.tagColor != null
                                  ? "1px dashed #fff"
                                  : "1px solid #fff"
                              : t.tagOutline != null
                                ? `${t.tagStrong ? 2 : 1}px solid #${t.tagOutline.toString(16).padStart(6, "0")}`
                                : "",
                    );
                    const z =
                        t.key === this.hoverKey
                            ? 990000
                            : t.tagAlways && t.tagColor != null
                              ? 960000
                              : t.tagAlways
                                ? 950000
                                : t.kind === "bot"
                                  ? 900000
                                  : t.kind === "player"
                                    ? 890000
                                    : 880000;
                    const host = z >= 950000 ? this.bands.top : this.bands.plates;
                    if (div.parentNode !== host) host.appendChild(div);
                    setStyle(div, "zIndex", String(z));
                    setStyle(
                        div,
                        "font",
                        t.tagStrong ? "bold 12px monospace" : t.kind === "bot" ? "11px monospace" : "10px monospace",
                    );
                    setStyle(div, "padding", t.tagStrong ? "1px 6px" : t.kind === "bot" ? "1px 5px" : "0 4px");
                    if (t.tagColor != null) {
                        setStyle(div, "color", "#1a1405");
                        setStyle(div, "background", `#${t.tagColor.toString(16).padStart(6, "0")}`);
                    } else if (t.tagStrong) {
                        setStyle(div, "color", "#fff");
                        setStyle(div, "background", "rgba(10,14,24,.85)");
                    } else if (t.kind === "npc") {
                        setStyle(div, "color", t.ghost ? "rgba(196,200,208,.5)" : "rgba(255,196,172,.8)");
                        setStyle(div, "background", t.ghost ? "rgba(10,14,24,.25)" : "rgba(10,14,24,.4)");
                    } else if (t.kind === "bot") {
                        setStyle(div, "color", t.offline ? "rgba(170,178,190,.62)" : "#e8f2ff");
                        setStyle(div, "background", t.offline ? "rgba(10,14,24,.42)" : "rgba(10,14,24,.72)");
                    } else {
                        setStyle(div, "color", "rgba(255,216,240,.85)");
                        setStyle(div, "background", "rgba(10,14,24,.45)");
                    }
                }
            }

            const hits = hitsShare(t.hp, t.maxHp);
            const barsWanted =
                hits != null &&
                (this.barsAfterHits ? now <= (this.barUntil.get(t.key) ?? -Infinity) : hits < 1 || t.inCombat);
            let bar = this.bars.get(t.key);
            if (barsWanted) {
                if (!bar) {
                    bar = document.createElement("div");
                    bar.style.cssText =
                        "position:absolute;left:0;top:0;" +
                        "width:30px;height:5px;background:rgba(255,0,0,.75);" +
                        "pointer-events:none;overflow:hidden;z-index:800000;";
                    const fill = document.createElement("div");
                    fill.style.cssText = "height:100%;background:rgba(0,255,0,.75);width:100%;";
                    bar.appendChild(fill);
                    this.bands.low.appendChild(bar);
                    this.bars.set(t.key, bar);
                }
                if (offView) {
                    setStyle(bar, "display", "none");
                } else {
                    const shift = t.dir === 8 ? -51.2 : t.dir === 9 ? 51.2 : 0;
                    setStyle(bar, "display", "");
                    place(bar, feetX + shift * pxPerUnit, feetY - spriteH * pxPerUnit + 2, "translate(-50%,-100%)");
                    setStyle(bar.firstChild as HTMLDivElement, "width", `${hits * 100}%`);
                }
            } else if (bar) {
                bar.remove();
                this.bars.delete(t.key);
            }

            const splat = this.splats.get(t.key);
            if (splat && now > splat.until) {
                this.splats.delete(t.key);
            }
            let sd = this.splatDivs.get(t.key);
            if (splat && now <= splat.until) {
                if (!sd) {
                    sd = document.createElement("div");
                    sd.style.cssText =
                        "position:absolute;left:0;top:0;" +
                        "width:24px;height:24px;image-rendering:pixelated;" +
                        "font:bold 12px sans-serif;color:#fff;text-align:center;" +
                        "line-height:25px;pointer-events:none;";
                    this.askSheet();
                    const sheet = this.spriteSheet;
                    const box = sheet?.sprites[t.kind === "npc" ? "splat-blue" : "splat-red"];
                    if (sheet && box) {
                        // The bubble's box of the sheet, scaled to the 24px the div is.
                        const kx = 24 / box.w;
                        const ky = 24 / box.h;
                        sd.style.backgroundImage = `url(${sheet.url})`;
                        sd.style.backgroundSize = `${sheet.width * kx}px ${sheet.height * ky}px`;
                        sd.style.backgroundPosition = `${-box.x * kx}px ${-box.y * ky}px`;
                    }
                    this.bands.low.appendChild(sd);
                    this.splatDivs.set(t.key, sd);
                }
                if (offView) {
                    setStyle(sd, "display", "none");
                } else {
                    const shift = t.dir === 8 ? -25.6 : t.dir === 9 ? 25.6 : 0;
                    setStyle(sd, "zIndex", String(750000 + splat.seq));
                    setStyle(sd, "display", "");
                    place(sd, feetX + shift * pxPerUnit, feetY - (spriteH / 2) * pxPerUnit, "translate(-50%,-50%)");
                    const dmg = String(splat.dmg);
                    if (sd.textContent !== dmg) sd.textContent = dmg;
                }
            } else if (sd) {
                sd.remove();
                this.splatDivs.delete(t.key);
            }

            // The client's skull over a skulled player's head while no action bubble shows: 16% of 256 units square,
            // its middle 10% of 256 above the sprite's top, moved 20% to the side in a fight.
            // https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6822-L6853
            const actionShown = t.kind !== "npc" && now <= (this.actionBubbles.get(t.key)?.until ?? -Infinity);
            let kd = this.skullDivs.get(t.key);
            if (t.skulled && t.kind !== "npc" && !actionShown && !offView) {
                const side = 0.16 * 256 * pxPerUnit;
                if (!kd) {
                    kd = document.createElement("div");
                    kd.style.cssText = "position:absolute;left:0;top:0;image-rendering:pixelated;pointer-events:none;";
                    this.bands.low.appendChild(kd);
                    this.skullDivs.set(t.key, kd);
                }
                this.askSheet();
                const sheet = this.spriteSheet;
                const box = sheet?.sprites.skull;
                if (sheet && box && kd.dataset.side !== String(side)) {
                    kd.dataset.side = String(side);
                    const kx = side / box.w;
                    const ky = side / box.h;
                    kd.style.width = `${side}px`;
                    kd.style.height = `${side}px`;
                    kd.style.backgroundImage = `url(${sheet.url})`;
                    kd.style.backgroundSize = `${sheet.width * kx}px ${sheet.height * ky}px`;
                    kd.style.backgroundPosition = `${-box.x * kx}px ${-box.y * ky}px`;
                }
                const shift = t.dir === 8 ? -51.2 : t.dir === 9 ? 51.2 : 0;
                setStyle(kd, "display", "");
                place(kd, feetX + shift * pxPerUnit, feetY - (spriteH + 25.6) * pxPerUnit, "translate(-50%,-50%)");
            } else if (kd) {
                kd.remove();
                this.skullDivs.delete(t.key);
            }

            const bubble = this.bubbles.get(t.key);
            if (bubble && now > bubble.until) {
                this.bubbles.delete(t.key);
            }
            const font = this.chatFont;
            if (bubble && now <= bubble.until && font && !offView) {
                const text = (bubble.text ??= font.overhead(bubble.msg, 300, RSC_OVERHEAD_COLOR));
                bubblePlacements.push({
                    key: t.key,
                    text,
                    x: feetX,
                    y: feetY - spriteH * pxPerUnit,
                    halfWidth: Math.min(150, text.totalWidth / 2),
                    height: text.extraLinesHeight,
                    baseline: font.ascent,
                    midX: (text.width + 1) / 2,
                });
            }
        }
        {
            // Plates on one tile, and one combat side, stack as a group from the tallest member's top: bots
            // nearest the heads, then players, then NPCs, 15 px apart.
            const KIND_ORDER: Record<EntityKind, number> = {bot: 0, player: 1, npc: 2};
            const groups = new Map<string, typeof platePlacements>();
            for (const p of platePlacements) {
                let g = groups.get(p.group);
                if (!g) groups.set(p.group, (g = []));
                g.push(p);
            }
            for (const [, members] of groups) {
                members.sort((a, b) => KIND_ORDER[a.kind] - KIND_ORDER[b.kind] || (a.key < b.key ? -1 : 1));
                const anchor = Math.min(...members.map((m) => m.top));
                for (let k = 0; k < members.length; k++) {
                    place(members[k].div, members[k].x, anchor - k * 15, "translate(-50%,-100%)");
                }
            }
        }

        const font = this.chatFont;
        const atlas = this.overheads;
        if (font && atlas) {
            const lineH = font.lineHeight;
            const pr = this.renderer?.getPixelRatio() ?? 1;
            const snap = (v: number) => Math.round(v * pr) / pr;
            stackOverheads(bubblePlacements, lineH, (-margin * canvasH) / 2);
            atlas.begin(font, canvasW, canvasH, pr, Math.max(1, Math.ceil(pr)), this.unhurried);
            for (const b of bubblePlacements) {
                if (b.hidden) continue;
                const left = snap(b.x - b.midX);
                const top = snap(b.y - b.baseline);
                b.text.lines.forEach((line, li) => {
                    const key = line.random ? `${b.key}#${li}` : `${line.color ?? ""}|${line.text}`;
                    atlas.put(font, key, line, left + Math.floor((b.text.width - line.width) / 2), top + li * lineH);
                });
            }
            atlas.end();
        }
        for (const [key, div] of this.plates) {
            if (!platesUsed.has(key)) {
                div.remove();
                this.plates.delete(key);
            }
        }
        this.rings.count = i;
        this.ghosts.count = i;
        // count bounds the draw, not the upload.
        uploadPrefix(this.rings.instanceMatrix, i * 16);
        uploadPrefix(this.ringColors, i * 3);
    }

    /** Draws every line of overhead chat in the frame it is put, however long that takes, as a recording wants. */
    unhurried = false;

    /** Whether the last {@link frame} left overhead chat undrawn for want of time, for {@link drawPending}. */
    get overheadsPending(): boolean {
        return this.overheads?.pending ?? false;
    }

    /** Draws what overhead chat the last {@link frame} left undrawn that there is time for. */
    drawPending(): void {
        this.overheads?.drain();
    }

    /** Moves the overlays {@link frame} placed by `dx`, `dy` CSS pixels, as a pan of the view moves what they mark. */
    pan(dx: number, dy: number): void {
        const at = dx === 0 && dy === 0 ? "none" : `translate(${dx}px,${dy}px)`;
        setStyle(this.bands.low, "transform", at);
        setStyle(this.bands.plates, "transform", at);
        setStyle(this.bands.top, "transform", at);
        this.overheads?.shift(dx, dy);
    }

    /** The name of the nearest bot within `maxTiles` of a ground point, or null. */
    nearestBot(x: number, z: number, maxTiles: number): string | null {
        const e = this.nearestEntity(x, z, maxTiles, "bot");
        return e ? e.key.slice(4) : null;
    }

    /** The nearest tracked entity, of `kind` if given, within `maxTiles`; bots win near ties. */
    nearestEntity(
        x: number,
        z: number,
        maxTiles: number,
        kind?: EntityKind,
    ): {
        key: string;
        kind: EntityKind;
        name?: string | null;
        npcId?: number;
        appearance?: string | null;
        x: number;
        z: number;
        inCombat?: boolean;
        ghost?: boolean;
    } | null {
        let best: Tracked | null = null;
        let bestD = maxTiles;
        for (const t of this.tracked.values()) {
            if (kind && t.kind !== kind) continue;
            const d = Math.hypot(t.curX - x, t.curZ - z);
            const dAdj = t.kind === "bot" ? d - 0.25 : d;
            if (dAdj < bestD) {
                bestD = dAdj;
                best = t;
            }
        }
        return best
            ? {
                  key: best.key,
                  kind: best.kind,
                  name: best.name,
                  npcId: best.npcId,
                  appearance: best.appearance,
                  x: best.curX,
                  z: best.curZ,
                  inCombat: best.inCombat,
                  ghost: best.ghost,
              }
            : null;
    }

    /** Where a live entity is drawn at `now`, floor-local, mid-glide; null for none or a spawn marker. */
    at(key: string, now: number): {x: number; z: number; npcId: number | null} | null {
        const t = this.tracked.get(key);
        if (!t || t.ghost) return null;
        const u = Math.min(1, (now - t.t0) / this.lerpMs);
        return {x: t.fromX + (t.toX - t.fromX) * u, z: t.fromZ + (t.toZ - t.fromZ) * u, npcId: t.npcId ?? null};
    }

    /**
     * What of the tracked entities `inView` keeps changes how they are drawn as time passes at `now`: one still
     * gliding between tiles, and one in a fight's stance, whose sprite cycles through its combat frames.
     */
    motion(now: number, inView: InView): {gliding: boolean; fighting: boolean} {
        let gliding = false;
        let fighting = false;
        for (const t of this.tracked.values()) {
            const glides = !gliding && now - t.t0 < this.lerpMs && (t.fromX !== t.toX || t.fromZ !== t.toZ);
            const fights = !fighting && (t.dir === 8 || t.dir === 9);
            if (!glides && !fights) continue;
            const u = Math.min(1, (now - t.t0) / this.lerpMs);
            if (!inView(t.fromX + (t.toX - t.fromX) * u, t.fromZ + (t.toZ - t.fromZ) * u)) continue;
            if (glides) gliding = true;
            if (fights) fighting = true;
            if (gliding && fighting) break;
        }
        return {gliding, fighting};
    }

    /** Every tracked entity where it stands: at `now` if given, else where the last {@link frame} placed it. */
    current(now?: number): {
        key: string;
        kind: EntityKind;
        name?: string | null;
        npcId?: number;
        appearance?: string | null;
        dir?: number | null;
        x: number;
        z: number;
        inCombat?: boolean;
        ghost?: boolean;
    }[] {
        const out = [];
        for (const t of this.tracked.values()) {
            out.push({
                key: t.key,
                kind: t.kind,
                name: t.name,
                npcId: t.npcId,
                appearance: t.appearance,
                dir: t.dir,
                x: now === undefined ? t.curX : t.fromX + (t.toX - t.fromX) * Math.min(1, (now - t.t0) / this.lerpMs),
                z: now === undefined ? t.curZ : t.fromZ + (t.toZ - t.fromZ) * Math.min(1, (now - t.t0) / this.lerpMs),
                inCombat: t.inCombat,
                ghost: t.ghost,
            });
        }
        return out;
    }

    /**
     * The tracked entities of the kinds `kinds` names with their motion, for the sprite layers. The array and its rows
     * are reused by the next call for the same kinds, so a caller reads them before then and keeps none.
     */
    snapshot(kinds: readonly EntityKind[], now: number): readonly EntitySnapshot[] {
        const poolKey = kinds.join();
        let pool = this.snapshots.get(poolKey);
        if (!pool) this.snapshots.set(poolKey, (pool = []));
        let n = 0;
        for (const t of this.tracked.values()) {
            if (!kinds.includes(t.kind)) continue;
            if (n === pool.length) pool.push({key: "", x: 0, z: 0, moving: false, dx: 0, dz: 0});
            const row = pool[n++];
            row.key = t.key;
            row.npcId = t.npcId;
            row.appearance = t.appearance;
            row.dir = t.dir;
            row.ghost = t.ghost;
            row.offline = t.offline;
            row.x = t.curX;
            row.z = t.curZ;
            row.moving = now - t.t0 < this.lerpMs && (t.fromX !== t.toX || t.fromZ !== t.toZ);
            row.dx = t.toX - t.fromX;
            row.dz = t.toZ - t.fromZ;
        }
        pool.length = n;
        return pool;
    }
    private readonly snapshots = new Map<string, EntitySnapshot[]>();

    /**
     * Forgets every entity, with its glide, hits, chat and bubbles, and what was hovered or selected: the next update
     * places each as new.
     */
    reset() {
        this.revision++;
        this.hoverKey = null;
        this.selectedEntityKey = null;
        for (const pool of [this.plates, this.bars, this.splatDivs, this.skullDivs]) {
            for (const [, div] of pool) div.remove();
            pool.clear();
        }
        this.splats.clear();
        this.splatSeen.clear();
        this.barUntil.clear();
        this.barSeen.clear();
        this.bubbles.clear();
        this.bubbleSeen.clear();
        this.actionBubbles.clear();
        this.actionBubbleSeen.clear();
        this.tracked.clear();
    }

    /**
     * Draws overhead chat with `renderer`, at its pixel ratio, on `layer`: one the view's camera draws and no other
     * pass does. Until it is called, no overhead chat is drawn.
     */
    drawWith(renderer: THREE.WebGLRenderer, layer: number): void {
        this.overheads?.dispose(this.scene);
        this.overheads = new OverheadAtlas(this.scene, renderer, layer);
        this.renderer = renderer;
    }

    dispose(scene: THREE.Scene) {
        this.overheads?.dispose(scene);
        this.overheads = null;
        for (const m of [this.rings, this.ghosts]) {
            scene.remove(m);
            m.geometry.dispose();
            (m.material as THREE.Material).dispose();
        }
        this.reset();
        for (const b of Object.values(this.bands)) b.remove();
    }
}
