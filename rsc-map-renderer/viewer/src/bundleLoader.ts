import type {ParsedCell} from "./cellParse";

/** A cell file's kind, by the number a bundle's index gives it; the bake writes no kind 3. */
export const CELL_KINDS = ["terrain", "walls", "roofs", "scenery", "walls1", "roofs1", "walls2", "roofs2"] as const;

/**
 * Asks the worker for one bundle: its absolute URL, its size unpacked, to size the buffer once, the world's width in
 * units and the bot-tile corner `[a, b, botX0, botZ0]` of each of its cells, to place them; with `cancel`, to stop one
 * it was asked for, which then ends with an error.
 */
export interface BundleRequest {
    url: string;
    rawBytes: number;
    worldWidthUnits?: number;
    corners?: [number, number, number, number][];
    cancel?: boolean;
}

/**
 * The cells of one bundle that have arrived since the last message, each parsed, its arrays transferred; a cell with
 * no corner in the request is left out. `done` ends the bundle, with `error` when it failed part way; the cells
 * already sent stay good.
 */
export interface BundleCells {
    url: string;
    cells: {a: number; b: number; kind: number; cell: ParsedCell}[];
    done: boolean;
    error?: string;
}

/**
 * Fetches, unpacks and parses mesh bundles on a worker and hands their cells to `onCells` as they arrive, so a slow or
 * busy page neither stalls the download nor waits for a whole bundle before building. The worker starts on
 * {@link prepare} or the first load, and again on a load after it failed; {@link dispose} stops it and anything in
 * flight.
 */
export class BundleLoader {
    private worker: Worker | null = null;
    private readonly pending = new Set<string>();

    constructor(private readonly onCells: (msg: BundleCells) => void) {}

    /** Starts the worker ahead of the first load, so its script has arrived by then. */
    prepare(): void {
        if (!this.worker) this.start();
    }

    load(url: string, rawBytes: number, worldWidthUnits: number, corners: [number, number, number, number][]): void {
        this.prepare();
        this.pending.add(url);
        this.worker?.postMessage({url, rawBytes, worldWidthUnits, corners} satisfies BundleRequest);
    }

    private start(): void {
        this.worker = new Worker(new URL("./bundleWorker.ts", import.meta.url), {type: "module"});
        this.worker.onmessage = (e: MessageEvent<BundleCells>) => {
            if (e.data.done) this.pending.delete(e.data.url);
            this.onCells(e.data);
        };
        // A worker that cannot run fails every bundle it was given, and the next load starts a new one.
        this.worker.onerror = (e) => {
            const error = e.message || "the bundle worker failed";
            this.dispose();
            for (const u of [...this.pending]) {
                this.pending.delete(u);
                this.onCells({url: u, cells: [], done: true, error});
            }
        };
    }

    cancel(url: string): void {
        if (this.pending.has(url)) this.worker?.postMessage({url, rawBytes: 0, cancel: true} satisfies BundleRequest);
    }

    dispose(): void {
        this.worker?.terminate();
        this.worker = null;
    }
}
