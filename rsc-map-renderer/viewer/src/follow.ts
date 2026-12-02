import type {MapEntity} from "./api";
import {boundaryCentre, footCentre} from "./footprint.ts";
import {focusKey, type NpcFocus, type ResolvedNpc, type Selection} from "./npcFocus.ts";

/** Where the camera is to be: on an entity in the world, by the key the views draw it under, or held at a tile. */
export interface FollowTarget {
    /** The entity's key (`npc:<index>`, `pl:<id>`), or, for staff, a player's name; null while it is out of sight. */
    key: string | null;
    /** The tile, z absolute, the camera holds at while `key` is null; null when nothing is known of where it was. */
    held: {x: number; z: number} | null;
}

/**
 * What the camera follows for the followed selection: an NPC by its focus, live, or held at its ghost while it is dead
 * or respawning; a player while the world shows it, else held where it was last seen (in the wilderness, opted out,
 * or logged out, which the public cannot tell apart). `byName` follows a player by name, as staff's views name them.
 */
export function followTarget(a: {
    focus: NpcFocus | null;
    npc: ResolvedNpc | null;
    player: MapEntity | null;
    lastSeen: {x: number; z: number} | null;
    byName: boolean;
}): FollowTarget {
    if (a.focus) {
        if (a.npc?.live) return {key: focusKey(a.focus), held: null};
        return {key: null, held: a.npc ? {x: a.npc.x, z: a.npc.z} : a.lastSeen};
    }
    if (a.player) return {key: a.byName && a.player.name ? a.player.name : `pl:${a.player.serverIndex}`, held: null};
    return {key: null, held: a.lastSeen};
}

/**
 * Where a thing that never moves stands, for the camera to hold on, as its transport dot does: an object's
 * footprint's middle, a boundary's edge's middle, a pile's or a bare place's tile (z absolute); null for an NPC or a
 * player, which are followed as they move.
 */
export function stillTile(t: {
    kind: string;
    at?: {x: number; z: number} | null;
    foot?: {x0: number; z0: number; x1: number; z1: number} | null;
    dir?: number | null;
}): {x: number; z: number} | null {
    if (t.kind === "npc" || t.kind === "player" || t.kind === "bot") return null;
    if (t.foot) return footCentre(t.foot);
    if (t.kind === "boundary" && t.at && t.dir != null) return boundaryCentre(t.at.x, t.at.z, t.dir);
    return t.at ? {x: t.at.x, z: t.at.z} : null;
}

/**
 * Whether two selections are one thing, however each was picked: one NPC by its focus, one player by its id, or one
 * still thing of one kind at one anchor tile (a footprint's corner), of one definition unless it is a pile.
 */
export function sameSelected(a: Selection, b: Selection): boolean {
    if (a === b) return true;
    if (a.npc || b.npc) return a.npc != null && b.npc != null && focusKey(a.npc) === focusKey(b.npc);
    const s = a.thing;
    const t = b.thing;
    if (s.kind !== t.kind) return false;
    if (s.kind === "player") return s.serverIndex != null && s.serverIndex === t.serverIndex;
    const here = anchorOf(s);
    const there = anchorOf(t);
    return here != null && here.x === there?.x && here.z === there.z && (s.kind === "item" || s.npcId === t.npcId);
}

const anchorOf = (t: {at?: {x: number; z: number} | null; foot?: {x0: number; z0: number} | null}) =>
    t.at ?? (t.foot ? {x: t.foot.x0, z: t.foot.z0} : null);
