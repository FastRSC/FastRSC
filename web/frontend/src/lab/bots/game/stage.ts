// The lab's world staged for its tests and the runtime's corpus: actors (async functions) that each wait for the next
// tick, the world ticking once every actor waits; characters logged in a few a tick; and what is done to a bot from
// outside its own client, the world's lab calls (LabWorld.edit, kill, spawnNpc), each made at the next tick boundary.
import {checkTables} from "./viewTables.ts";
import type {StaffEdit} from "../../../staff/api.ts";
import {walkCommand} from "../../../world/play/walk.ts";
import type {LabBot, LabWorld, Made, Setup} from "./lab.ts";

/** A mugger: an aggressive NPC (NpcDefs.json, id 21) that fights a low-levelled character on sight. */
export const MUGGER = 21;
const COINS = 10;
/** How long an NPC an attack spawns stays, in minutes, fought or not. */
const SPAWN_MINUTES = 5;
/** Logins a tick: the world takes a few each tick and drops the rest (`max_logins_per_server_per_tick`). */
const LOGINS_A_TICK = 3;

type Waiter = () => void;

/** A call on the world for the next tick boundary: what it does, and who waits on the tick after it. */
interface Order {
    make: () => Promise<void>;
    done: Waiter | null;
}

export class Stage {
    readonly world: LabWorld;
    /** The actors running, and those waiting on the loop. */
    private live = 0;
    private waiting: Waiter[] = [];
    private pending = 0;
    private joining: {setup: Setup; done: (b: LabBot) => void}[] = [];
    private entering: {bot: LabBot; done: (b: LabBot) => void}[] = [];
    private orders: Order[] = [];
    /**
     * Where the world's tables part from its bots' clients, by kind and how, once a tick for each bot logged in
     * (`checkTables`), and the views checked; null when not asked for.
     */
    tableChecks: {views: number; parted: Map<string, number>; samples?: Map<string, string[]>} | null = null;

    private constructor(world: LabWorld) {
        this.world = world;
    }

    /** `world` staged. */
    static of(world: LabWorld): Promise<Stage> {
        return Promise.resolve(new Stage(world));
    }

    /** Runs the actors together until each has returned. */
    async act(...actors: (() => Promise<void>)[]): Promise<void> {
        const failures: unknown[] = [];
        for (const a of actors) {
            this.live++;
            void a()
                .catch((e: unknown) => failures.push(e))
                .finally(() => this.live--);
        }
        for (;;) {
            // Every actor runs on to its next wait or its end before the world moves.
            await new Promise((r) => setImmediate(r));
            if (failures.length > 0) throw failures[0];
            if (this.live === 0) return;
            if (this.waiting.length + this.pending < this.live) continue;
            await this.tick();
        }
    }

    private async tick(): Promise<void> {
        for (const j of this.joining.splice(0, LOGINS_A_TICK)) {
            this.entering.push({bot: this.world.join(j.setup), done: j.done});
        }
        const orders = this.orders.splice(0);
        for (const o of orders) await o.make();
        await this.world.tick();
        if (this.tableChecks !== null) {
            const tables = this.world.tables.get();
            for (const b of this.world.bots) {
                const v = b.client.view;
                if (v === null || !b.client.loggedIn) continue;
                this.tableChecks.views++;
                for (const p of checkTables(v, tables)) {
                    const side = {
                        client: "the client's alone",
                        tables: "the tables' alone",
                        server: "the server's test held back",
                    }[p.side];
                    const k = `${p.kind}: ${side}, ${p.inside ? "inside" : "outside"} the rule`;
                    this.tableChecks.parted.set(k, (this.tableChecks.parted.get(k) ?? 0) + 1);
                    const samples = this.tableChecks.samples;
                    const l = samples?.get(k) ?? [];
                    if (samples !== undefined && l.length < 12) {
                        l.push(
                            `tick ${String(b.client.tick)} bot ${String(v.self.index)} at ${String(v.self.x)},${String(v.self.y)}: ${p.thing}`,
                        );
                        samples.set(k, l);
                    }
                }
            }
        }
        const waiters = this.waiting.splice(0);
        this.entering = this.entering.filter((e) => {
            if (!e.bot.client.loggedIn || e.bot.client.view === null) return true;
            e.done(e.bot);
            return false;
        });
        for (const o of orders) o.done?.();
        for (const w of waiters) w();
    }

    /** Something the loop does for an actor, which waits on it meanwhile. */
    private wait<T>(start: (done: (v: T) => void) => void): Promise<T> {
        this.pending++;
        return new Promise<T>((resolve) => {
            start((v) => {
                this.pending--;
                resolve(v);
            });
        });
    }

