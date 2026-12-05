import * as THREE from "three";
import {uploadPrefix} from "./bufferUpload";
import {need} from "./need";
import {freezeTransform} from "./staticTransform";
import {type ObjectLibrary, type ResolvedPlacement, sceneryHub} from "./World3DScenery";

/**
 * One model's vertices of one kind (textured or flat), at direction 0 in three space about its origin (x and y
 * mirrored from the engine's), with its 8 directions' shades: what every placement of it draws from.
 */
interface ModelPart {
    attributes: Record<string, THREE.BufferAttribute>;
    vertices: number;
    // How far a vertex reaches from the origin across the ground, at any direction, and its height span.
    reach: number;
    minY: number;
    maxY: number;
}

/** One cell's instances of one batch: per instance, the origin and direction (`pos`) and the pick id's bytes. */
interface Run {
    pos: Float32Array;
    pid: Uint8Array;
    n: number;
}

interface Cell {
    box: THREE.Box3;
    runs: Map<string, Run>;
    visible: boolean;
}

/** The instances of one model part on a floor, drawn by one mesh: of the cells in view, those of animation `frame`. */
interface Batch {
    mesh: THREE.Mesh;
    geometry: THREE.InstancedBufferGeometry;
    pos: THREE.InstancedBufferAttribute;
    pid: THREE.InstancedBufferAttribute;
    // Instances the floor's cells hold of it, in view or not, and how many its buffers fit.
    total: number;
    capacity: number;
    count: number;
    part: ModelPart;
    // For animated scenery: shown while the animation step modulo `of` is `step`.
    frame: {step: number; of: number} | null;
}

interface Floor {
    group: THREE.Group;
    batches: Map<string, Batch>;
    cells: Map<string, Cell>;
    dirty: boolean;
}

// Draws whatever three's frustum test makes of it: a batch's instances are culled by their cells, here.
const EVERYWHERE = new THREE.Sphere(new THREE.Vector3(), Infinity);
// The client steps animated scenery every sixth 20 ms frame. https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L12310
export const ANIM_STEP_MS = 120;
const MIN_CAPACITY = 16;

/**
 * Scenery drawn instanced, per floor: each model's vertices are on the GPU once, and a placement is its origin,
 * direction and pick id. Per floor, a model part draws as one mesh over the cells in view, which
 * {@link update} gathers whenever that set or a cell changes; animated scenery draws the same way, one mesh per
 * frame. A floor's group carries its `plane` and `kind` (`scenery`) in its userData, as the view's other groups do,
 * and its meshes' materials come from `materialFor` with the group's `frame` (0 unless the caller set one).
 */
export class SceneryInstances {
    private readonly floors = new Map<number, Floor>();
    private readonly cellFloor = new Map<string, Floor>();
    private readonly parts = new Map<string, ModelPart | null>();

    constructor(
        private readonly scene: THREE.Scene,
        private readonly materialFor: (textured: boolean, translucent: boolean, frame: 0 | 1) => THREE.Material,
    ) {}

