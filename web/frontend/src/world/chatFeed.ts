import type {WorldChatLine} from "./worldApi";
import type {WireChat} from "@livemap";

/** What a {@link ChatFeed} holds: its lines, oldest first, and which run of them they belong to. */
export interface ChatLines {
    lines: readonly WorldChatLine[];
    /** Changes when the feed is cleared or replaced: lines of one epoch are never of another's world. */
    epoch: number;
}

/**
 * The watched world's chat, the newest `cap` lines, outside any component: it takes every frame's lines as they land,
 * and its readers are told at most once an animation frame, however many frames landed in it.
 */
export class ChatFeed {
    private held: ChatLines = {lines: [], epoch: 0};
    private readonly listeners = new Set<() => void>();
    private frame = 0;

    constructor(readonly cap: number) {}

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

    /** A frame's lines, of tick `tick`: the ones past the newest held. */
    append(tick: number, lines: readonly WireChat[]): void {
        const prev = this.held.lines;
        const last = prev.length === 0 ? 0 : prev[prev.length - 1].seq;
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
        const all = prev.concat(fresh);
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
