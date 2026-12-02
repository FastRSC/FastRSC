import * as THREE from "three";
import {drapeGate, OVERLAY_BAND, type OverlayContext, type OverlayPoint, type ViewerOverlay} from "./World3DOverlays";
import type {TagPool} from "./World3DTags";
import type {TransportDot} from "./transportOwners";
import {
    arcPoints,
    arrowHead,
    dotColour,
    dotLinks,
    drawnLink,
    type LitRoute,
    routeLink,
    transportHoverText,
    type TransportLink,
} from "./transportPlaces";

/** What the transports overlay draws: the owners' dots, the owners ringed, and where a click on a dot goes. */
export interface TransportMarks {
    dots: readonly TransportDot[];
    /** The dots ringed, by owner key (all its dots) or a dot's id (that one): the hovered and the selected. */
    emphasised: readonly string[];
    onPick: (dot: TransportDot) => void;
    /** One way on drawn over the rest, which dim: its line bright and thick, and its landing ringed. */
    lit?: LitRoute | null;
    /** Told of the dot the pointer comes to, and of null when it leaves; given, the view names no hovered dot itself. */
    onHover?: (dot: TransportDot | null) => void;
    /** Told how to find where a point (tiles, z absolute) on the ground is on the view, in CSS pixels. */
    onProject?: (f: ((x: number, z: number) => {x: number; y: number} | null) | null) => void;
}

// World units to a tile, and how high over the ground a mark floats.
const TILE = 128;
const LIFT = 24;
// A dot's size in CSS pixels, by the view's height in tiles: fine over the whole world, larger close in.
const dotPx = (zoomTiles: number) => (zoomTiles > 500 ? 5 : zoomTiles > 160 ? 7 : 10);
// How near the cursor must come to a dot, in CSS pixels, for it to take the hover and the click.
const HIT_PX = 7;
const RING = new THREE.Color("#ffd76a");

const LABEL_CSS =
    "font:11px system-ui,sans-serif;color:#e6edf3;background:rgba(13,17,23,.9);padding:2px 6px;" +
    "border:1px solid rgba(240,246,252,.18);border-radius:4px;";

/**
 * The transports of the floor shown: a dot for each owner, coloured by its kind, a line to each landing on the same
 * floor drawn apart from it (a raised arc for one across the map), and the emphasised dots ringed outside, their lines
 * at full strength; a lit route alone, thick, over the others dimmed. A click on a dot is handed to `onPick`.
 */
