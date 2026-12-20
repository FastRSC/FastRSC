// The stock custom client's world as its own code keeps it (docs/2026-11-24-world-map.md §7.8), ported from Client_Base
// line for line: the region it loads round the character and that region's collision, the scenery and boundaries it
// holds in its own instance arrays, and the players and NPCs with their waypoints and their positions between tiles.
// It follows the character's OWN stream packet by packet, as the client's PacketHandler reads them, a packet a frame,
// and moves the mobs each frame as the client's handleGameInput moves them; walk.ts walks over it. Line numbers are at
// the vendored Client_Base (clients/openrsc/Client_Base/src): orsc/mudclient.java, orsc/PacketHandler.java and
// orsc/graphics/three/World.java.
import {type OwnView, OP, VIEW_CUSTOM} from "../own/view.ts";
import {type Collision, type ObjectDef, SIDE, staticFlag} from "./collision.ts";

// CollisionFlag.java.
const WALL_NORTH = 1;
const WALL_EAST = 2;
const WALL_SOUTH = 4;
const WALL_WEST = 8;
const FULL_BLOCK_A = 16;
const FULL_BLOCK_B = 32;
const FULL_BLOCK_C = 64;

/** The custom client's opcodes this world reads (PacketHandler.java:280-351). */
const IN = {
    closeA: 4,
    area: 25,
    scenery: 48,
    appearance: 59,
    npcs: 79,
    death: 83,
    walls: 91,
    closeB: 165,
    players: 191,
    clears: 211,
    recovery: 224,
    contact: 232,
} as const;

/** The scenery id that only removes (PacketHandler.java:1481, :1796). */
const REMOVED = 60000;
/** A tile's side in the client's world units (mudclient.java:212). */
const TILE = 128;
/** The frames the death screen lasts (PacketHandler.java:321). */
const DEATH_FRAMES = 250;
/** `S_MAX_WALKING_SPEED`: a world serves 1 alone (the server's UnsupportedSettings.maxWalkingSpeed). */
const MAX_WALKING_SPEED = 1;
/** What every world's area packet carries but the floor (PacketHandler.java:1971-1979). */
const OFFSET_X = 2304;
const OFFSET_Z = 1776;
const FLOOR_HEIGHT = 944;

/** A Java exception the client's packet code throws: the packet's handler catches it and closes (:506-514). */
class Thrown extends Error {}

/** An `ORSCharacter`'s position and waypoints, in the region's world units. */
export interface ClientMob {
    serverIndex: number;
    currentX: number;
    currentZ: number;
    readonly waypointsX: Int32Array;
    readonly waypointsZ: Int32Array;
    waypointIndexCurrent: number;
    waypointIndexNext: number;
}

function newMob(serverIndex: number): ClientMob {
    return {
        serverIndex,
        currentX: 0,
        currentZ: 0,
        waypointsX: new Int32Array(10),
        waypointsZ: new Int32Array(10),
        waypointIndexCurrent: 0,
        waypointIndexNext: 0,
    };
}

/** Java's `int` division, toward zero. */
function idiv(a: number, b: number): number {
    return Math.trunc(a / b);
}

/** A packet as the client's buffer reads it: the opcode at 0, the payload from 1. */
class Packet {
    readonly data: Uint8Array;
    readonly length: number;
    packetEnd = 1;
    private bitHead = 0;

    constructor(opcode: number, payload: Uint8Array) {
        this.data = new Uint8Array(payload.length + 1);
        this.data[0] = opcode;
        this.data.set(payload, 1);
        this.length = this.data.length;
    }

    private at(i: number): number {
        return i < this.data.length ? this.data[i] : 0;
    }

    unsignedByte(): number {
        return this.at(this.packetEnd++);
    }

    byte(): number {
        return (this.unsignedByte() << 24) >> 24;
    }

    short(): number {
        return (this.unsignedByte() << 8) + this.unsignedByte();
    }

    /** get16_V2 (RSBuffer.java:210-221): signed. */
    short16(): number {
        const v = this.short();
        return v > 32767 ? v - 65536 : v;
    }

    startBitAccess(): void {
        this.bitHead = this.packetEnd * 8;
    }

    get bits(): number {
        return this.bitHead;
    }

    bitMask(count: number): number {
        let result = 0;
        for (let i = 0; i < count; i++) {
            const b = this.bitHead + i;
            result = (result << 1) | ((this.at(b >> 3) >> (7 - (b & 7))) & 1);
        }
        this.bitHead += count;
        return result;
    }

    endBitAccess(): void {
        this.packetEnd = (7 + this.bitHead) >> 3;
    }
}

/** What a view's seed holds, taken when the world takes it up. */
interface Seed {
    self: {index: number; x: number; y: number};
    players: {index: number; x: number; y: number}[];
    npcs: {index: number; x: number; y: number}[];
    scenery: {x: number; y: number; id: number; dir: number}[];
    boundaries: {x: number; y: number; id: number; dir: number}[];
}

type Queued = {kind: "packet"; opcode: number; payload: Uint8Array} | {kind: "seed"; seed: Seed};

