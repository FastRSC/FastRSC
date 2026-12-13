// The lab's world staged for its tests and the runtime's corpus: actors (async functions) that each wait for the next
// tick, the world ticking once every actor waits; characters logged in a few a tick; and an admin character whose staff
// commands are the only way anything is done to a bot from outside its own client.
import {walkCommand} from "../../../world/play/walk.ts";
import type {LabBot, LabWorld, Setup} from "./lab.ts";

/** A mugger: an aggressive NPC (NpcDefs.json, id 21) that fights a low-levelled character on sight. */
export const MUGGER = 21;
/** Where the admin waits between orders: Tutorial Island, out of any bot's sight. */
const ADMIN_AT = {x: 216, y: 744};
const ADMIN = "Stageadmin";
/** Logins a tick: the world takes a few each tick and drops the rest (`max_logins_per_server_per_tick`). */
const LOGINS_A_TICK = 3;

type Waiter = () => void;

export class Stage {
    readonly world: LabWorld;
    private readonly admin: LabBot;
    /** The actors running, and those waiting on the loop. */
    private live = 0;
    private waiting: Waiter[] = [];
    private pending = 0;
    private joining: {setup: Setup; done: (b: LabBot) => void}[] = [];
    private entering: {bot: LabBot; done: (b: LabBot) => void}[] = [];
    private orders: {text: () => string | null; done: Waiter | null}[] = [];

    private constructor(world: LabWorld) {
        this.world = world;
        this.admin = world.join({name: ADMIN, group: 1, ...ADMIN_AT});
    }

    /** `world` staged, its admin logged in. */
    static async of(world: LabWorld): Promise<Stage> {
        const s = new Stage(world);
        while (!s.admin.client.loggedIn) await world.tick();
        return s;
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
        const order = this.orders.shift();
        const text = order?.text() ?? null;
        if (text !== null) {
            const bytes = this.admin.client.encode({kind: "chat", text});
            if (bytes) this.world.send(this.admin.client.conn, bytes);
        }
        await this.world.tick();
        const waiters = this.waiting.splice(0);
        this.entering = this.entering.filter((e) => {
            if (!e.bot.client.loggedIn || e.bot.client.view === null) return true;
            e.done(e.bot);
            return false;
        });
        order?.done?.();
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
        const i = this.world.bots.indexOf(b);
        if (i >= 0) this.world.bots.splice(i, 1);
    }

    /**
     * Whether `b` is in the world, and not leaving it: a staff command naming a character that is not moves its stored
     * row instead.
     */
    online(b: LabBot): boolean {
        const leaving = b.run?.sent.some((x) => x.packet.k === "logout") === true;
        return !leaving && b.client.loggedIn && !this.world.world.closed(b.client.conn);
    }

    /** A staff command, sent by the admin; done after the tick it was sent in, one a tick. */
    staff(text: string | (() => string | null)): Promise<void> {
        const made = typeof text === "string" ? () => text : text;
        return this.wait<undefined>((done) => this.orders.push({text: made, done: () => done(undefined)}));
    }

    /** A staff command sent in turn, the actor going on meanwhile; `text` made when it is sent, null for none. */
    order(text: string | (() => string | null)): void {
        this.orders.push({text: typeof text === "string" ? () => text : text, done: null});
    }

    /** A command naming `b`, made when it is sent: none once `b` has left the world. */
    private about(b: LabBot, text: (name: string) => string): () => string | null {
        return () => (this.online(b) ? text(b.client.name) : null);
    }

    kill(b: LabBot): Promise<void> {
        return this.staff(this.about(b, (n) => `::kill ${n}`));
    }

    coins(b: LabBot, amount: number): Promise<void> {
        return this.staff(this.about(b, (n) => `::item 10 ${String(amount)} ${n}`));
    }

    damage(b: LabBot, hits: number): Promise<void> {
        return this.staff(this.about(b, (n) => `::damage ${n} ${String(hits)}`));
    }

    teleport(b: LabBot, x: number, y: number): Promise<void> {
        return this.staff(this.about(b, (n) => `::teleport ${n} ${String(x)} ${String(y)}`));
    }

    /** {@link kill}, {@link coins} and {@link teleport} in turn, the actor going on meanwhile. */
    orderKill(b: LabBot): void {
        this.order(this.about(b, (n) => `::kill ${n}`));
    }

    orderCoins(b: LabBot, amount: number): void {
        this.order(this.about(b, (n) => `::item 10 ${String(amount)} ${n}`));
    }

    orderTeleport(b: LabBot, x: number, y: number): void {
        this.order(this.about(b, (n) => `::teleport ${n} ${String(x)} ${String(y)}`));
    }

    /** A mugger set on `b`: the admin goes to it, spawns one beside it and goes back. */
    async attack(b: LabBot): Promise<void> {
        await this.staff(this.beside(b));
        await this.staff(`::spawnnpc ${String(MUGGER)} 1 5`);
        await this.staff(`::teleport ${ADMIN} ${String(ADMIN_AT.x)} ${String(ADMIN_AT.y)}`);
    }

    /**
     * {@link attack}, the actor going on meanwhile: the mugger is spawned where the bot is when the admin gets there. Or
     * `npc`, on the tile north of the bot, to wander within `radius` of it.
     */
    orderAttack(b: LabBot, npc = MUGGER, radius = 1): void {
        this.order(this.beside(b));
        this.order(`::spawnnpc ${String(npc)} ${String(radius)} 5`);
        this.order(`::teleport ${ADMIN} ${String(ADMIN_AT.x)} ${String(ADMIN_AT.y)}`);
    }

    private beside(b: LabBot): () => string | null {
        return () => {
            const me = b.client.view?.self;
            return me && this.online(b) ? `::teleport ${ADMIN} ${String(me.x)} ${String(me.y + 1)}` : null;
        };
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
