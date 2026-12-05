import * as THREE from "three";

interface Region {
    key: string;
    plane: number;
    kind: string;
    /** The cells' own groups, by cell key: kept out of the scene, their geometry what a rebuild merges. */
    cells: Map<string, THREE.Group>;
    /** In the scene: one mesh per material, over every cell of the region. */
    group: THREE.Group | null;
    /** Geometries the region made, and disposes on a rebuild. */
    owned: THREE.BufferGeometry[];
    /** When a cell of it last changed, in ms of `performance.now()`. */
    changedAt: number;
    /** Cells after which the region is whole: it then drops its cells' geometry and never rebuilds; 0 never. */
    sealAt: number;
    /** Whole and merged: its cells are gone and only its drawn copy, on the GPU, is left. */
    sealed: boolean;
}

/** Frees an attribute's array once the GPU has it: a region's geometry is only ever drawn, never read back. */
function releaseArray(this: THREE.BufferAttribute): void {
    (this as {array: unknown}).array = null;
}

/**
 * Cell groups drawn as regions: each region's cells merged into one mesh per material, so the world draws in a few
 * hundred calls rather than a few thousand. A cell is added with the region it belongs to and stays the caller's
 * (its geometry is copied at each rebuild, never drawn or disposed here, so the caller may free it once the cell is
 * removed); a change marks its region, and {@link flush} rebuilds the marked ones. The cells' groups must sit at identity, their geometry in world space. A region group carries its
 * cells' `plane` and `kind` in its userData, and is what the caller shows, hides, culls and moves.
 *
 * A region's merged geometry keeps no copy of its arrays once uploaded, so its meshes cannot be ray-cast or uploaded
 * again on a restored context. A region added to with `sealAt` takes its cells: once it holds that many and has
 * merged them, it lets go of them, and it must never be added to or removed from again, only dropped whole.
 */
export class CellBatches {
    private readonly regions = new Map<string, Region>();
    private readonly regionOf = new Map<string, Region>();
    private readonly dirty = new Set<Region>();

    constructor(private readonly scene: THREE.Scene) {}

    /** Adds or replaces cell `key` in region `region`, of `plane` and `kind`; `sealAt` as the class says. */
    add(key: string, group: THREE.Group, region: string, plane: number, kind: string, sealAt = 0): void {
        this.remove(key);
        let r = this.regions.get(region);
        if (!r) {
            r = {
                key: region,
                plane,
                kind,
                cells: new Map(),
                group: null,
                owned: [],
                changedAt: 0,
                sealAt,
                sealed: false,
            };
            this.regions.set(region, r);
        }
        if (r.sealed) throw new Error(`cell ${key} added to sealed region ${region}`);
        r.cells.set(key, group);
        this.regionOf.set(key, r);
        r.changedAt = performance.now();
        this.dirty.add(r);
    }

    /** Takes cell `key` out of its region; its group is the caller's again. */
    remove(key: string): void {
        const r = this.regionOf.get(key);
        if (!r) return;
        if (r.sealed) throw new Error(`cell ${key} removed from sealed region ${r.key}`);
        r.cells.delete(key);
        this.regionOf.delete(key);
        r.changedAt = performance.now();
        this.dirty.add(r);
    }

    /** Whether a change waits for {@link flush}. */
    get pending(): boolean {
        return this.dirty.size > 0;
    }

    /** Whether a region added to with `sealAt` waits for {@link flush}. */
    get staticPending(): boolean {
        for (const r of this.dirty) if (r.sealAt > 0) return true;
        return false;
    }

    /**
     * Rebuilds changed regions until `budgetMs` is spent, leaving those changed within the last `quietMs`, which more
     * cells are likely on their way to, unless they hold every cell their `sealAt` says; true when none is left.
     */
    flush(budgetMs: number, quietMs = 0): boolean {
        const start = performance.now();
        for (const r of this.dirty) {
            const whole = r.sealAt > 0 && r.cells.size >= r.sealAt;
            if (!whole && start - r.changedAt < quietMs) continue;
            this.dirty.delete(r);
            const t = performance.now();
            this.rebuild(r);
            this.rebuilds++;
            const ms = performance.now() - t;
            this.slowestMs = Math.max(this.slowestMs, ms);
            this.slowestByKind[r.kind] = Math.max(this.slowestByKind[r.kind] ?? 0, ms);
            if (performance.now() - start >= budgetMs) break;
        }
        return this.dirty.size === 0;
    }

