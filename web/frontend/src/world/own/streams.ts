/**
 * A map link's owner streams (docs/2026-11-24-world-map.md §7.5), by the slot of the INTEREST name each is for: OWN
 * kind 0 seeds a slot's view, kind 1 is a tick's bytes, kind 2 ends it. No decoder of the server's or the clients' is
 * shared here: the server writes these packets and reads none of them, the clients are Java of their own, and the
 * renderer's live map reads the world feed's frames; so each view encoding has its reader in this directory.
 */

import {decodeAuthentic} from "./authentic.ts";
import {decodeCustom} from "./custom.ts";
import {decodeRetro} from "./retro.ts";
import type {ItemLookup} from "./client.ts";
import {decode235} from "./rev235.ts";
import {readSeed} from "./seed.ts";
import {type Decoder, type OwnView, VIEW_235, VIEW_AUTHENTIC, VIEW_CUSTOM, VIEW_RETRO} from "./view.ts";

export const SEED = 0;
export const BYTES = 1;
export const ENDED = 2;

export function decoderOf(view: number): Decoder {
    switch (view) {
        case VIEW_CUSTOM:
            return decodeCustom;
        case VIEW_AUTHENTIC:
            return decodeAuthentic;
        case VIEW_235:
            return decode235;
        case VIEW_RETRO:
            return decodeRetro;
        default:
            throw new Error(`no view encoding ${view}`);
    }
}

/** What an OWN frame did to its slot. */
export type Landed = "changed" | "ended" | "failed" | "ignored";

export class OwnStreams {
    private readonly views = new Map<number, {view: OwnView; decoder: Decoder; tickOffset: number}>();
    private items: ItemLookup | null;
    /** Told of each view as its seed is read, before its first tick: what follows a stream from its start. */
    onSeed: ((slot: number, view: OwnView) => void) | null = null;

    /** `items`: the realm's item definitions, which the client states' amounts are read by; null until they are at hand. */
    constructor(items: ItemLookup | null = null) {
        this.items = items;
    }

    /** The realm's item definitions, now at hand: each view's client state reads what waited for them. */
    setItems(items: ItemLookup): void {
        this.items = items;
        for (const [slot, held] of this.views) {
            try {
                held.view.setItems(items);
            } catch {
                this.views.delete(slot);
            }
        }
    }

    /** The views held, by slot, each with the public tick its last tick landed at less its own count of ticks. */
    all(): ReadonlyMap<number, {view: OwnView; tickOffset: number}> {
        return this.views;
    }

    view(slot: number): OwnView | null {
        return this.views.get(slot)?.view ?? null;
    }

    /**
     * An OWN frame's payload: `uv slot`, `u8 kind`, then the seed or the tick's bytes; `publicTick` is the world feed's
     * tick it lands at, if one is known.
     */
    frame(payload: Uint8Array, publicTick: number | null = null): {slot: number; landed: Landed} {
        let at = 0;
        let slot = 0;
        let scale = 1;
        for (;;) {
            if (at >= payload.length) return {slot: -1, landed: "ignored"};
            const c = payload[at++];
            slot += (c & 0x7f) * scale;
            if (c < 0x80) break;
            scale *= 0x80;
        }
        if (at >= payload.length) return {slot, landed: "ignored"};
        const kind = payload[at++];
        const body = payload.subarray(at);
        const landed = this.land(slot, kind, body);
        const held = landed === "changed" ? this.views.get(slot) : undefined;
        if (held) held.tickOffset = (publicTick ?? held.view.tick) - held.view.tick;
        return {slot, landed};
    }

    land(slot: number, kind: number, body: Uint8Array): Landed {
        if (kind === ENDED) {
            return this.views.delete(slot) ? "ended" : "ignored";
        }
        if (kind === SEED) {
            try {
                const view = readSeed(body, this.items);
                this.views.set(slot, {view, decoder: decoderOf(view.layout.view), tickOffset: 0});
                this.onSeed?.(slot, view);
                return "changed";
            } catch {
                this.views.delete(slot);
                return "failed";
            }
        }
        if (kind !== BYTES) return "ignored";
        const held = this.views.get(slot);
        if (!held) return "ignored";
        try {
            held.view.apply(body, held.decoder);
            return "changed";
        } catch {
            this.views.delete(slot);
            return "failed";
        }
    }

    clear(): void {
        this.views.clear();
    }
}