    /**
     * Sets cell `key` of `plane` to `statics` and `animated`, their origins on `heightAt`'s ground and each picked as
     * `idFor` says; an animated placement cycles through its frames as the cell's longest animation steps.
     */
    setCell(
        lib: ObjectLibrary,
        key: string,
        plane: number,
        statics: readonly ResolvedPlacement[],
        animated: readonly ResolvedPlacement[],
        worldWidthUnits: number,
        heightAt: (x: number, z: number) => number,
        idFor: (pl: ResolvedPlacement) => number,
    ): void {
        this.removeCell(key);
        const floor = this.floor(plane);
        interface Placed {
            batch: string;
            pl: ResolvedPlacement;
            part: ModelPart;
            hub: THREE.Vector3;
        }
        const placed: Placed[] = [];
        const add = (pl: ResolvedPlacement, model: number, frame: {step: number; of: number} | null) => {
            const hub = sceneryHub(lib, pl, worldWidthUnits, heightAt);
            if (!hub) return;
            const translucent = lib.translucent.has(model);
            for (const textured of [true, false]) {
                const part = this.part(lib, model, textured);
                if (!part) continue;
                const batch = `${model}|${textured ? "t" : "f"}${frame ? `|${frame.of}.${frame.step}` : ""}`;
                if (!floor.batches.has(batch))
                    floor.batches.set(batch, this.batch(floor, part, textured, translucent, frame));
                placed.push({batch, pl, part, hub});
            }
        };
        for (const pl of statics) {
            const model = lib.objects.get(pl.id)?.model;
            if (model != null) add(pl, model, null);
        }
        const of = Math.max(0, ...animated.map((pl) => lib.anims.get(pl.id)?.length ?? 0));
        for (let step = 0; step < of; step++) {
            for (const pl of animated) {
                const models = need(lib.anims.get(pl.id), "animated scenery frames");
                add({...pl, model: models[step % models.length]}, models[step % models.length], {step, of});
            }
        }
        if (placed.length === 0) return;
        const runs = new Map<string, Run>();
        for (const p of placed) {
            const run = runs.get(p.batch);
            if (run) run.n++;
            else runs.set(p.batch, {pos: new Float32Array(0), pid: new Uint8Array(0), n: 1});
        }
        for (const run of runs.values()) {
            run.pos = new Float32Array(run.n * 4);
            run.pid = new Uint8Array(run.n * 4);
            run.n = 0;
        }
        const box = new THREE.Box3();
        for (const {batch, pl, part, hub} of placed) {
            const run = need(runs.get(batch), "a counted run");
            const i = run.n++;
            run.pos[i * 4] = hub.x;
            run.pos[i * 4 + 1] = hub.y;
            run.pos[i * 4 + 2] = hub.z;
            run.pos[i * 4 + 3] = pl.dir & 7;
            const id = idFor(pl);
            run.pid[i * 4] = id & 255;
            run.pid[i * 4 + 1] = (id >> 8) & 255;
            run.pid[i * 4 + 2] = (id >> 16) & 255;
            run.pid[i * 4 + 3] = (id >> 24) & 255;
            box.expandByPoint(new THREE.Vector3(hub.x - part.reach, hub.y + part.minY, hub.z - part.reach));
            box.expandByPoint(new THREE.Vector3(hub.x + part.reach, hub.y + part.maxY, hub.z + part.reach));
        }
        for (const [batch, run] of runs) {
            const b = need(floor.batches.get(batch), "a batch");
            b.total += run.n;
            if (b.total > b.capacity) this.grow(floor, b);
        }
        const cell: Cell = {box, runs, visible: false};
        floor.cells.set(key, cell);
        this.cellFloor.set(key, floor);
        floor.dirty = true;
    }

    /** Takes cell `key` out, wherever it is. */
    removeCell(key: string): void {
        const floor = this.cellFloor.get(key);
        if (!floor) return;
        const cell = need(floor.cells.get(key), "the cell");
        for (const [batch, run] of cell.runs) need(floor.batches.get(batch), "a batch").total -= run.n;
        floor.cells.delete(key);
        this.cellFloor.delete(key);
        floor.dirty = true;
    }

    /** Frees `plane`'s floor, as though none of its cells had been set. */
    dropPlane(plane: number): void {
        const floor = this.floors.get(plane);
        if (!floor) return;
        for (const key of floor.cells.keys()) this.cellFloor.delete(key);
        for (const b of floor.batches.values()) release(b.geometry, b.part);
        this.scene.remove(floor.group);
        this.floors.delete(plane);
    }

    /** Every floor's group in the scene. */
    *groups(): IterableIterator<THREE.Group> {
        for (const f of this.floors.values()) yield f.group;
    }

    /** How many cells are set. */
    get cells(): number {
        return this.cellFloor.size;
    }

    /**
     * Decides what each floor draws at time `t` (ms): `eligible` says whether a group is shown at all, and places it,
     * before `inView` is asked of each of its cells' boxes (in three space, as they were set).
     */
    update(
        t: number,
        eligible: (g: THREE.Group) => boolean,
        inView: (box: THREE.Box3, g: THREE.Group) => boolean,
    ): void {
        const step = Math.floor(t / ANIM_STEP_MS);
        for (const floor of this.floors.values()) {
            const shown = eligible(floor.group);
            floor.group.visible = shown;
            if (!shown) continue;
            let changed = floor.dirty;
            for (const cell of floor.cells.values()) {
                const v = inView(cell.box, floor.group);
                if (v !== cell.visible) {
                    cell.visible = v;
                    changed = true;
                }
            }
            if (changed) this.gather(floor);
            for (const b of floor.batches.values()) {
                b.mesh.visible = b.count > 0 && (!b.frame || step % b.frame.of === b.frame.step);
            }
        }
    }