    /** The longest one region's rebuild has taken, in ms, and how many rebuilds there have been. */
    slowestMs = 0;
    rebuilds = 0;
    /** The longest rebuild by region kind, in ms. */
    readonly slowestByKind: Record<string, number> = {};

    /** Every region's group in the scene. */
    *groups(): IterableIterator<THREE.Group> {
        for (const r of this.regions.values()) if (r.group) yield r.group;
    }

    /** Frees every region of `plane` with its cells, as though none had been added. */
    dropPlane(plane: number): void {
        for (const r of [...this.regions.values()]) {
            if (r.plane !== plane) continue;
            this.clear(r);
            this.regions.delete(r.key);
            this.dirty.delete(r);
        }
        for (const [key, r] of [...this.regionOf]) if (r.plane === plane) this.regionOf.delete(key);
    }

    /** Bytes of geometry the regions drew, by kind: what they hold on the GPU. */
    readonly bytesByKind: Record<string, number> = {};

    /** Draws and frees every region; the cells' groups stay the caller's. */
    dispose(): void {
        for (const r of this.regions.values()) this.clear(r);
        this.regions.clear();
        this.regionOf.clear();
        this.dirty.clear();
    }

    private clear(r: Region): void {
        if (r.group) this.scene.remove(r.group);
        for (const g of r.owned) {
            this.bytesByKind[r.kind] -= (g.userData.bytes as number | undefined) ?? 0;
            g.dispose();
        }
        r.owned = [];
        r.group = null;
    }

    private rebuild(r: Region): void {
        const visible = r.group?.visible ?? false;
        this.clear(r);
        if (r.cells.size === 0) {
            this.regions.delete(r.key);
            return;
        }
        const byMaterial = new Map<THREE.Material, THREE.BufferGeometry[]>();
        for (const cell of r.cells.values()) {
            for (const child of cell.children) {
                if (!(child instanceof THREE.Mesh)) continue;
                const mesh = child as THREE.Mesh;
                const m = mesh.material as THREE.Material;
                let list = byMaterial.get(m);
                if (!list) byMaterial.set(m, (list = []));
                list.push(mesh.geometry);
            }
        }
        const group = new THREE.Group();
        group.userData.plane = r.plane;
        group.userData.kind = r.kind;
        group.userData.region = true;
        // Always copies: a cell's own geometry is the caller's to free as soon as it takes the cell out, while the
        // region may still draw until its rebuild.
        for (const [material, all] of byMaterial) {
            for (const geos of runsOf16Bits(all)) {
                const merged = mergeGeometries(geos);
                for (const g of merged ? [merged] : geos.map((g) => g.clone())) {
                    if (!merged) setBounds(g);
                    g.userData.bytes = geometryBytes(g);
                    this.bytesByKind[r.kind] = (this.bytesByKind[r.kind] ?? 0) + (g.userData.bytes as number);
                    for (const a of Object.values(g.attributes)) (a as THREE.BufferAttribute).onUpload(releaseArray);
                    g.index?.onUpload(releaseArray);
                    r.owned.push(g);
                    group.add(new THREE.Mesh(g, material));
                }
            }
        }
        if (r.sealAt > 0 && r.cells.size >= r.sealAt) {
            r.sealed = true;
            r.cells.clear();
        }
        group.visible = visible;
        group.matrixAutoUpdate = false;
        group.updateMatrixWorld(true);
        for (const c of group.children) c.matrixAutoUpdate = false;
        r.group = group;
        this.scene.add(group);
    }
}

/**
 * Indexed `geos` in runs of at most 65535 vertices, in order, which merge with 16-bit indices (WebGL 2 keeps 65535 to
 * restart a strip): two bytes an index saved, for a draw call a run. Unindexed ones, which have no indices, in one run.
 */
