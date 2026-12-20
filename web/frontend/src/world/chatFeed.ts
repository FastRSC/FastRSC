import type {WorldChatLine} from "./worldApi";
import type {WireChat} from "@rsc-map-renderer/livemap";

/** What a {@link ChatFeed} holds: its lines, oldest first, and which run of them they belong to. */
export interface ChatLines {
    lines: readonly WorldChatLine[];
    /** Changes when the feed is cleared or replaced: lines of one epoch are never of another's world. */
    epoch: number;
}

/** A line of a character's own stream (§7.5): one its client shows in its chat box. */
export interface StreamLine {
    kind: "public" | "quest";
    from: string;
    text: string;
}

/** How long a stream's public line and the world's line of the same words stand for one another, ms. */
export const SAME_LINE_MS = 10_000;

/** A sender's name as `ChatLine.name` folds it. */
const fold = (n: string) =>
    n
        .toLowerCase()
        .replace(/[^a-z0-9]/g, " ")
        .trim();

/** A line's words alone: the codes clients are sent chat in keep the letters and digits, if not their case or marks. */
const words = (t: string) => t.toLowerCase().replace(/[^a-z0-9]/g, "");

const sameLine = (a: {from: string; text: string}, b: {from: string; text: string}) =>
    fold(a.from) === fold(b.from) && words(a.text) === words(b.text);

/**
 * The watched world's chat, the newest `cap` lines, outside any component: it takes every frame's lines as they land,
 * and its readers are told at most once an animation frame, however many frames landed in it.
 */
export class ChatFeed {
    private held: ChatLines = {lines: [], epoch: 0};
    private readonly listeners = new Set<() => void>();
    private frame = 0;
    /** The stream lines among those held, which a world line of the same words takes the place of. */
    private readonly fromStreams = new WeakSet<WorldChatLine>();
    /** The stream lines numbered after the world line of seq {@link streamBase}: each one's seq is that and a fraction. */
    private streamSeq = 0;
    private streamBase = -1;

    readonly cap: number;

    constructor(cap: number) {
        this.cap = cap;
    }

    readonly subscribe = (listener: () => void): (() => void) => {
        this.listeners.add(listener);
        return () => {
            this.listeners.delete(listener);
        };
    };

    readonly snapshot = (): ChatLines => this.held;

    /** A world's history: in place of every line held. */
    replace(lines: readonly WorldChatLine[]): void {
        this.held = {lines: lines.slice(-this.cap), epoch: this.held.epoch + 1};
        this.changed();
    }

    /**
     * A frame's lines, of tick `tick`: the ones past the newest of the world's held. A public line takes the place of a
     * stream's line of its sender and words held.
     */
    append(tick: number, lines: readonly WireChat[]): void {
        let prev = this.held.lines;
        let last = 0;
        for (let i = prev.length - 1; i >= 0; i--) {
            if (!this.fromStreams.has(prev[i])) {
                last = prev[i].seq;
                break;
            }
        }
        const fresh: WorldChatLine[] = [];
        for (const l of lines) {
            if (l.seq <= last) continue;
            fresh.push({
                seq: l.seq,
                tick,
                at: l.at,
                kind: l.kind as WorldChatLine["kind"],
                from: l.from,
                fromIndex: l.index,
                to: l.to,
                text: l.text,
                distant: l.distant,
            });
        }
        if (fresh.length === 0) return;
        const stood = prev.filter(
            (h) =>
                this.fromStreams.has(h) &&
                h.kind === "public" &&
                fresh.some((f) => f.kind === "public" && Math.abs(f.at - h.at) <= SAME_LINE_MS && sameLine(f, h)),
        );
        if (stood.length > 0) prev = prev.filter((h) => !stood.includes(h));
        this.put(prev.concat(fresh));
    }

    /**
     * A character's stream's lines (§7.5) at `at`, epoch ms: those the world's chat does not hold already, nor another
     * character's stream, within {@link SAME_LINE_MS}.
     */
    appendStream(tick: number, at: number, lines: readonly StreamLine[]): void {
        const prev = this.held.lines;
        const fresh: WorldChatLine[] = [];
        for (const l of lines) {
            const dup = (h: WorldChatLine) =>
                h.kind === l.kind && Math.abs(at - h.at) <= SAME_LINE_MS && sameLine(h, l);
            if (prev.some(dup) || fresh.some(dup)) continue;
            const base = prev.length === 0 ? 0 : Math.floor(prev[prev.length - 1].seq);
            if (base !== this.streamBase) {
                this.streamBase = base;
                this.streamSeq = 0;
            }
            const line: WorldChatLine = {
                seq: base + ++this.streamSeq / 1e6,
                tick,
                at,
                kind: l.kind,
                from: l.from,
                fromIndex: -1,
                to: null,
                text: l.text,
                distant: false,
            };
            this.fromStreams.add(line);
            fresh.push(line);
        }
        if (fresh.length > 0) this.put(prev.concat(fresh));
    }

    private put(all: readonly WorldChatLine[]): void {
        this.held = {lines: all.length > this.cap ? all.slice(all.length - this.cap) : all, epoch: this.held.epoch};
        this.changed();
    }

    clear(): void {
        if (this.held.lines.length === 0) return;
        this.held = {lines: [], epoch: this.held.epoch + 1};
        this.changed();
    }

    private changed(): void {
        if (this.frame !== 0 || this.listeners.size === 0) return;
        this.frame = requestAnimationFrame(() => {
            this.frame = 0;
            for (const l of this.listeners) l();
        });
    }
}
