// The lab's world: the real game's world (module.ts), booted in lockstep, its characters set up through the test
// capability, and the lab's calls on them made at a tick boundary. Its bots are the hosted engine's (engine.ts), on the
// world's engine link.
import type {ClientFlags} from "../../../world/stock/model.ts";
import type {Realm} from "../lang/api.ts";
import type {StaffEdit} from "../../../staff/api.ts";
import type {ServerTraits, WorldExports} from "./module.ts";
import type {Looks, Respawning} from "./protocol.ts";

/** A game tick, ms. */
export const TICK_MS = 640;

/**
 * A character the lab sets up before its login (the sandbox's `Character`): where it stands, its levels, items and quest
 * stages, the quest points they give stored with them.
 */
export interface Setup {
    name: string;
    password?: string;
    /** The group: 10 a player's, 1 an admin's. */
    group?: number;
    x: number;
    y: number;
    /** By skill index. */
    levels?: Record<number, number>;
    /** Item ids and amounts, an inventory item worn when `w`: in the equipment tab of a world with one. */
    inventory?: {id: number; amount: number; w?: boolean}[];
    bank?: {id: number; amount: number}[];
    /** By quest id, a stage: below 0 a quest done. */
    quests?: Record<number, number>;
}

function characterText(s: Setup, password: string): string {
    const items = (xs: {id: number; amount: number; w?: boolean}[]) =>
        xs.map((i) => `${i.id}:${i.amount}${i.w ? ":w" : ""}`).join(",");
    return [
        `username=${s.name}`,
        `password=${password}`,
        `group=${s.group ?? 10}`,
        `x=${s.x}`,
        `y=${s.y}`,
        `level=${Object.entries(s.levels ?? {})
            .map(([k, v]) => `${k}:${v}`)
            .join(",")}`,
        `inventory=${items(s.inventory ?? [])}`,
        `bank=${items(s.bank ?? [])}`,
        `quests=${Object.entries(s.quests ?? {})
            .map(([k, v]) => `${k}:${v}`)
            .join(",")}`,
    ].join("\n");
}

export interface LogLine {
    tick: number;
    /** Its place among every line logged. */
    n: number;
    text: string;
    /** A server message the client shows; else the lab's own note. */
    server: boolean;
    /** A "no route" whose route hint the engine keeps (`Engine.hint`): its number, and its ends. */
    hint?: {n: number; from: {x: number; y: number}; to: {x: number; y: number}};
}

/** What the world made of a lab call on a character: its line, if it has one, or why it refused it. */
export interface Made {
    line: string | null;
    refused: string | null;
}

/** An NPC of the world: its server index, its id, where it stands, and its spawn. */
export interface PlacedNpc {
    index: number;
    id: number;
    x: number;
    y: number;
    sx: number;
    sy: number;
}

/** A shop's definition: its rates, and its items' ids and base stock. */
export interface ShopDef {
    general: boolean;
    buy: number;
    sell: number;
    sensitivity: number;
    items: [number, number][];
}

/** What opens a shop or the bank (Sandbox.labOpeners): each keeper with the shops its talk may open, each banker. */
export interface Openers {
    shops: (PlacedNpc & {plugin: string; shops: ShopDef[]})[];
    bankers: (PlacedNpc & {inBank: boolean})[];
}

function madeOf(json: string): Made {
    const m = JSON.parse(json) as {line?: string; refused?: string};
    return {line: m.line ?? null, refused: m.refused ?? null};
}

/** The lab's world. One world a module: the module's exports are its only way in. */
export class LabWorld {
    readonly world: WorldExports;
    readonly realm: Realm;
    readonly flags: ClientFlags;
    /** The world's rules, for the lab's tests to hold the engine's to. */
    readonly traits: ServerTraits;

    private constructor(world: WorldExports, realm: Realm) {
        this.world = world;
        this.realm = realm;
        this.flags = JSON.parse(world.clientFlags()) as ClientFlags;
        this.traits = JSON.parse(world.serverTraits()) as ServerTraits;
    }

    /**
     * Boots `conf` of `bundle`, `realm`'s, in `world`, a module loaded and not yet booted, in lockstep, so that it ticks
     * when told to, its clock counting those ticks from a fixed origin, so that nothing it does reads the host's, and
     * keeping no digest of its ticks, which costs a lab world about half its tick, its NPCs far from every player asleep
     * (`npc_sleep`), caught up on their idle walking as one comes near; `overrides` its settings past those
     * (`digest: "true"` for a world whose digest is read).
     */
    static async boot(
        world: WorldExports,
        realm: Realm,
        bundle: Uint8Array,
        conf: string,
        overrides: Record<string, string> = {},
    ): Promise<LabWorld> {
        const lines = Object.entries({
            lockstep: "true",
            boot_seed: "1",
            clock_origin: "1735689600000",
            digest: "false",
            npc_sleep: "true",
            ...overrides,
        })
            .map(([k, v]) => `${k}=${v}`)
            .join("\n");
        await world.boot(new Int8Array(bundle.buffer, bundle.byteOffset, bundle.byteLength), conf, lines);
        return new LabWorld(world, realm);
    }

    /** A character set up as `s` says, for its login, its `token` its hosted token: false for a name refused. */
    character(s: Setup, token: string): boolean {
        this.world.character(characterText(s, s.password ?? "lab"));
        return this.world.hostedToken(s.name, token);
    }

    /**
     * The world's calls on a character from outside any client, each made at once, at this tick boundary, under the
     * test capability: `edit`, a staff edit made to the character `name` plays as the website's are made.
     */
    async edit(name: string, edit: StaffEdit): Promise<Made> {
        return madeOf(await this.world.labEdit(name, JSON.stringify(edit)));
    }

    /** The character `name` plays killed: `::kill`'s death, with no opponent, so its drops are nobody's. */
    async kill(name: string): Promise<Made> {
        return madeOf(await this.world.labKill(name));
    }

    /** NPC `id` spawned at a tile as `::spawnnpc` spawns one: wandering within `radius` of it, gone after `minutes`. */
    async spawnNpc(id: number, x: number, y: number, radius: number, minutes: number): Promise<Made> {
        return madeOf(await this.world.labSpawnNpc(id, x, y, radius, minutes));
    }

    /** The NPC at `index` killed as a killer that is no player's kills one: no drops, its respawn counting down. */
    async killNpc(index: number): Promise<Made> {
        return madeOf(await this.world.labKillNpc(index));
    }

    /** The NPC at `index`, waiting to respawn, respawned now. */
    async respawnNpc(index: number): Promise<Made> {
        return madeOf(await this.world.labRespawnNpc(index));
    }

    /** The NPCs waiting to respawn. */
    async respawns(): Promise<Respawning[]> {
        return JSON.parse(await this.world.labRespawns()) as Respawning[];
    }

    /** What opens a shop or the bank in the world, as its content says to the character `name` plays. */
    async openers(name: string): Promise<Openers> {
        return JSON.parse(await this.world.labOpeners(name)) as Openers;
    }

    /** Each player's look as the world shows it now, by server index. */
    async looks(): Promise<Looks> {
        const rows = JSON.parse(await this.world.labLooks()) as {index: number; look: string; worn: string | null}[];
        return new Map(rows.map((r) => [r.index, {appearance: r.look, worn: r.worn}]));
    }
}
