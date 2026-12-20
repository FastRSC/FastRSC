import type {WorldPools} from "@rsc-map-renderer/livemap";
import {getItemDefsFull, type ItemDefFull} from "@rsc-map-renderer/livemap/api.ts";
import {type HoldingsSource, useCardHoldings} from "@rsc-map-renderer/livemap/holdings.ts";
import {useEffect, useMemo, useState} from "react";
import {type ClientState, nameKey} from "../own/client.ts";
import {itemsOf, modelFromClient, modelFromRecords} from "./guiModel.ts";
import type {ClientFlags, Command, MinimapTerrain, MinimapView} from "./model.ts";
import type {StockScale} from "./scale.ts";
import {type Landscape, loadMinimapTerrain} from "./minimapLoad.ts";
import {StockGuiLayer} from "./StockGuiLayer.tsx";
import type {PlayGui} from "../play/usePlay.ts";
import type {ChatTab} from "./chatBox.ts";
import type {CameraMove} from "./keys.ts";

/** Who the GUI is of: where they stand and what the map's world shows round them. */
export interface StockSubject {
    /** Names the character: another one starts with the bank's memory closed. */
    id: string;
    source: HoldingsSource | null;
    /** The character's stream's client state, where the page has its stream; changed in place as `landed` counts. */
    client: ClientState | null;
    /** Its client's family (the own view's). */
    family: number;
    landed: number;
    combatLevel: number | null;
    /** The character's tile and the world shown round it, for the minimap. */
    at: {x: number; z: number} | null;
    world: WorldPools;
    /** Its server index, which the world's players list it under. */
    serverIndex: number | null;
    /** It fights (its direction one of the combat ones), which shows the combat style menu while playing. */
    inCombat?: boolean;
}

/**
 * The 3D camera's yaw in degrees (0 north up, turning towards the east) as the client's cameraRotation, 0 to 255,
 * north up at 128 (mudclient.java:12383 turns it).
 */
export function rotationOf(yaw: number): number {
    return (128 - Math.round((yaw / 360) * 256)) & 255;
}

/**
 * The party's online members the minimap marks (mudclient.java:9256-9263): of the first partyListCount, by
 * displayNameToKey; none out of a party.
 */
export function partyOnline(client: ClientState | null): ReadonlySet<string> {
    const keys = new Set<string>();
    if (client?.party !== true) return keys;
    for (const m of client.partyMembers.slice(0, Math.max(0, client.partyCount))) {
        const key = nameKey(m.name);
        if (key !== null && m.online === 1) keys.add(key);
    }
    return keys;
}

/** The minimap's view from the map's world round `at`. */
export function minimapOf(
    world: WorldPools,
    at: {x: number; z: number},
    yaw: number,
    self: number | null,
    friends: ReadonlySet<string>,
    party: ReadonlySet<string> = new Set(),
): MinimapView {
    return {
        self: at,
        rotation: rotationOf(yaw),
        npcs: world.npcs.map((n) => ({x: n.x, z: n.z})),
        players: world.players
            .filter((p) => p.serverIndex !== self)
            .map((p) => {
                const key = p.name == null ? null : nameKey(p.name);
                return {
                    x: p.x,
                    z: p.z,
                    friend: p.name != null && friends.has(p.name.toLowerCase()),
                    party: key !== null && party.has(key),
                };
            }),
        items: world.groundItems.map((g) => ({x: g.x, z: g.z})),
        objects: world.objects.map((o) => ({x: o.x, z: o.z})),
    };
}

/**
 * The stock GUI of one character: from its stream's client state where the page has it, from its records (the
 * inspector's holdings) otherwise.
 */