    /** After the next tick. */
    next(): Promise<void> {
        return new Promise<void>((resolve) => this.waiting.push(resolve));
    }

    async ticks(n: number): Promise<void> {
        for (let i = 0; i < n; i++) await this.next();
    }

    /** A character set up as `setup` says, once it is in the world and its client sees it. */
    join(setup: Setup): Promise<LabBot> {
        return this.wait<LabBot>((done) => this.joining.push({setup, done}));
    }

    /** `b` gone from the world: its connection closed, its client no longer read. */
    leave(b: LabBot): void {
        this.world.world.close(b.client.conn);
        this.world.forget(b);
        b.close();
    }

    /** Whether `b` is in the world, and not leaving it: a lab call names a character in play. */
    online(b: LabBot): boolean {
        const leaving = b.run?.sent.some((x) => x.packet.k === "logout") === true;
        return !leaving && b.client.loggedIn && !this.world.world.closed(b.client.conn);
    }

    /**
     * `call` on `b` at the next tick boundary, none once `b` has left the world; done after the tick that follows, a
     * refusal failing it.
     */
    private call(b: LabBot, call: (name: string) => Promise<Made>): Promise<void> {
        return this.wait<undefined>((done) => {
            this.orders.push({
                make: async () => {
                    if (!this.online(b)) return;
                    const made = await call(b.client.name);
                    if (made.refused !== null) throw new Error(`refused: ${made.refused}`);
                },
                done: () => done(undefined),
            });
        });
    }

    /** `call` on `b` at the next tick boundary, the actor going on meanwhile; a refusal is the world's answer. */
    private order(b: LabBot, call: (name: string) => Promise<Made>): void {
        this.orders.push({
            make: async () => {
                if (this.online(b)) await call(b.client.name);
            },
            done: null,
        });
    }

    /** The staff edit `edit` made to `b`, as the lab's character panel makes one. */
    edit(b: LabBot, edit: StaffEdit): Promise<void> {
        return this.call(b, (n) => this.world.edit(n, edit));
    }

    /** `b` killed with no opponent. */
    kill(b: LabBot): Promise<void> {
        return this.call(b, (n) => this.world.kill(n));
    }

    coins(b: LabBot, amount: number): Promise<void> {
        return this.edit(b, {kind: "spawn", to: "inventory", item: COINS, noted: false, amount});
    }

    teleport(b: LabBot, x: number, y: number): Promise<void> {
        return this.edit(b, {kind: "location", x, y});
    }

    /** {@link kill}, {@link coins} and {@link teleport}, the actor going on meanwhile. */
    orderKill(b: LabBot): void {
        this.order(b, (n) => this.world.kill(n));
    }

    orderCoins(b: LabBot, amount: number): void {
        this.order(b, (n) => this.world.edit(n, {kind: "spawn", to: "inventory", item: COINS, noted: false, amount}));
    }

    orderTeleport(b: LabBot, x: number, y: number): void {
        this.order(b, (n) => this.world.edit(n, {kind: "location", x, y}));
    }

    /** A mugger set on `b`: spawned on the tile north of it, to wander within 1 of it. */
    attack(b: LabBot): Promise<void> {
        return this.call(b, () => this.beside(b, MUGGER, 1));
    }

    /** {@link attack}, the actor going on meanwhile. Or `npc`, to wander within `radius` of the tile north of the bot. */
    orderAttack(b: LabBot, npc = MUGGER, radius = 1): void {
        this.order(b, () => this.beside(b, npc, radius));
    }

    /** `npc` spawned on the tile north of where `b` is at the tick boundary. */
    private beside(b: LabBot, npc: number, radius: number): Promise<Made> {
        const me = b.client.view?.self;
        if (!me) return Promise.resolve({line: null, refused: "the bot sees no world"});
        return this.world.spawnNpc(npc, me.x, me.y + 1, radius, SPAWN_MINUTES);
    }

    /** A tile `b` could walk to, `min` to `max` tiles from it; `rnd` picks it. */
    static somewhereNear(b: LabBot, min: number, max: number, rnd: () => number): {x: number; y: number} | null {
        const w = b.client.world;
        const me = b.client.view?.self;
        if (!w || !me) return null;
        for (let i = 0; i < 200; i++) {
            const x = me.x + Math.round((rnd() * 2 - 1) * max);
            const y = me.y + Math.round((rnd() * 2 - 1) * max);
            if (Math.max(Math.abs(x - me.x), Math.abs(y - me.y)) < min) continue;
            if (walkCommand(w, {kind: "tile", x, z: y})) return {x, y};
        }
        return null;
    }
}
