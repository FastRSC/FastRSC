import type {WorldPools} from "@livemap";
import {fetchFloors, getItemDefsFull, type ItemDefFull, terrainPngUrl} from "@livemap/api";
import {type HoldingsSource, useCardHoldings} from "@livemap/holdings";
import {useEffect, useMemo, useState} from "react";
import type {ClientState} from "../own/client.ts";
import {itemsOf, modelFromClient, modelFromRecords} from "./guiModel.ts";
import type {ClientFlags, Command, MinimapTerrain, MinimapView} from "./model.ts";
import type {StockScale} from "./scale.ts";
import {floorTiles, minimapTerrain} from "./terrain.ts";
import {StockGuiLayer} from "./StockGuiLayer.tsx";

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
}

/**
 * The 3D camera's yaw in degrees (0 north up, turning towards the east) as the client's cameraRotation, 0 to 255,
 * north up at 128 (mudclient.java:12383 turns it).
 */
export function rotationOf(yaw: number): number {
    return (128 - Math.round((yaw / 360) * 256)) & 255;
}

/** The minimap's view from the map's world round `at`. */
export function minimapOf(
    world: WorldPools,
    at: {x: number; z: number},
    yaw: number,
    self: number | null,
    friends: ReadonlySet<string>,
): MinimapView {
    return {
        self: at,
        rotation: rotationOf(yaw),
        npcs: world.npcs.map((n) => ({x: n.x, z: n.z})),
        players: world.players
            .filter((p) => p.serverIndex !== self)
            .map((p) => ({x: p.x, z: p.z, friend: p.name != null && friends.has(p.name.toLowerCase())})),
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
    realm,
    staff,
    scale,
}: {
    subject: StockSubject;
    /** The 3D view's camera, whose yaw in degrees turns the minimap, which turns without the page drawing; null north up. */
    camera: {readonly current: {yaw?: number} | null};
    flags?: ClientFlags;
    /** The realm whose floors the minimap's terrain is read from, and whether its staff images are the viewer's. */
    realm: string;
    staff: boolean;
    scale: StockScale;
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
    // The minimap's terrain, from the 2D map's floor images, the public's where the viewer is served those.
    const [terrain, setTerrain] = useState<MinimapTerrain | null>(null);
    useEffect(() => {
        let alive = true;
        fetchFloors().then(
            (fl) => {
                if (!alive) return;
                const set = !staff && fl.imageSets?.includes("public") === true ? "public" : undefined;
                const tiles = floorTiles(
                    (f) => terrainPngUrl(f, set),
                    fl.width,
                    fl.floorHeight,
                    () => {
                        // A floor in: the terrain anew, so the model is drawn again.
                        if (alive)
                            setTerrain((t: MinimapTerrain | null) =>
                                t === null ? null : (x: number, z: number, w: number, h: number) => t(x, z, w, h),
                            );
                    },
                );
                setTerrain(() => minimapTerrain(tiles, fl.width, fl.floorHeight));
            },
            () => undefined,
        );
        return () => {
            alive = false;
            setTerrain(null);
        };
    }, [realm, staff]);
    const bankMemory = memoryOf === subject.id;
    const {client, family, landed, world, at, serverIndex, combatLevel} = subject;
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
    const friends = useMemo(
        () => new Set((client?.friends ?? []).filter((f) => f.online).map((f) => f.name.toLowerCase())),
        // landed: the client state changes in place.
        // eslint-disable-next-line react-hooks/exhaustive-deps
        [client, landed],
    );
    const minimap = useMemo(
        () => (at ? minimapOf(world, at, yaw, serverIndex, friends) : null),
        [world, at, yaw, serverIndex, friends],
    );
    const model = useMemo(() => {
        const common = {flags, item, bankMemory, combatLevel, minimap, terrain};
        return client ? modelFromClient(common, client, family, held) : modelFromRecords(common, held);
        // landed: the client state changes in place.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [flags, item, held, bankMemory, combatLevel, minimap, terrain, client, family, landed]);
    // Nothing is sent until control exists (docs/2026-12-09-map-client.md §13.6): the bank's memory is the page's own.
    const onCommand = (c: Command) => {
        if (c.kind === "bank_close" && model.bank?.memory === true) setMemoryOf(null);
    };
    return (
        <StockGuiLayer
            model={model}
            scale={scale}
            onCommand={onCommand}
            onBankMemory={() => setMemoryOf(bankMemory || !held?.bank ? null : subject.id)}
        />
    );
}