export function transportsOverlay(): ViewerOverlay<TransportMarks> {
    let dots: THREE.Points | null = null;
    let lines: THREE.LineSegments | null = null;
    let rings: THREE.Points | null = null;
    let litLines: THREE.LineSegments | null = null;
    // The lit route's line, as close-set dots: a line drawn by WebGL is one pixel wide whatever is asked.
    let trail: THREE.Points | null = null;
    let label: TagPool | null = null;
    let dotTexture: THREE.Texture | null = null;
    let ringTexture: THREE.Texture | null = null;
    let shown: TransportDot[] = [];
    let hovered: string | null = null;
    let litKey = "";
    let view = {w: 1, h: 1};
    let zoomTiles = 1000;
    let headStep = Number.NaN;
    // The host told how to project a point, once per callback it hands.
    let told: TransportMarks["onProject"] = undefined;
    const project = (x: number, z: number) => (lastCtx ? screenOf(lastCtx, {x, z}) : null);
    const stale = drapeGate();
    const at = new THREE.Vector3();

    const pointsMaterial = (size: number, map: THREE.Texture | null) =>
        new THREE.PointsMaterial({
            size,
            map,
            vertexColors: true,
            sizeAttenuation: false,
            transparent: true,
            alphaTest: 0.3,
            depthTest: false,
            depthWrite: false,
        });
    const lineMaterial = (opacity: number) =>
        new THREE.LineBasicMaterial({
            vertexColors: true,
            transparent: true,
            opacity,
            depthTest: false,
            depthWrite: false,
        });

    const lift = (ctx: OverlayContext, x: number, z: number, up = 0) => {
        ctx.toWorld(x, z, at);
        at.y += LIFT + up;
        return at;
    };

    // The segments of each link from where it is taken, an arc in short steps, and an arrowhead where it lands about
    // `headPx` pixels long (no longer than half the link).
    const routeSegments = (
        ctx: OverlayContext,
        links: readonly TransportLink[],
        pos: number[],
        col: number[],
        headPx = 7,
    ) => {
        const c = new THREE.Color();
        const pxPerTile = ctx.view.h / Math.max(1, ctx.zoomTiles);
        for (const link of links) {
            const l = drawnLink(link, pxPerTile, dotPx(ctx.zoomTiles) / 2);
            if (!l) continue;
            c.set(dotColour(l.kind));
            const len = Math.max(Math.abs(l.to.x - l.from.x), Math.abs(l.to.z - l.from.z));
            const pts = l.arc ? arcPoints(l.from, l.to) : [l.from, l.to];
            for (let i = 1; i < pts.length; i++) {
                for (const j of [i - 1, i]) {
                    const t = j / (pts.length - 1);
                    // The arc rises with its length, so a long crossing clears the hills it passes.
                    const v = lift(ctx, pts[j].x, pts[j].z, l.arc ? 4 * t * (1 - t) * len * TILE * 0.08 : 0);
                    pos.push(v.x, v.y, v.z);
                    col.push(c.r, c.g, c.b);
                }
            }
            const size = Math.min(0.45 * Math.hypot(l.to.x - l.from.x, l.to.z - l.from.z), headPx / pxPerTile);
            const [left, tip, right] = arrowHead(pts[pts.length - 2], l.to, size);
            for (const side of [left, right]) {
                for (const q of [side, tip]) {
                    const v = lift(ctx, q.x, q.z);
                    pos.push(v.x, v.y, v.z);
                    col.push(c.r, c.g, c.b);
                }
            }
        }
    };
    // Null behind the camera.
    const screenOf = (ctx: OverlayContext, d: {x: number; z: number}): {x: number; y: number} | null => {
        const v = lift(ctx, d.x, d.z).project(ctx.camera);
        return v.z > 1 ? null : {x: ((v.x + 1) / 2) * ctx.view.w, y: ((1 - v.y) / 2) * ctx.view.h};
    };

    const setGeometry = (obj: THREE.Points | THREE.LineSegments, pos: number[], col: number[]) => {
        obj.geometry.dispose();
        const g = new THREE.BufferGeometry();
        g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
        g.setAttribute("color", new THREE.Float32BufferAttribute(col, 3));
        obj.geometry = g;
        obj.visible = pos.length > 0;
    };

    const rebuild = (ctx: OverlayContext, all: readonly TransportDot[]) => {
        shown = all.filter((d) => d.floor === ctx.floor);
        const pos: number[] = [];
        const col: number[] = [];
        const c = new THREE.Color();
        for (const d of shown) {
            const v = lift(ctx, d.x, d.z);
            pos.push(v.x, v.y, v.z);
            c.set(dotColour(d.kind));
            col.push(c.r, c.g, c.b);
        }
        if (dots) setGeometry(dots, pos, col);
        const lp: number[] = [];
        const lc: number[] = [];
        routeSegments(ctx, dotLinks(shown, ctx.floor, shown), lp, lc);
        if (lines) setGeometry(lines, lp, lc);
        litKey = "";
    };

    // The emphasised dots ringed outside, their lines at full strength; a lit route drawn alone, thick, with the
    // others dimmed, and its landing ringed when it is on the floor shown.
    const relight = (ctx: OverlayContext, emphasised: readonly string[], route: LitRoute | null) => {
        const pxPerTile = ctx.view.h / Math.max(1, ctx.zoomTiles);
        const key = `${emphasised.join(";")}|${route ? `${route.place}#${route.route}` : ""}|${Math.round(
            Math.log2(pxPerTile) * 4,
        )}`;
        if (key === litKey) return;
        litKey = key;
        const litDot = route ? shown.find((d) => d.places.some((p) => p.key === route.place)) : undefined;
        const litPlace = litDot?.places.find((p) => p.key === route?.place);
        const landing = litPlace?.routes.at(route?.route ?? -1);
        const ringed = shown.filter((d) => emphasised.includes(d.key) || emphasised.includes(d.id));
        window.__w3dTransports = {
            dots: shown.map((d) => d.id),
            ringed: ringed.map((d) => d.id),
            at: (id) => {
                const d = shown.find((s) => s.id === id);
                return d ? project(d.x, d.z) : null;
            },
        };
        const pos: number[] = [];
        const col: number[] = [];
        for (const d of ringed) {
            const v = lift(ctx, d.x, d.z);
            pos.push(v.x, v.y, v.z);
            col.push(RING.r, RING.g, RING.b);
        }
        if (landing && Math.floor(landing.z / 944) === ctx.floor) {
            const v = lift(ctx, landing.x, landing.z);
            pos.push(v.x, v.y, v.z);
            col.push(RING.r, RING.g, RING.b);
        }
        if (rings) setGeometry(rings, pos, col);
        const lp: number[] = [];
        const lc: number[] = [];
        routeSegments(ctx, landing ? [] : dotLinks(ringed, ctx.floor, shown), lp, lc, 9);
        if (litLines) setGeometry(litLines, lp, lc);
        if (lines) (lines.material as THREE.LineBasicMaterial).opacity = landing ? 0.15 : 0.45;
        const tp: number[] = [];
        const tc: number[] = [];
        const link = litPlace && landing ? routeLink(litPlace.kind, landing, ctx.floor) : null;
        if (link) {
            const segs: number[] = [];
            // Its landing is ringed: the arrow stops at the ring, as at a dot.
            routeSegments(ctx, [{...link, toDot: true}], segs, [], 12);
            // A dot every two pixels or so along each segment.
            for (let i = 0; i + 5 < segs.length; i += 6) {
                const [ax, ay, az, bx, by, bz] = segs.slice(i, i + 6);
                const px = (Math.hypot(bx - ax, by - ay, bz - az) / TILE) * pxPerTile;
                const n = Math.min(4000, Math.max(1, Math.ceil(px / 2)));
                for (let k = 0; k <= n; k++) {
                    const t = k / n;
                    tp.push(ax + (bx - ax) * t, ay + (by - ay) * t, az + (bz - az) * t);
                    tc.push(1, 1, 1);
                }
            }
        }
        if (trail) setGeometry(trail, tp, tc);
    };

    // The context of the last frame, for the hit test, which is handed none.
    let lastCtx: OverlayContext | null = null;
    const nearest = (pt: OverlayPoint): TransportDot | null => {
        if (shown.length === 0 || pt.floor !== shown[0].floor || !lastCtx) return null;
        const ctx = lastCtx;
        // Measured on the ground from the pointer's own point, not its tile's middle, so of the dots a tile's owners
        // share, the one under the pointer is taken; close in, the tile and those beside it.
        const reach = Math.max(1, (HIT_PX * zoomTiles) / Math.max(1, view.h)) * TILE;
        let best: TransportDot | null = null;
        let bestD = reach;
        for (const d of shown) {
            const w = lift(ctx, d.x, d.z);
            const dist = Math.hypot(w.x - pt.world.x, w.z - pt.world.z);
            if (dist <= bestD) {
                bestD = dist;
                best = d;
            }
        }
        return best;
    };

    const disc = (ring: boolean): THREE.Texture => {
        const canvas = document.createElement("canvas");
        canvas.width = canvas.height = 32;
        const g = canvas.getContext("2d");
        if (g) {
            g.beginPath();
            g.arc(16, 16, ring ? 13 : 14, 0, Math.PI * 2);
            if (ring) {
                // A ring whose hole is wider than a dot, so the dot's colour shows whole inside it.
                g.lineWidth = 4;
                g.strokeStyle = "#fff";
                g.stroke();
            } else {
                g.fillStyle = "#fff";
                g.fill();
                g.lineWidth = 3;
                g.strokeStyle = "rgba(0,0,0,.75)";
                g.stroke();
            }
        }
        return new THREE.CanvasTexture(canvas);
    };

    return {
        mount(ctx) {
            // A remount starts with no hover, whatever the last mount had.
            hovered = null;
            litKey = "";
            headStep = Number.NaN;
            dotTexture = disc(false);
            ringTexture = disc(true);
            lines = new THREE.LineSegments(new THREE.BufferGeometry(), lineMaterial(0.45));
            dots = new THREE.Points(new THREE.BufferGeometry(), pointsMaterial(6, dotTexture));
            litLines = new THREE.LineSegments(new THREE.BufferGeometry(), lineMaterial(1));
            rings = new THREE.Points(new THREE.BufferGeometry(), pointsMaterial(16, ringTexture));
            trail = new THREE.Points(new THREE.BufferGeometry(), pointsMaterial(4, dotTexture));
            lines.renderOrder = OVERLAY_BAND.chrome;
            litLines.renderOrder = OVERLAY_BAND.chrome;
            trail.renderOrder = OVERLAY_BAND.chrome + 1;
            dots.renderOrder = OVERLAY_BAND.chrome + 2;
            rings.renderOrder = OVERLAY_BAND.chrome + 3;
            for (const o of [lines, dots, litLines, rings, trail]) {
                o.frustumCulled = false;
                o.userData.noPick = true;
                ctx.group.add(o);
            }
            label = ctx.tags({css: LABEL_CSS, band: "chrome", offsetY: 10});
        },
        frame(ctx, data) {
            lastCtx = ctx;
            if (data.onProject && told !== data.onProject) {
                told = data.onProject;
                told(project);
            }
            view = ctx.view;
            zoomTiles = ctx.zoomTiles;
            // The arrowheads keep their size on screen: the lines are drawn again as the zoom moves on a step.
            const step = Math.round(Math.log2(ctx.view.h / Math.max(1, ctx.zoomTiles)) * 2);
            if (stale(ctx, data.dots) || step !== headStep) {
                headStep = step;
                rebuild(ctx, data.dots);
            }
            relight(ctx, data.emphasised, data.lit ?? null);
            const px = dotPx(ctx.zoomTiles);
            // In CSS pixels: the renderer scales a point's size by its pixel ratio. The ring's hole clears the dot.
            if (dots) (dots.material as THREE.PointsMaterial).size = px;
            if (rings) (rings.material as THREE.PointsMaterial).size = px * 2 + 4;
            label?.begin(ctx.view, ctx.camera);
            const d = hovered && !data.onHover ? shown.find((s) => s.id === hovered) : undefined;
            if (d) label?.put("hover", lift(ctx, d.x, d.z), d.places.map(transportHoverText).join(" · "));
            label?.end();
        },
        hitTest(pt) {
            return nearest(pt)?.id ?? null;
        },
        hover(hit, _ctx, data) {
            hovered = hit;
            data.onHover?.(shown.find((s) => s.id === hit) ?? null);
        },
        click(hit, data) {
            const d = shown.find((s) => s.id === hit);
            if (!d) return false;
            data.onPick(d);
            return true;
        },
        dispose() {
            told?.(null);
            told = undefined;
            for (const o of [lines, dots, litLines, rings, trail]) {
                o?.geometry.dispose();
                (o?.material as THREE.Material | undefined)?.dispose();
            }
            dotTexture?.dispose();
            ringTexture?.dispose();
        },
    };
}