    /** Whether a batch that changes frame every ANIM_STEP_MS is drawn. */
    get animating(): boolean {
        for (const f of this.floors.values()) {
            if (!f.group.visible) continue;
            for (const b of f.batches.values()) if (b.frame && b.count > 0) return true;
        }
        return false;
    }

    /** How many cells are set, how many batches the floors hold and draw, and the animated ones drawn, by key. */
    describe(): {cells: number; batches: number; drawn: number; animated: string[]} {
        let batches = 0;
        let drawn = 0;
        const animated: string[] = [];
        for (const f of this.floors.values()) {
            for (const [key, b] of f.batches) {
                batches++;
                const shown = f.group.visible && b.mesh.visible;
                if (shown) drawn++;
                if (shown && b.frame) animated.push(`${f.group.userData.plane as number}:${key}`);
            }
        }
        return {cells: this.cells, batches, drawn, animated};
    }

    /** Bytes the floors' buffers hold on the GPU: the models' vertices once, and every batch's instances. */
    get bytes(): number {
        let n = 0;
        for (const p of this.parts.values()) if (p) n += attributeBytes(p.attributes);
        for (const f of this.floors.values()) {
            for (const b of f.batches.values()) n += b.pos.array.byteLength + b.pid.array.byteLength;
        }
        return n;
    }

    /** Takes every floor out of the scene; the models' buffers stay until the context goes. */
    dispose(): void {
        for (const plane of [...this.floors.keys()]) this.dropPlane(plane);
        this.parts.clear();
    }

    private floor(plane: number): Floor {
        let f = this.floors.get(plane);
        if (!f) {
            const group = new THREE.Group();
            group.userData.plane = plane;
            group.userData.kind = "scenery";
            group.visible = false;
            this.scene.add(freezeTransform(group));
            this.floors.set(plane, (f = {group, batches: new Map(), cells: new Map(), dirty: false}));
        }
        return f;
    }

    // The instances of the cells in view, end to end in each batch's buffers.
    private gather(floor: Floor): void {
        floor.dirty = false;
        for (const b of floor.batches.values()) b.count = 0;
        for (const cell of floor.cells.values()) {
            if (!cell.visible) continue;
            for (const [batch, run] of cell.runs) {
                const b = need(floor.batches.get(batch), "a batch");
                (b.pos.array as Float32Array).set(run.pos, b.count * 4);
                (b.pid.array as Uint8Array).set(run.pid, b.count * 4);
                b.count += run.n;
            }
        }
        for (const b of floor.batches.values()) {
            b.geometry.instanceCount = b.count;
            uploadPrefix(b.pos, b.count * 4);
            uploadPrefix(b.pid, b.count * 4);
        }
    }

    private batch(
        floor: Floor,
        part: ModelPart,
        textured: boolean,
        translucent: boolean,
        frame: {step: number; of: number} | null,
    ): Batch {
        const material = this.materialFor(
            textured,
            translucent,
            (floor.group.userData.frame as 0 | 1 | undefined) ?? 0,
        );
        const b: Batch = {
            mesh: new THREE.Mesh(undefined, material),
            geometry: new THREE.InstancedBufferGeometry(),
            pos: new THREE.InstancedBufferAttribute(new Float32Array(0), 4),
            pid: new THREE.InstancedBufferAttribute(new Uint8Array(0), 4, true),
            total: 0,
            capacity: 0,
            count: 0,
            part,
            frame,
        };
        b.mesh.visible = false;
        floor.group.add(freezeTransform(b.mesh));
        this.grow(floor, b);
        return b;
    }