/**
 * The client's world for one character. {@link follow} takes up a view just read from its seed and its packets from
 * then on; {@link update} is the client's frame, which reads one packet and moves the mobs: call it as often as the
 * client runs one, `C_FPS` times a second (50 on stock configs). A frame waits while the floor a region needs is
 * still loading, as the client's loads before it goes on.
 */
export class ClientWorld {
    /** `collisionFlags[x][z]` (World.java:28) at `[x × 96 + z]`, local to the region. */
    readonly flags = new Int32Array(SIDE * SIDE);
    /** `tileDirection` (World.java:25), which the client never clears. */
    private readonly tileDirection = new Int32Array(SIDE * SIDE);
    private readonly collision: Collision;
    private readonly movePerFrame: number;
    private readonly queue: Queued[] = [];

    // mudclient's.
    private worldOffsetX = 0;
    private worldOffsetZ = 0;
    private requestedPlane = -1;
    private lastHeightOffset = -1;
    private currentRegionMinX = 0;
    private currentRegionMaxX = 0;
    private currentRegionMinZ = 0;
    private currentRegionMaxZ = 0;
    /** The region's base: the absolute tile of local 0, 0, z with its floor's rows. */
    midRegionBaseX = 0;
    midRegionBaseZ = 0;
    /** Counts what can change `flags` away from a step: each scenery, boundary or clear packet read, and each seed. */
    layoutChanges = 0;
    /** The character's tile, local to the region. */
    playerLocalX = 0;
    playerLocalZ = 0;
    private localPlayerServerIndex = -1;
    private localPlayer: ClientMob = newMob(0);
    private players: ClientMob[] = [];
    private playerCount = 0;
    private knownPlayers: ClientMob[] = [];
    private knownPlayerCount = 0;
    private readonly playerServer = new Map<number, ClientMob>();
    private npcs: ClientMob[] = [];
    private npcCount = 0;
    private npcsCache: ClientMob[] = [];
    private npcCacheCount = 0;
    private readonly npcsServer = new Map<number, ClientMob>();
    // The scenery's and boundaries' instance arrays, local tiles.
    private readonly objX: number[] = [];
    private readonly objZ: number[] = [];
    private readonly objId: number[] = [];
    private readonly objDir: number[] = [];
    private objCount = 0;
    private readonly wallX: number[] = [];
    private readonly wallZ: number[] = [];
    private readonly wallId: number[] = [];
    private readonly wallDir: number[] = [];
    private wallCount = 0;
    private deathScreenTimeout = 0;
    /** World.playerAlive: false while the death screen holds the region back. */
    private playerAlive = false;
    private showAppearanceChange = false;
    private showSetRecoveryQuestion = false;
    private showSetContactDetails = false;
    /** The region loaded at least once. */
    private loaded = false;
    /**
     * The client has closed its connection and gone to its login screen (closeConnection, mudclient.java:1687-1705):
     * a packet it could not read, or the world's logout. It sends nothing more.
     */
    closed = false;

    /**
     * Whether the client puts up its own screens, each holding its clicks and the region: the death screen, and the
     * appearance, recovery and contact screens. A lab bot's client has none, as the world refuses it nothing for them:
     * WalkRequest (WalkRequest.java:24-80) refuses a walk only to a busy or fighting player, and a death leaves the
     * player neither (Player.killedBy, Player.java:2195-2330).
     */
    private readonly screens: boolean;

    /** `movePerFrame`: the world's `C_MOVE_PER_FRAME` (Config.java:59; packet 19's 66th value). */
    constructor(collision: Collision, movePerFrame = 4, screens = true) {
        this.collision = collision;
        this.movePerFrame = movePerFrame;
        this.screens = screens;
    }

    /**
     * Takes up `view`, just read from its seed, as a client that has just logged in holds it: the area, the character
     * and its players, the NPCs, then the scenery and the boundaries in the seed's order; then each packet the view is
     * given, in order. The view is the custom client's (the map's control is: §7.8).
     */
    follow(view: OwnView): void {
        if (view.tick !== 0) throw new Error("a client world takes up a view at its seed");
        const ops = view.layout.opcodes;
        if (
            view.layout.view !== VIEW_CUSTOM ||
            ops[OP.playerCoords] !== IN.players ||
            ops[OP.npcCoords] !== IN.npcs ||
            ops[OP.scenery] !== IN.scenery ||
            ops[OP.boundaries] !== IN.walls ||
            ops[OP.clearLocations] !== IN.clears
        ) {
            throw new Error("a client world follows the custom client's view");
        }
        this.queue.push({
            kind: "seed",
            seed: {
                self: {index: view.self.index, x: view.self.x, y: view.self.y},
                players: view.players.map((p) => ({index: p.index, x: p.x, y: p.y})),
                npcs: view.npcs.map((n) => ({index: n.index, x: n.x, y: n.y})),
                scenery: [...view.scenery.values()].map((t) => ({x: t.x, y: t.y, id: t.id, dir: t.dir ?? 0})),
                boundaries: [...view.boundaries.values()].map((t) => ({x: t.x, y: t.y, id: t.id, dir: t.dir ?? 0})),
            },
        });
        view.onPacket = (opcode, payload) => {
            this.receive(opcode, payload);
        };
    }