export function StockGuiFor({
    subject,
    camera,
    flags,
    scale,
    play,
    playing = false,
    onCamera,
    onChatTab,
    onScale,
    npcName,
    scenery,
}: {
    subject: StockSubject;
    /** The 3D view's camera, whose yaw in degrees turns the minimap, which turns without the page drawing; null north up. */
    camera: {readonly current: {yaw?: number} | null};
    flags?: ClientFlags;
    scale: StockScale;
    /** The character the page plays: where its commands go. */
    play?: PlayGui;
    /** The page has control of it: its input boxes, chat box and keys are live. */
    playing?: boolean;
    onCamera?: (move: CameraMove) => void;
    onChatTab?: (tab: ChatTab) => void;
    /** F11 and F12's scale, for the page to keep as its setting. */
    onScale?: (scale: StockScale) => void;
    /** An NPC's name by its id, which its lines to the character start with. */
    npcName?: (id: number) => string | null;
    /** Scenery on a tile in the region the character's client holds (camera.ts sceneryAt), for the auto camera. */
    scenery?: (x: number, z: number) => boolean;
}) {
    const {held} = useCardHoldings(subject.source);
    const [defs, setDefs] = useState<Record<string, ItemDefFull> | null>(null);
    const [memoryOf, setMemoryOf] = useState<string | null>(null);
    useEffect(() => {
        let alive = true;
        void getItemDefsFull().then((d) => {
            if (alive) setDefs(d);
        });
        return () => {
            alive = false;
        };
    }, []);
    const item = useMemo(() => itemsOf(defs ?? {}), [defs]);
    // The minimap's terrain, the client's own for the realm's landscape.
    const landscape: Landscape = flags?.customLandscape === true ? "custom" : "authentic";
    const [terrain, setTerrain] = useState<MinimapTerrain | null>(null);
    useEffect(() => {
        let alive = true;
        loadMinimapTerrain(landscape, () => {
            // A floor in: the terrain anew, so the model is drawn again.
            if (alive)
                setTerrain((t: MinimapTerrain | null) =>
                    t === null ? null : (plane: number, x: number, z: number) => t(plane, x, z),
                );
        }).then(
            (t) => {
                if (alive) setTerrain(() => t);
            },
            (e: unknown) => console.warn("minimap terrain", e),
        );
        return () => {
            alive = false;
            setTerrain(null);
        };
    }, [landscape]);
    const bankMemory = memoryOf === subject.id;
    const {client, family, landed, world, at, serverIndex, combatLevel} = subject;
    const combat = subject.inCombat === true;
    // The yaw read each frame, taken when the client's rotation changes.
    const [yaw, setYaw] = useState(0);
    useEffect(() => {
        let frame = 0;
        const tick = () => {
            const next = camera.current?.yaw ?? 0;
            setYaw((y) => (rotationOf(y) === rotationOf(next) ? y : next));
            frame = requestAnimationFrame(tick);
        };
        frame = requestAnimationFrame(tick);
        return () => cancelAnimationFrame(frame);
    }, [camera]);
    const party = useMemo(
        () => partyOnline(client ?? null),
        // landed: the client state changes in place.
        // eslint-disable-next-line react-hooks/exhaustive-deps
        [client, landed],
    );
    const friends = useMemo(
        () => new Set((client?.friends ?? []).filter((f) => f.online).map((f) => f.name.toLowerCase())),
        // landed: the client state changes in place.
        // eslint-disable-next-line react-hooks/exhaustive-deps
        [client, landed],
    );
    const minimap = useMemo(
        () => (at ? minimapOf(world, at, yaw, serverIndex, friends, party) : null),
        [world, at, yaw, serverIndex, friends, party],
    );
    const targeting = play?.targeting ?? null;
    const model = useMemo(() => {
        const common = {flags, item, bankMemory, combatLevel, minimap, terrain, combat, at, npcName};
        const m = client ? modelFromClient(common, client, family, held) : modelFromRecords(common, held);
        return {...m, targeting};
        // landed: the client state changes in place.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [
        flags,
        item,
        held,
        bankMemory,
        combatLevel,
        minimap,
        terrain,
        combat,
        at,
        npcName,
        client,
        family,
        landed,
        targeting,
    ]);
    useEffect(() => {
        play?.setModel(model);
    }, [play, model]);
    // Watching, nothing is sent (docs/2026-12-09-map-client.md §13.6): the bank's memory is the page's own.
    const onCommand = (c: Command) => {
        if (c.kind === "bank_close" && model.bank?.memory === true) {
            setMemoryOf(null);
            return;
        }
        if (playing) return play?.onCommand(c);
    };
    return (
        <StockGuiLayer
            model={model}
            scale={scale}
            onCommand={onCommand}
            onBankMemory={() => setMemoryOf(bankMemory || !held?.bank ? null : subject.id)}
            world={playing ? play?.world : undefined}
            onHandle={play?.onHandle}
            playing={playing}
            onCamera={onCamera}
            onChatTab={onChatTab}
            onScale={onScale}
            scenery={scenery}
            rotation={() => {
                const y = camera.current?.yaw;
                return y === undefined ? null : rotationOf(y);
            }}
        />
    );
}