function runsOf16Bits(geos: readonly THREE.BufferGeometry[]): THREE.BufferGeometry[][] {
    if (geos[0].index === null) return [[...geos]];
    const runs: THREE.BufferGeometry[][] = [];
    let run: THREE.BufferGeometry[] = [];
    let vertices = 0;
    for (const g of geos) {
        const n = g.attributes.position.count;
        if (run.length > 0 && vertices + n > 0xffff) {
            runs.push(run);
            run = [];
            vertices = 0;
        }
        run.push(g);
        vertices += n;
    }
    if (run.length > 0) runs.push(run);
    return runs;
}

/**
 * The geometries as one: each attribute's arrays end to end and, when they are indexed, the indices offset by the
 * vertices before them, in 16 bits while they fit. Null when they do not share one set of attributes, each of one
 * array type and item size, or some are indexed and some not.
 */
export function mergeGeometries(geos: readonly THREE.BufferGeometry[]): THREE.BufferGeometry | null {
    const names = Object.keys(geos[0].attributes).sort();
    const indexed = geos[0].index !== null;
    let vertices = 0;
    let indices = 0;
    for (const g of geos) {
        const own = Object.keys(g.attributes).sort();
        if (own.length !== names.length || own.some((n, i) => n !== names[i])) return null;
        if ((g.index !== null) !== indexed) return null;
        vertices += g.attributes.position.count;
        indices += g.index?.count ?? 0;
    }
    const out = new THREE.BufferGeometry();
    for (const name of names) {
        const first = geos[0].attributes[name] as THREE.BufferAttribute;
        const Ctor = first.array.constructor as new (n: number) => THREE.TypedArray;
        const array = new Ctor(vertices * first.itemSize);
        let at = 0;
        for (const g of geos) {
            const a = g.attributes[name] as THREE.BufferAttribute;
            if (a.itemSize !== first.itemSize || a.normalized !== first.normalized || a.array.constructor !== Ctor) {
                return null;
            }
            array.set(a.array, at);
            at += a.array.length;
        }
        out.setAttribute(name, new THREE.BufferAttribute(array, first.itemSize, first.normalized));
    }
    if (indexed) {
        const index = vertices > 0xffff ? new Uint32Array(indices) : new Uint16Array(indices);
        let at = 0;
        let base = 0;
        for (const g of geos) {
            const src = g.index?.array ?? [];
            for (let i = 0; i < src.length; i++) index[at + i] = src[i] + base;
            at += src.length;
            base += g.attributes.position.count;
        }
        out.setIndex(new THREE.BufferAttribute(index, 1));
    }
    setBounds(out);
    return out;
}

/** Bytes of `geo`'s arrays, which it holds until uploaded and the GPU after. */
function geometryBytes(geo: THREE.BufferGeometry): number {
    let n = geo.index?.array.byteLength ?? 0;
    for (const a of Object.values(geo.attributes)) n += (a as THREE.BufferAttribute).array.byteLength;
    return n;
}

/**
 * The geometry's bounding box from its positions in one pass over the array, and the sphere around that box: what
 * three's own two passes through the attribute's accessors give, but for a sphere that may be a little larger, which
 * only frustum culling reads (nothing ray-casts a region).
 */
function setBounds(geo: THREE.BufferGeometry): void {
    const pos = geo.attributes.position as THREE.BufferAttribute;
    const a = pos.array;
    const stride = pos.itemSize;
    if (pos.normalized || stride < 3 || a.length === 0) {
        geo.computeBoundingBox();
        geo.computeBoundingSphere();
        return;
    }
    let x0 = Infinity;
    let y0 = Infinity;
    let z0 = Infinity;
    let x1 = -Infinity;
    let y1 = -Infinity;
    let z1 = -Infinity;
    for (let i = 0; i < a.length; i += stride) {
        const x = a[i];
        const y = a[i + 1];
        const z = a[i + 2];
        if (x < x0) x0 = x;
        if (x > x1) x1 = x;
        if (y < y0) y0 = y;
        if (y > y1) y1 = y;
        if (z < z0) z0 = z;
        if (z > z1) z1 = z;
    }
    const box = new THREE.Box3(new THREE.Vector3(x0, y0, z0), new THREE.Vector3(x1, y1, z1));
    geo.boundingBox = box;
    geo.boundingSphere = box.getBoundingSphere(new THREE.Sphere());
}