    /** A packet of the character's stream, as it arrives: the frames read it in turn. */
    receive(opcode: number, payload: Uint8Array): void {
        this.queue.push({kind: "packet", opcode, payload: payload.slice()});
    }

    /**
     * One frame of the client's (handleGameInput, mudclient.java:11832-12104): one packet read (checkConnection,
     * :1655-1657), then the players and NPCs moved toward their waypoints, unless a screen of its own is up. False
     * while it waits for a floor.
     */
    update(): boolean {
        if (this.closed) return true;
        if (this.queue.length > 0 && !this.readNext()) return false;
        if (this.showAppearanceChange || this.showSetRecoveryQuestion || this.showSetContactDetails) return true;
        this.movePlayers();
        this.moveNpcs();
        return true;
    }

    /**
     * Every packet queued read now, in order, as the next frames would read them one each, no mob moved: what the world
     * wrote between its ticks taken up before the next. It stops at one whose floor is still loading.
     */
    readQueued(): void {
        while (!this.closed && this.queue.length > 0 && this.readNext()) {
            // Each read takes its packet off the queue.
        }
    }

    /** The next packet queued read; false while the floor it needs is still loading. */
    private readNext(): boolean {
        const next = this.queue[0];
        const loads = next.kind === "seed" || next.opcode === IN.players;
        const plane = next.kind === "seed" ? Math.floor(next.seed.self.y / FLOOR_HEIGHT) : this.requestedPlane;
        if (loads && this.collision.floor(plane) === null) return false;
        this.queue.shift();
        if (next.kind === "seed") this.seed(next.seed);
        else this.handlePacket(next.opcode, next.payload);
        return true;
    }

    /**
     * A screen of the client's own closed by its own controls (the appearance screen's accept, :11824; the recovery
     * questions', :1845; the contact details', :2012, :2036).
     */
    screenClosed(screen: "appearance" | "recovery" | "contact"): void {
        if (screen === "appearance") this.showAppearanceChange = false;
        else if (screen === "recovery") this.showSetRecoveryQuestion = false;
        else this.showSetContactDetails = false;
    }

    /**
     * Whether the client draws its world, and so takes a click on it (drawGame, mudclient.java:4985-5045): not at its
     * login screen, nor dead, nor between the death and the next region, nor in a screen of its own.
     */
    worldDrawn(): boolean {
        return (
            this.loaded &&
            !this.closed &&
            this.deathScreenTimeout === 0 &&
            !this.showAppearanceChange &&
            !this.showSetRecoveryQuestion &&
            !this.showSetContactDetails &&
            this.playerAlive
        );
    }

    /** The player (getServerPlayer, :11711-11724) or NPC (getServerNPC, :11695-11709) of the client's lists. */
    mob(npc: boolean, serverIndex: number): ClientMob | null {
        const list = npc ? this.npcs : this.players;
        const count = npc ? this.npcCount : this.playerCount;
        for (let i = 0; i < count; i++) if (list[i].serverIndex === serverIndex) return list[i];
        return null;
    }

    /** EntityHandler.getObjectDef's collision part (EntityHandler.java:171-180). */
    objectDef(id: number): ObjectDef | null {
        const {objects, objectFallback} = this.collision.defs;
        return id >= 0 && id < objects.length ? objects[id] : objectFallback;
    }

    // ---- the seed ----

    private seed(s: Seed): void {
        this.layoutChanges++;
        const plane = Math.floor(s.self.y / FLOOR_HEIGHT);
        this.localPlayerServerIndex = s.self.index;
        this.worldOffsetX = OFFSET_X;
        this.requestedPlane = plane;
        this.worldOffsetZ = OFFSET_Z - plane * FLOOR_HEIGHT;
        this.coords(s.self.x, s.self.y);
        for (const p of s.players) {
            this.createPlayer(this.toUnits(p.y, this.midRegionBaseZ), p.index, this.toUnits(p.x, this.midRegionBaseX));
        }
        this.npcCacheCount = this.npcCount;
        this.npcCount = 0;
        for (const n of s.npcs) {
            this.createNpc(n.index, this.toUnits(n.x, this.midRegionBaseX), this.toUnits(n.y, this.midRegionBaseZ));
        }
        try {
            for (const t of s.scenery) {
                this.sceneryEntry(t.id, t.x - this.midRegionBaseX, t.y - this.midRegionBaseZ, t.dir);
            }
        } catch (e) {
            this.thrown(e);
            return;
        }
        for (const t of s.boundaries) this.wallEntry(t.id, t.x - this.midRegionBaseX, t.y - this.midRegionBaseZ, t.dir);
    }

    private toUnits(tile: number, base: number): number {
        return (tile - base) * TILE + 64;
    }

    // ---- PacketHandler.java ----