    // New buffers for the batch, room for twice what it holds; what they draw is gathered again.
    private grow(floor: Floor, b: Batch): void {
        if (b.capacity > 0) release(b.geometry, b.part);
        b.capacity = Math.max(MIN_CAPACITY, b.total * 2);
        b.count = 0;
        const geometry = new THREE.InstancedBufferGeometry();
        for (const [name, a] of Object.entries(b.part.attributes)) geometry.setAttribute(name, a);
        b.pos = new THREE.InstancedBufferAttribute(new Float32Array(b.capacity * 4), 4);
        b.pid = new THREE.InstancedBufferAttribute(new Uint8Array(b.capacity * 4), 4, true);
        b.pos.setUsage(THREE.DynamicDrawUsage);
        b.pid.setUsage(THREE.DynamicDrawUsage);
        geometry.setAttribute("instPos", b.pos);
        geometry.setAttribute("pickId", b.pid);
        geometry.instanceCount = 0;
        geometry.boundingSphere = EVERYWHERE;
        b.geometry = geometry;
        b.mesh.geometry = geometry;
        floor.dirty = true;
    }

    // Model `model`'s groups of one kind as one part; null for a model the library lacks or without that kind.
    private part(lib: ObjectLibrary, model: number, textured: boolean): ModelPart | null {
        const key = `${model}|${textured ? "t" : "f"}`;
        let part = this.parts.get(key);
        if (part !== undefined) return part;
        const groups = (lib.groupsForModel(model) ?? []).filter((g) => g.tex >= 0 === textured);
        const n = groups.reduce((a, g) => a + g.n, 0);
        part = null;
        if (n > 0) {
            const pos = new Float32Array(n * 3);
            const base = new Uint8Array(n * 3);
            const shadeLo = new Uint8Array(n * 4);
            const shadeHi = new Uint8Array(n * 4);
            const uv = textured ? new Int16Array(n * 2) : null;
            const layer = textured ? new Uint8Array(n) : null;
            let reach = 0;
            let minY = Infinity;
            let maxY = -Infinity;
            let v = 0;
            for (const g of groups) {
                for (let i = 0; i < g.n; i++, v++) {
                    const x = -g.pos[i * 3];
                    const y = -g.pos[i * 3 + 1];
                    const z = g.pos[i * 3 + 2];
                    pos[v * 3] = x;
                    pos[v * 3 + 1] = y;
                    pos[v * 3 + 2] = z;
                    reach = Math.max(reach, Math.hypot(x, z));
                    minY = Math.min(minY, y);
                    maxY = Math.max(maxY, y);
                    base.set(g.base.subarray(i * 3, i * 3 + 3), v * 3);
                    for (let d = 0; d < 4; d++) {
                        shadeLo[v * 4 + d] = g.shades[d][i];
                        shadeHi[v * 4 + d] = g.shades[d + 4][i];
                    }
                    if (uv && layer && g.uv) {
                        uv[v * 2] = g.uv[i * 2];
                        uv[v * 2 + 1] = g.uv[i * 2 + 1];
                        layer[v] = g.tex;
                    }
                }
            }
            const attributes: Record<string, THREE.BufferAttribute> = {
                position: new THREE.BufferAttribute(pos, 3),
                base: new THREE.BufferAttribute(base, 3, true),
                // Bytes, which the shader reads as the floats 0 to 255 they stand for.
                shadeLo: new THREE.BufferAttribute(shadeLo, 4),
                shadeHi: new THREE.BufferAttribute(shadeHi, 4),
            };
            if (uv && layer) {
                attributes.uv = new THREE.BufferAttribute(uv, 2);
                attributes.layer = new THREE.BufferAttribute(layer, 1);
            }
            part = {attributes, vertices: n, reach, minY, maxY};
        }
        this.parts.set(key, part);
        return part;
    }
}

// Frees a batch's own buffers and binding state, never the model's, which other batches draw.
function release(geometry: THREE.InstancedBufferGeometry, part: ModelPart): void {
    for (const name of Object.keys(part.attributes)) geometry.deleteAttribute(name);
    geometry.dispose();
}

function attributeBytes(attributes: Record<string, THREE.BufferAttribute>): number {
    let n = 0;
    for (const a of Object.values(attributes)) n += a.array.byteLength;
    return n;
}