    /** handlePacket2 (:280-516): what it reads, and its catch, which closes the connection. */
    private handlePacket(opcode: number, payload: Uint8Array): void {
        const p = new Packet(opcode, payload);
        try {
            switch (opcode) {
                case IN.players:
                    this.showOtherPlayers(p);
                    break;
                case IN.scenery:
                    this.layoutChanges++;
                    this.showGameObjects(p);
                    break;
                case IN.walls:
                    this.layoutChanges++;
                    this.showWalls(p);
                    break;
                case IN.npcs:
                    this.showNPCs(p);
                    break;
                case IN.area:
                    this.loadArea(p);
                    break;
                case IN.clears:
                    this.layoutChanges++;
                    this.generateCounts(p);
                    break;
                case IN.death:
                    if (this.screens) this.deathScreenTimeout = DEATH_FRAMES;
                    break;
                case IN.appearance:
                    if (this.screens) this.showAppearanceChange = true;
                    break;
                case IN.contact:
                    if (this.screens) this.showSetContactDetails = true;
                    break;
                case IN.recovery:
                    if (this.screens) this.showSetRecoveryQuestion = true;
                    break;
                case IN.closeA:
                case IN.closeB:
                    this.closed = true;
                    break;
            }
        } catch (e) {
            this.thrown(e);
        }
    }

    private thrown(e: unknown): void {
        if (!(e instanceof Thrown)) throw e;
        this.closed = true;
    }

    /** loadArea (:1971-1979). */
    private loadArea(p: Packet): void {
        this.localPlayerServerIndex = p.short();
        this.worldOffsetX = p.short();
        this.worldOffsetZ = p.short();
        this.requestedPlane = p.short();
        const rc = p.short();
        this.worldOffsetZ -= this.requestedPlane * rc;
    }

    /** The character's tile, the region loaded round it (showOtherPlayers' head, :1356-1384). */
    private coords(x: number, z: number): void {
        this.knownPlayerCount = this.playerCount;
        for (let i = 0; i < this.knownPlayerCount; i++) this.knownPlayers[i] = this.players[i];
        const needNextRegion = this.loadNextRegion(z, x);
        this.playerLocalX = x - this.midRegionBaseX;
        this.playerLocalZ = z - this.midRegionBaseZ;
        const currentX = this.playerLocalX * TILE + 64;
        const currentZ = this.playerLocalZ * TILE + 64;
        this.playerCount = 0;
        if (needNextRegion) {
            this.localPlayer.waypointIndexNext = 0;
            this.localPlayer.waypointIndexCurrent = 0;
            this.localPlayer.currentX = this.localPlayer.waypointsX[0] = currentX;
            this.localPlayer.currentZ = this.localPlayer.waypointsZ[0] = currentZ;
        }
        this.localPlayer = this.createPlayer(currentZ, this.localPlayerServerIndex, currentX);
    }

    /** showOtherPlayers (:1356-1447). */
    private showOtherPlayers(p: Packet): void {
        p.startBitAccess();
        const x = p.bitMask(11);
        const z = p.bitMask(13);
        p.bitMask(4);
        this.coords(x, z);
        const count = p.bitMask(8);
        for (let i = 0; i < count; i++) {
            const m = this.knownPlayers.at(i + 1);
            if (m === undefined) throw new Thrown();
            if (this.stepFromBits(p, m)) continue;
            this.players[this.playerCount++] = m;
        }
        while (p.length * 8 > p.bits + 24) {
            const index = p.bitMask(11);
            let dx = p.bitMask(6);
            if (dx > 31) dx -= 64;
            let dz = p.bitMask(6);
            if (dz > 31) dz -= 64;
            p.bitMask(4);
            this.createPlayer((this.playerLocalZ + dz) * TILE + 64, index, (this.playerLocalX + dx) * TILE + 64);
        }
        p.endBitAccess();
    }

    /**
     * A known mob's entry in the players' or NPCs' packet (:1389-1421, :1826-1861): a step adds a waypoint a tile on;
     * true for one gone.
     */
    private stepFromBits(p: Packet, m: ClientMob): boolean {
        if (p.bitMask(1) === 0) return false;
        if (p.bitMask(1) !== 0) {
            if (p.bitMask(2) === 3) return true;
            p.bitMask(2);
            return false;
        }
        const dir = p.bitMask(3);
        let i = m.waypointIndexCurrent;
        let wx = m.waypointsX[i];
        let wz = m.waypointsZ[i];
        if (dir === 2 || dir === 1 || dir === 3) wx += TILE;
        if (dir === 6 || dir === 5 || dir === 7) wx -= TILE;
        if (dir === 4 || dir === 3 || dir === 5) wz += TILE;
        if (dir === 0 || dir === 1 || dir === 7) wz -= TILE;
        m.waypointIndexCurrent = i = (1 + i) % 10;
        m.waypointsX[i] = wx;
        m.waypointsZ[i] = wz;
        return false;
    }

    /** showNPCs (:1811-1876). */
    private showNPCs(p: Packet): void {
        this.npcCacheCount = this.npcCount;
        this.npcCount = 0;
        for (let i = 0; i < this.npcCacheCount; i++) this.npcsCache[i] = this.npcs[i];
        p.startBitAccess();
        const count = p.bitMask(8);
        for (let i = 0; i < count; i++) {
            const m = this.npcsCache.at(i);
            if (m === undefined) throw new Thrown();
            if (this.stepFromBits(p, m)) continue;
            this.npcs[this.npcCount++] = m;
        }
        while (p.length * 8 > p.bits + 34) {
            const index = p.bitMask(12);
            let dx = p.bitMask(6);
            if (dx > 31) dx -= 64;
            let dz = p.bitMask(6);
            if (dz > 31) dz -= 64;
            p.bitMask(4);
            p.bitMask(10);
            this.createNpc(index, (dx + this.playerLocalX) * TILE + 64, (dz + this.playerLocalZ) * TILE + 64);
        }
        p.endBitAccess();
    }

    /** createPlayer (mudclient.java:2463-2507): one the client knew gets a waypoint, a new one stands at its tile. */
    private createPlayer(z: number, serverIndex: number, x: number): ClientMob {
        let c = this.playerServer.get(serverIndex);
        if (c === undefined) {
            c = newMob(serverIndex);
            this.playerServer.set(serverIndex, c);
        }
        let known = false;
        for (let i = 0; i < this.knownPlayerCount; i++) {
            if (this.knownPlayers[i].serverIndex === serverIndex) {
                known = true;
                break;
            }
        }
        this.place(c, serverIndex, x, z, known);
        this.players[this.playerCount++] = c;
        return c;
    }

    /** createNpc (mudclient.java:2385-2431), as createPlayer. */
    private createNpc(serverIndex: number, x: number, z: number): void {
        let c = this.npcsServer.get(serverIndex);
        if (c === undefined) {
            c = newMob(serverIndex);
            this.npcsServer.set(serverIndex, c);
        }
        let known = false;
        for (let i = 0; i < this.npcCacheCount; i++) {
            if (this.npcsCache[i].serverIndex === serverIndex) {
                known = true;
                break;
            }
        }
        this.place(c, serverIndex, x, z, known);
        this.npcs[this.npcCount++] = c;
    }

    private place(c: ClientMob, serverIndex: number, x: number, z: number, known: boolean): void {
        if (known) {
            let i = c.waypointIndexCurrent;
            if (x !== c.waypointsX[i] || z !== c.waypointsZ[i]) {
                c.waypointIndexCurrent = i = (1 + i) % 10;
                c.waypointsX[i] = x;
                c.waypointsZ[i] = z;
            }
        } else {
            c.serverIndex = serverIndex;
            c.waypointIndexCurrent = 0;
            c.waypointIndexNext = 0;
            c.waypointsX[0] = c.currentX = x;
            c.waypointsZ[0] = c.currentZ = z;
        }
    }

    /**
     * showGameObjects (:1450-1541): an entry takes off the scenery at its tile by the direction the tile holds,
     * registers its own direction, and lays and holds its scenery but for 60000; a 255 takes off an 8-tile cell's.
     */
    private showGameObjects(p: Packet): void {
        while (p.length > p.packetEnd) {
            if (p.unsignedByte() !== 255) {
                p.packetEnd--;
                const id = p.short();
                const xTile = this.playerLocalX + p.byte();
                const zTile = this.playerLocalZ + p.byte();
                this.sceneryEntry(id, xTile, zTile, p.byte());
            } else {
                const xTile = (this.playerLocalX + p.byte()) >> 3;
                const zTile = (this.playerLocalZ + p.byte()) >> 3;
                this.clearObjects(xTile, zTile);
            }
        }
    }

    private sceneryEntry(id: number, xTile: number, zTile: number, dir: number): void {
        let count = 0;
        for (let i = 0; i < this.objCount; i++) {
            if (this.objX[i] === xTile && zTile === this.objZ[i]) {
                this.removeObject(this.objId[i], this.objX[i], this.objZ[i]);
            } else {
                if (count !== i) this.moveObject(i, count);
                count++;
            }
        }
        this.objCount = count;
        this.registerObjectDir(xTile, zTile, dir);
        if (id !== REMOVED) {
            this.addObject(xTile, zTile, id);
            const n = this.objCount;
            this.objX[n] = xTile;
            this.objZ[n] = zTile;
            this.objId[n] = id;
            this.objDir[n] = dir;
            this.objCount = n + 1;
        }
    }

    private moveObject(from: number, to: number): void {
        this.objX[to] = this.objX[from];
        this.objZ[to] = this.objZ[from];
        this.objId[to] = this.objId[from];
        this.objDir[to] = this.objDir[from];
    }

    /** The scenery of an 8-tile cell taken off (:1515-1538, :2029-2052). */
    private clearObjects(xCell: number, zCell: number): void {
        let id = 0;
        for (let i = 0; i < this.objCount; i++) {
            if ((this.objX[i] >> 3) - xCell === 0 && (this.objZ[i] >> 3) - zCell === 0) {
                this.removeObject(this.objId[i], this.objX[i], this.objZ[i]);
            } else {
                if (i !== id) this.moveObject(i, id);
                id++;
            }
        }
        this.objCount = id;
    }

    /** showWalls (:1732-1809): as the scenery, by tile and direction, with no direction registered. */
    private showWalls(p: Packet): void {
        while (p.length > p.packetEnd) {
            if (p.unsignedByte() === 255) {
                const xCell = (this.playerLocalX + p.byte()) >> 3;
                const zCell = (this.playerLocalZ + p.byte()) >> 3;
                this.clearWalls(xCell, zCell);
            } else {
                p.packetEnd--;
                const id = p.short();
                const x = this.playerLocalX + p.byte();
                const y = this.playerLocalZ + p.byte();
                this.wallEntry(id, x, y, p.byte());
            }
        }
    }

    private wallEntry(id: number, x: number, y: number, direction: number): void {
        let n = 0;
        for (let i = 0; i < this.wallCount; i++) {
            if (this.wallX[i] === x && this.wallZ[i] === y && direction === this.wallDir[i]) {
                this.removeWall(this.wallDir[i], this.wallX[i], this.wallZ[i], this.wallId[i]);
            } else {
                if (i !== n) this.moveWall(i, n);
                n++;
            }
        }
        this.wallCount = n;
        if (id !== REMOVED) {
            this.applyWall(id, x, y, direction);
            this.wallX[n] = x;
            this.wallZ[n] = y;
            this.wallId[n] = id;
            this.wallDir[n] = direction;
            this.wallCount = n + 1;
        }
    }

    private moveWall(from: number, to: number): void {
        this.wallX[to] = this.wallX[from];
        this.wallZ[to] = this.wallZ[from];
        this.wallDir[to] = this.wallDir[from];
        this.wallId[to] = this.wallId[from];
    }

    private clearWalls(xCell: number, zCell: number): void {
        let n = 0;
        for (let i = 0; i < this.wallCount; i++) {
            if ((this.wallX[i] >> 3) - xCell === 0 && (this.wallZ[i] >> 3) - zCell === 0) {
                this.removeWall(this.wallDir[i], this.wallX[i], this.wallZ[i], this.wallId[i]);
            } else {
                if (i !== n) this.moveWall(i, n);
                n++;
            }
        }
        this.wallCount = n;
    }

    /** generateCounts (:2001-2082): each entry's cell emptied of its scenery and boundaries. */
    private generateCounts(p: Packet): void {
        const entries = idiv(p.length - 1, 4);
        for (let i = 0; i < entries; i++) {
            const x = (this.playerLocalX + p.short16()) >> 3;
            const z = (this.playerLocalZ + p.short16()) >> 3;
            this.clearObjects(x, z);
            this.clearWalls(x, z);
        }
    }

    // ---- mudclient.java ----

    /**
     * loadNextRegion (:14973-15103): past the region's bounds, or on another floor, the next region's landscape, its
     * held scenery and boundaries laid again (one whose footprint runs past the region throws mid-way, which this
     * catches and goes on), and the mobs' positions and waypoints moved with it; the death screen holds it back.
     */
    private loadNextRegion(wantZ: number, wantX: number): boolean {
        if (this.deathScreenTimeout !== 0) {
            this.playerAlive = false;
            return false;
        }
        wantZ += this.worldOffsetZ;
        wantX += this.worldOffsetX;
        if (
            this.lastHeightOffset === this.requestedPlane &&
            this.currentRegionMinX < wantX &&
            this.currentRegionMaxX > wantX &&
            this.currentRegionMinZ < wantZ &&
            wantZ < this.currentRegionMaxZ
        ) {
            this.playerAlive = true;
            return false;
        }
        const oldBaseX = this.midRegionBaseX;
        const oldBaseZ = this.midRegionBaseZ;
        const midRegionX = idiv(wantX + 24, 48);
        this.midRegionBaseX = midRegionX * 48 - 48;
        const midRegionZ = idiv(24 + wantZ, 48);
        this.lastHeightOffset = this.requestedPlane;
        this.currentRegionMaxZ = midRegionZ * 48 + 32;
        this.currentRegionMaxX = midRegionX * 48 + 32;
        this.currentRegionMinZ = midRegionZ * 48 - 32;
        this.midRegionBaseZ = midRegionZ * 48 - 48;
        this.currentRegionMinX = midRegionX * 48 - 32;
        this.midRegionBaseZ -= this.worldOffsetZ;
        this.midRegionBaseX -= this.worldOffsetX;
        this.loadSections();
        const baseDX = this.midRegionBaseX - oldBaseX;
        const baseDZ = this.midRegionBaseZ - oldBaseZ;
        for (let i = 0; i < this.objCount; i++) {
            this.objX[i] -= baseDX;
            this.objZ[i] -= baseDZ;
            const xTile = this.objX[i];
            const zTile = this.objZ[i];
            try {
                this.registerObjectDir(xTile, zTile, this.objDir[i]);
                if (xTile >= 0 && zTile >= 0 && xTile < SIDE && zTile < SIDE)
                    this.addObject(xTile, zTile, this.objId[i]);
            } catch (e) {
                if (!(e instanceof Thrown)) throw e;
            }
        }
        for (let i = 0; i < this.wallCount; i++) {
            this.wallX[i] -= baseDX;
            this.wallZ[i] -= baseDZ;
            this.registerObjectDir(this.wallX[i], this.wallZ[i], this.wallDir[i]);
            this.applyWall(this.wallId[i], this.wallX[i], this.wallZ[i], this.wallDir[i]);
        }
        for (const [list, count] of [
            [this.players, this.playerCount],
            [this.npcs, this.npcCount],
        ] as const) {
            for (let i = 0; i < count; i++) {
                const m = list[i];
                m.currentX -= TILE * baseDX;
                m.currentZ -= TILE * baseDZ;
                for (let j = 0; j <= m.waypointIndexCurrent; j++) {
                    m.waypointsX[j] -= TILE * baseDX;
                    m.waypointsZ[j] -= TILE * baseDZ;
                }
            }
        }
        this.playerAlive = true;
        this.loaded = true;
        return true;
    }

    /** World.loadSections' collision (World.java:1031-1166): the floor's flags, as the bake checked them. */
    private loadSections(): void {
        const floor = this.collision.floor(this.lastHeightOffset);
        if (floor === null) throw new Error(`floor ${this.lastHeightOffset} is not loaded`);
        const {layout} = this.collision;
        for (let x = 0; x < SIDE; x++) {
            for (let z = 0; z < SIDE; z++) {
                this.flags[x * SIDE + z] = staticFlag(
                    layout,
                    floor,
                    this.lastHeightOffset,
                    this.midRegionBaseX,
                    this.midRegionBaseZ,
                    x,
                    z,
                );
            }
        }
    }

    /** The players' and NPCs' moves of a frame (handleGameInput, :11896-12104). */
    private movePlayers(): void {
        for (let i = 0; i < this.playerCount; i++) {
            const m = this.players[i];
            const current = (1 + m.waypointIndexCurrent) % 10;
            if (m.waypointIndexNext !== current) {
                const next = m.waypointIndexNext;
                const steps = next < current ? current - next : 10 + current - next;
                let amount = this.movePerFrame;
                if (steps > 2) amount = steps * amount - amount;
                this.moveMob(m, next, amount, steps <= 8 * MAX_WALKING_SPEED);
            }
            if (this.deathScreenTimeout > 0) this.deathScreenTimeout--;
        }
    }

    private moveNpcs(): void {
        for (let i = 0; i < this.npcCount; i++) {
            const m = this.npcs[i];
            const current = (m.waypointIndexCurrent + 1) % 10;
            if (current !== m.waypointIndexNext) {
                const next = m.waypointIndexNext;
                const steps = current <= next ? current + (10 - next) : current - next;
                let amount = this.movePerFrame;
                if (steps > 2) amount = (steps - 1) * amount;
                this.moveMob(m, next, amount, steps <= 8);
            }
        }
    }

    /** A mob's move toward waypoint `next`: `amount` units each way, or onto it from more than 3 tiles off. */
    private moveMob(m: ClientMob, next: number, amount: number, near: boolean): void {
        const wx = m.waypointsX[next];
        const wz = m.waypointsZ[next];
        if (
            near &&
            wx - m.currentX <= TILE * 3 &&
            wz - m.currentZ <= TILE * 3 &&
            wx - m.currentX >= -TILE * 3 &&
            wz - m.currentZ >= -TILE * 3
        ) {
            if (wx > m.currentX) m.currentX += amount;
            else if (wx < m.currentX) m.currentX -= amount;
            if (m.currentX - wx < amount && m.currentX - wx > -amount) m.currentX = wx;
            if (wz > m.currentZ) m.currentZ += amount;
            else if (wz < m.currentZ) m.currentZ -= amount;
            if (m.currentZ - wz < amount && m.currentZ - wz > -amount) m.currentZ = wz;
        } else {
            m.currentX = wx;
            m.currentZ = wz;
        }
        if (wx === m.currentX && wz === m.currentZ) m.waypointIndexNext = (1 + next) % 10;
    }

    // ---- World.java ----

    private flag(x: number, z: number): number {
        if (x < 0 || z < 0 || x >= SIDE || z >= SIDE) throw new Thrown();
        return this.flags[x * SIDE + z];
    }

    private or(x: number, z: number, bits: number): void {
        this.flags[x * SIDE + z] = this.flag(x, z) | bits;
    }

    /** collisionFlagModify (:276-283) with its `and` of 0xFFFF, as every caller passes it. */
    private clear(x: number, z: number, bits: number): void {
        this.flags[x * SIDE + z] = this.flag(x, z) & (0xffff - bits);
    }

    private andNot(x: number, z: number, bits: number): void {
        this.flags[x * SIDE + z] = this.flag(x, z) & ~bits;
    }

    /** registerObjectDir (:1168-1173). */
    private registerObjectDir(x: number, z: number, dir: number): void {
        if (x < 0 || x >= SIDE || z < 0 || z >= SIDE) return;
        this.tileDirection[x * SIDE + z] = (dir << 24) >> 24;
    }

    /** getTileDirection (:1270-1280). */
    private dirAt(x: number, z: number): number {
        return x >= 0 && x < SIDE && z >= 0 && z < SIDE ? this.tileDirection[x * SIDE + z] : 0;
    }

    /**
     * addGameObject_UpdateCollisionMap (:107-162): by the direction the tile holds. A footprint past the region's 96
     * tiles throws at the first tile past it, x outermost, what it laid before kept.
     */
    private addObject(xTile: number, zTile: number, id: number): void {
        if (xTile < 0 || zTile < 0 || xTile >= 95 || zTile >= 95) return;
        const def = this.objectDef(id);
        if (def === null) return;
        const [type, width, height] = def;
        if (type !== 1 && type !== 2) return;
        const dir = this.dirAt(xTile, zTile);
        const xSize = dir === 0 || dir === 4 ? width : height;
        const zSize = dir === 0 || dir === 4 ? height : width;
        for (let x = xTile; x < xSize + xTile; x++) {
            for (let z = zTile; zTile + zSize > z; z++) {
                if (type === 1) this.or(x, z, FULL_BLOCK_C);
                else if (dir !== 0) {
                    if (dir === 2) {
                        this.or(x, z, WALL_SOUTH);
                        if (z < 95) this.or(x, 1 + z, WALL_NORTH);
                    } else if (dir !== 4) {
                        if (dir === 6) {
                            this.or(x, z, WALL_NORTH);
                            if (z > 0) this.or(x, z - 1, WALL_SOUTH);
                        }
                    } else {
                        this.or(x, z, WALL_WEST);
                        if (x < 95) this.or(x + 1, z, WALL_EAST);
                    }
                } else {
                    this.or(x, z, WALL_EAST);
                    if (x > 0) this.or(x - 1, z, WALL_WEST);
                }
            }
        }
    }

    /**
     * removeGameObject_CollisonFlags (:1501-1555): by the direction the tile holds, its footprint the definition's
     * height along x and width along z whichever the direction; it throws as addObject does.
     */
    private removeObject(id: number, xTile: number, zTile: number): void {
        if (xTile < 0 || zTile < 0 || xTile >= 95 || zTile >= 95) return;
        const def = this.objectDef(id);
        if (def === null) return;
        const [type, width, height] = def;
        if (type !== 1 && type !== 2) return;
        const dir = this.dirAt(xTile, zTile);
        for (let x = xTile; xTile + height > x; x++) {
            for (let z = zTile; width + zTile > z; z++) {
                if (type !== 1) {
                    if (dir === 0) {
                        this.andNot(x, z, WALL_EAST);
                        if (x > 0) this.clear(x - 1, z, WALL_WEST);
                    } else if (dir !== 2) {
                        if (dir !== 4) {
                            if (dir === 6) {
                                this.andNot(x, z, WALL_NORTH);
                                if (z > 0) this.clear(x, z - 1, WALL_SOUTH);
                            }
                        } else {
                            this.andNot(x, z, WALL_WEST);
                            if (x < 95) this.clear(1 + x, z, WALL_EAST);
                        }
                    } else {
                        this.andNot(x, z, WALL_SOUTH);
                        if (z < 95) this.clear(x, z + 1, WALL_NORTH);
                    }
                } else this.andNot(x, z, FULL_BLOCK_C);
            }
        }
    }

    /** applyWallToCollisionFlags (:220-248). */
    private applyWall(id: number, x: number, z: number, dir: number): void {
        if (x < 0 || z < 0 || x >= 95 || z >= 95 || this.collision.defs.doors[id] !== 1) return;
        if (dir === 0) {
            this.or(x, z, WALL_NORTH);
            if (z > 0) this.or(x, z - 1, WALL_SOUTH);
        } else if (dir === 1) {
            this.or(x, z, WALL_EAST);
            if (x > 0) this.or(x - 1, z, WALL_WEST);
        } else if (dir !== 2) {
            if (dir === 3) this.or(x, z, FULL_BLOCK_B);
        } else this.or(x, z, FULL_BLOCK_A);
    }

    /** removeWallObject_CollisionFlags (:1557-1584). */
    private removeWall(dir: number, x: number, z: number, id: number): void {
        if (x < 0 || z < 0 || x >= 95 || z >= 95 || this.collision.defs.doors[id] !== 1) return;
        if (dir === 0) {
            this.andNot(x, z, WALL_NORTH);
            if (z > 0) this.clear(x, z - 1, WALL_SOUTH);
        } else if (dir === 1) {
            this.andNot(x, z, WALL_EAST);
            if (x > 0) this.clear(x - 1, z, WALL_WEST);
        } else if (dir === 2) this.andNot(x, z, FULL_BLOCK_A);
        else if (dir === 3) this.andNot(x, z, FULL_BLOCK_B);
    }
}
