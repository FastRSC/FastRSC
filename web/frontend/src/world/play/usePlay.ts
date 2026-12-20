// The page playing one of the owner's characters (docs/2026-11-24-world-map.md §7.8): its control over the map link,
// the controller every GUI and world command goes through, what a click on a view names, and the GUI's hooks for it.
import entitiesUrl from "@stock/entities.json?url";
import type {WorldPools} from "@rsc-map-renderer/livemap";
import {DEFAULT_POLICY, footprint, type PickedEntity} from "@rsc-map-renderer/world3d";
import {useCallback, useEffect, useMemo, useRef, useState} from "react";
import {MAP_PLAY} from "../../live/mapLink";
import {applyOption, showMessage} from "../own/client";
import type {OwnStreams} from "../own/streams";
import {type OwnView, VIEW_CUSTOM} from "../own/view";
import type {StockAssets} from "../stock/assets";
import {loadStockAssets} from "../stock/load";
import {touchSettings} from "../stock/touch";
import type {GuiEffect, GuiHost} from "../stock/screen";
import type {StockGuiHandle} from "../stock/StockGuiLayer";
import {AUTHENTIC_FLAGS, type ClientFlags, type Command, type GuiModel, type Targeting} from "../stock/model";
import {type ClientEntities, type EntitiesJson, entitiesFor, menuDefsOf} from "./entities";
import {ClientSide, encodeCommand} from "./encode";
import {PlayController, type PlayDefs} from "./controller";
import {type Playing, PlaySession} from "./session";
import type {Under} from "./types";
import {type HoverPick, sceneOf, underOf} from "./under";
import {listenViewClicks, type ViewTouch} from "./viewInput";
import {ClientWorld, minimapWalk, walkCommand} from "./walk";
import {WalkTo, walkToEntry} from "./walkTo";
import {pagePlanner} from "./pagePlanner";
import type {Collision} from "./collision";
import {loadCollision} from "./collisionLoad";
import type {Landscape} from "../stock/minimapLoad";
import {worldMenu} from "./worldMenu";

/** The URL's parameter naming the character the page plays. */
export const PLAY_PARAM = "play";

/** The page's "Walk to" in the world menu: just ahead of Walk here (LANDSCAPE_WALK_HERE, 920), which cannot reach it. */
const WALK_TO_PRIORITY = 919;

/** The most client frames one timer call runs, catching up on a page the browser held back. */
const MAX_CATCH_UP = 250;

/** The collision once it is loaded: no floor before then, so a client world waits on it as on a floor's load. */
function lazyCollision(get: () => Collision | null): Collision {
    const loaded = (): Collision => {
        const c = get();
        if (c === null) throw new Error("the collision is not loaded");
        return c;
    };
    return {
        get layout() {
            return loaded().layout;
        },
        get defs() {
            return loaded().defs;
        },
        floor: (plane) => get()?.floor(plane) ?? null,
    };
}

let entitiesJson: Promise<EntitiesJson> | null = null;

function loadEntities(): Promise<EntitiesJson> {
    entitiesJson ??= fetch(entitiesUrl)
        .then((r) => {
            if (!r.ok) throw new Error(`${entitiesUrl} → ${r.status}`);
            return r.json() as Promise<EntitiesJson>;
        })
        .catch((e: unknown) => {
            entitiesJson = null;
            throw e;
        });
    return entitiesJson;
}

/** What the GUI of the played character is handed. */
export interface PlayGui {
    onCommand: (c: Command) => GuiEffect | undefined;
    world: GuiHost["world"];
    onHandle: (h: StockGuiHandle | null) => void;
    /** Called by the GUI with the model it draws: what commands are encoded against. */
    setModel: (m: GuiModel) => void;
    targeting: Targeting | null;
}

export interface PlayState {
    playing: Playing | null;
    granted: boolean;
    /** The played character's own view, once its stream is in. */
    view: OwnView | null;
    /** The client's own world, followed from the stream's seed. */
    clientWorld: ClientWorld | null;
    play: (name: string) => void;
    stop: () => void;
    gui: PlayGui;
    /** The views' hover report, while the page plays: what a click names. */
    onHoverPick: (pick: PickedEntity | null, tile: {x: number; z: number} | null) => void;
    /** The map's "Walk to" under way, or stopped with its reason shown; null for none. */
    walk: WalkTo | null;
    /** Its control's Cancel: the walk ends where the character stands. */
    cancelWalk: () => void;
    /** Its stopped reason seen. */
    dropWalk: () => void;
    /**
     * The played character, whose stream the client's world did not follow from its seed: the INTEREST lets it go and
     * asks for it again, so it seeds afresh.
     */
    reseed: string | null;
}

/** The played character's stream: the slot asked for under its name. */
function viewOf(streams: OwnStreams, names: readonly string[], name: string | null): OwnView | null {
    if (name == null) return null;
    const lc = name.toLowerCase();
    for (const [slot, {view}] of streams.all()) if (names[slot]?.toLowerCase() === lc) return view;
    return null;
}

/** Where the drawn world's pick stands, for the character's own view: its kind, tile and id. */
function hoverOf(p: PickedEntity | null, drawn: WorldPools): HoverPick | null {
    if (!p) return null;
    if (p.kind === "player" && p.serverIndex != null) {
        const e = drawn.players.find((m) => m.serverIndex === p.serverIndex);
        return e ? {kind: "player", x: e.x, z: e.z, id: null} : null;
    }
    if (p.kind === "npc" && p.serverIndex != null) {
        const e = drawn.npcs.find((m) => m.serverIndex === p.serverIndex);
        return e ? {kind: "npc", x: e.x, z: e.z, id: p.npcId} : null;
    }
    if (p.kind === "object" && p.foot) return {kind: "object", x: p.foot.x0, z: p.foot.z0, id: p.npcId};
    if ((p.kind === "boundary" || p.kind === "item") && p.at) {
        return {kind: p.kind, x: p.at.x, z: p.at.z, id: p.npcId, dir: p.dir ?? null};
    }
    return null;
}

/**
 * The page's play. `world` the watched world, `flags` its realm's; `streams` and `names` the own streams by INTEREST
 * slot; `drawn` the world the views draw; `touch` the Android client's menus; `told` the words of a refusal or an end.
 */
export function usePlay({
    world,
    flags,
    streams,
    names,
    landed,
    drawn,
    touch,
    told,
    initial,
    root,
    realmKey,
}: {
    /** The realm's bake root, whose nav files the Walk to planner reads. */
    root: string;
    /** The realm's key, which names its walker file there. */
    realmKey: string;
    world: number | null;
    flags: ClientFlags | undefined;
    streams: OwnStreams;
    names: readonly string[];
    landed: number;
    drawn: WorldPools;
    touch: boolean;
    told: (words: string) => void;
    initial: string | null;
}): PlayState {
    const [playing, setPlaying] = useState<Playing | null>(null);
    // A refusal's or an end's words, each its own object, told once.
    const [notice, setNotice] = useState<{words: string} | null>(null);
    const toldRef = useRef(told);
    useEffect(() => {
        toldRef.current = told;
    });
    useEffect(() => {
        if (notice !== null) toldRef.current(notice.words);
    }, [notice]);
    const session = useMemo(
        () =>
            new PlaySession(MAP_PLAY, (p, words) => {
                setPlaying(p);
                if (words != null) setNotice({words});
            }),
        [],
    );
    useEffect(() => () => session.close(), [session]);
    // The address's character, asked for once the watched world is known.
    const initialRef = useRef(initial);
    useEffect(() => {
        const name = initialRef.current;
        if (name == null || world == null) return;
        initialRef.current = null;
        session.play(world, name);
    }, [session, world]);
    // Another world watched: the character is played on its own world, not this one.
    useEffect(() => {
        if (playing != null && world != null && playing.world !== world) session.stop();
    }, [session, world, playing]);

    const view = viewOf(streams, names, playing?.name ?? null);
    const granted = playing?.state.state === "granted";
    const viewRef = useRef(view);
    const drawnRef = useRef(drawn);
    const flagsRef = useRef(flags);
    const grantedRef = useRef<number | null>(null);
    useEffect(() => {
        viewRef.current = view;
        drawnRef.current = drawn;
        flagsRef.current = flags;
        grantedRef.current = granted ? playing.id : null;
    });

    // The client's collision for its walks: the realm's landscape, its floors as they load.
    const landscape: Landscape = flags?.customLandscape === true ? "custom" : "authentic";
    const collisionRef = useRef<{of: Landscape; c: Collision} | null>(null);
    useEffect(() => {
        if (playing == null || collisionRef.current?.of === landscape) return;
        let alive = true;
        loadCollision(landscape, () => undefined).then(
            (c) => {
                if (alive) collisionRef.current = {of: landscape, c};
            },
            (e: unknown) => console.warn("collision", e),
        );
        return () => {
            alive = false;
        };
    }, [playing, landscape]);

    // The client's own world, following the played character's stream from its seed (play/clientWorld.ts); a stream
    // seeded before the page played is asked to seed again.
    const namesRef = useRef(names);
    const landscapeRef = useRef(landscape);
    useEffect(() => {
        namesRef.current = names;
        landscapeRef.current = landscape;
    });
    const [followed, setFollowed] = useState<{view: OwnView; world: ClientWorld} | null>(null);
    const playName = playing?.name ?? null;
    useEffect(() => {
        if (playName == null) return;
        const lc = playName.toLowerCase();
        const take = (slot: number, v: OwnView) => {
            if (namesRef.current[slot]?.toLowerCase() !== lc || v.layout.view !== VIEW_CUSTOM) return;
            const of = landscapeRef.current;
            const w = new ClientWorld(
                lazyCollision(() => (collisionRef.current?.of === of ? collisionRef.current.c : null)),
                flagsRef.current?.movePerFrame ?? AUTHENTIC_FLAGS.movePerFrame,
            );
            w.follow(v);
            setFollowed({view: v, world: w});
        };
        streams.onSeed = take;
        return () => {
            if (streams.onSeed === take) streams.onSeed = null;
        };
    }, [streams, playName]);
    const clientWorld = followed !== null && followed.view === view ? followed.world : null;
    const reseed = view !== null && view.layout.view === VIEW_CUSTOM && clientWorld === null ? playName : null;
    const clientWorldRef = useRef(clientWorld);
    useEffect(() => {
        clientWorldRef.current = clientWorld;
    });
    // The client's frames, C_FPS a second, as many as are due: a page held back catches up.
    useEffect(() => {
        if (!clientWorld) return;
        const frameMs = 1000 / (flagsRef.current?.fps ?? AUTHENTIC_FLAGS.fps);
        const start = performance.now();
        let done = 0;
        const timer = window.setInterval(() => {
            const due = Math.min(Math.floor((performance.now() - start) / frameMs), done + MAX_CATCH_UP);
            for (; done < due; done++) {
                if (!clientWorld.update()) {
                    done = due;
                    break;
                }
            }
            // The stock client would have logged out: the page's control of the character ends with it.
            if (clientWorld.closed) {
                window.clearInterval(timer);
                session.stop();
            }
        }, frameMs);
        return () => window.clearInterval(timer);
    }, [clientWorld, session]);

    const [entities, setEntities] = useState<EntitiesJson | null>(null);
    useEffect(() => {
        if (playing == null || entities != null) return;
        let alive = true;
        loadEntities().then(
            (j) => alive && setEntities(j),
            (e: unknown) => console.warn("entities", e),
        );
        return () => {
            alive = false;
        };
    }, [playing, entities]);
    const modelRef = useRef<GuiModel | null>(null);
    const setModel = useCallback((m: GuiModel) => {
        modelRef.current = m;
    }, []);
    // The spells and item descriptions, the stock GUI's own.
    const assetsRef = useRef<StockAssets | null>(null);
    useEffect(() => {
        if (playing == null || assetsRef.current != null) return;
        loadStockAssets().then(
            (a) => {
                assetsRef.current = a;
            },
            () => undefined,
        );
    }, [playing]);
    const questDone = useCallback(
        (id: number) => view?.client.quests?.some((q) => q.id === id && q.complete) === true,
        [view],
    );
    // The client's definitions under the realm's flags; the Rune Mysteries change follows the quest list as it lands.
    const defs = useMemo<ClientEntities | null>(
        () => (entities && flags ? entitiesFor(entities, flags, questDone) : null),
        // landed: the quest list changes in place.
        // eslint-disable-next-line react-hooks/exhaustive-deps
        [entities, flags, questDone, landed],
    );
    const defsRef = useRef(defs);
    useEffect(() => {
        defsRef.current = defs;
    });

    const [targeting, setTargeting] = useState<Targeting | null>(null);
    const handleRef = useRef<StockGuiHandle | null>(null);
    const onHandle = useCallback((h: StockGuiHandle | null) => {
        handleRef.current = h;
    }, []);
    // The controller is the control's, with what the client keeps of its own: a new one for each.
    const controllerRef = useRef<PlayController | null>(null);
    const playId = playing?.id ?? null;
    useEffect(() => {
        if (playId === null) return;
        const side = new ClientSide();
        const playDefs: PlayDefs = {
            spell: (id) => {
                const a = assetsRef.current;
                const spells = flagsRef.current?.equipmentTab === true ? a?.defs.spellsEquipmentTab : a?.defs.spells;
                return spells?.[id] ?? null;
            },
            objectSize: (id) => {
                const d = defsRef.current?.object(id);
                return {w: d?.w ?? 1, h: d?.h ?? 1};
            },
            npcDescription: (id) => defsRef.current?.npc(id)?.description ?? "",
            objectDescription: (id) => defsRef.current?.object(id)?.description ?? "",
            doorDescription: (id) => defsRef.current?.door(id)?.description ?? "",
            itemDescription: (id) => assetsRef.current?.description(id, false, false) ?? "",
            itemName: (id) => modelRef.current?.item(id)?.name ?? "",
        };
        const c: PlayController = new PlayController({
            granted: () => grantedRef.current !== null,
            send: (cmd) => {
                const id = grantedRef.current;
                const m = modelRef.current;
                if (id === null || m === null) return;
                const bytes = encodeCommand(cmd, {model: m, side});
                if (bytes !== null) MAP_PLAY.command(id, bytes);
                // The client sets its own copy of an option as it sends it; the server sends none back.
                const v = viewRef.current;
                if (cmd.kind === "option" && v) applyOption(v.client, cmd.index, cmd.value);
            },
            walk: (target) => {
                const w = clientWorldRef.current;
                return w ? walkCommand(w, target) : null;
            },
            minimapWalk: (x, z) => {
                const w = clientWorldRef.current;
                return w ? minimapWalk(w, {x, z}) : null;
            },
            view: () => {
                const v = viewRef.current;
                if (!v) return null;
                return {
                    self: {x: v.self.x, z: v.self.y},
                    holds: (npc, i) => clientWorldRef.current?.mob(npc, i) != null,
                    sceneryAt: (x, z) => {
                        const o = v.sceneryOn(x, z);
                        return o ? {id: o.id, dir: o.dir ?? 0} : null;
                    },
                    boundaryAt: (x, z, dir) => {
                        const b = [...v.boundaries.values()].find(
                            (t) => t.x === x && t.y === z && (t.dir ?? 0) === dir,
                        );
                        return b ? {id: b.id} : null;
                    },
                };
            },
            model: () => modelRef.current,
            defs: playDefs,
            message: (text, type) => {
                const v = viewRef.current;
                if (!v) return;
                showMessage(v.client, text, type);
                handleRef.current?.redraw();
            },
            changed: () => setTargeting(c.targeting),
        });
        controllerRef.current = c;
        return () => {
            c.reset();
            if (controllerRef.current === c) controllerRef.current = null;
        };
    }, [playId]);

    const underRef = useRef<Under | null>(null);
    const onHoverPick = useCallback((pick: PickedEntity | null, tile: {x: number; z: number} | null) => {
        const v = viewRef.current;
        const d = defsRef.current;
        if (grantedRef.current === null || !v || !d) return;
        underRef.current = underOf(v, hoverOf(pick, drawnRef.current), tile, (x, z, dir, id) => {
            const o = d.object(id);
            return footprint(x, z, dir, o?.w ?? 1, o?.h ?? 1);
        });
        handleRef.current?.redraw();
    }, []);
    const worldEntries = useCallback<NonNullable<GuiHost["world"]>>(
        (add) => {
            const v = viewRef.current;
            const d = defsRef.current;
            const u = underRef.current;
            const m = modelRef.current;
            const c = controllerRef.current;
            const w = clientWorldRef.current;
            if (grantedRef.current === null || !v || !d || !u || !m || !c) return;
            // No world to click: the client draws none (ClientWorld.worldDrawn), or sleeps, taking no click on it.
            if (w?.worldDrawn() !== true || m.sleep !== null) return;
            const base = m.stats?.base ?? [];
            const scene = sceneOf(v, base, flagsRef.current?.membersWorld ?? true, touch);
            if (m.flags.parties && m.party) {
                scene.party = {
                    names: [0, 1, 2, 3, 4].map((i) => m.partyMembers.at(i)?.name ?? ""),
                    total: m.partyMembers.at(0)?.total ?? 0,
                };
            }
            worldMenu(
                u,
                scene,
                menuDefsOf(d, (id) => m.item(id)?.name ?? ""),
                c.targeting,
                add,
            );
            // A tile out of the client's reach: the page's Walk to, ahead of Walk here, which cannot reach it.
            const far = u.tile && c.targeting === null ? walkToEntry(v, u.tile) : null;
            if (far) add(far.label, far.actor, WALK_TO_PRIORITY, {kind: "walk_to", x: far.tile.x, z: far.tile.z});
        },
        [touch],
    );

    // The views' clicks, while the control is granted.
    useEffect(() => {
        if (!granted) return;
        underRef.current = null;
        const stops: (() => void)[] = [];
        const act = (button: "primary" | "secondary", x: number, y: number) => handleRef.current?.click(button, x, y);
        const touch: ViewTouch = {
            settings: () => touchSettings(modelRef.current ?? {options: null}),
            lift: (press, x, y) => handleRef.current?.lift(press, x, y),
            swipe: (press, from, to) => handleRef.current?.swipe(press, from, to),
        };
        const w3d = document.getElementById("world3d-view");
        if (w3d) stops.push(listenViewClicks(w3d, () => w3d.querySelector("canvas"), act, touch));
        const map = document.getElementById("map");
        if (map) stops.push(listenViewClicks(map, () => map, act, touch));
        return () => {
            for (const s of stops) s();
        };
    }, [granted]);

    const play = useCallback(
        (name: string) => {
            if (world != null) session.play(world, name);
        },
        [session, world],
    );
    const stop = useCallback(() => session.stop(), [session]);

    // Walk to: one trip at a time, driven through the controller, told each tick of the character's stream.
    const [walk, setWalk] = useState<WalkTo | null>(null);
    const startWalk = useCallback(
        (x: number, z: number) => {
            const controller = controllerRef.current;
            if (!controller) return;
            let send: (c: Command) => boolean = () => false;
            const trip = new WalkTo(
                {x, z},
                {
                    planner: pagePlanner(root, realmKey),
                    walk: (t) => {
                        const w = clientWorldRef.current;
                        return w ? walkCommand(w, t) : null;
                    },
                    send: (c) => void send(c),
                    objectSize: (id) => {
                        const o = defsRef.current?.object(id);
                        return o ? {w: o.w, h: o.h} : null;
                    },
                    policy: DEFAULT_POLICY,
                },
            );
            send = controller.drive((c) => trip.onUserCommand(c));
            setWalk((old) => {
                old?.cancel(false);
                return trip;
            });
        },
        [root, realmKey],
    );
    useEffect(() => {
        if (walk && view && !walk.done) walk.tick(view);
    }, [walk, view, landed]);
    // On arrival, or cancelled (by the player's own click or Cancel), the walk goes; any other stop stays for its reason
    // to be read.
    useEffect(() => {
        if (!walk) return;
        return walk.subscribe(() => {
            const s = walk.status;
            if (s.state === "arrived" || (s.state === "stopped" && s.reason === "cancelled")) {
                setWalk((w) => (w === walk ? null : w));
            }
        });
    }, [walk]);
    // Control gone, another character, or the page closed: the walk ends where it is, and goes as it is cancelled.
    useEffect(() => {
        if (!granted) walk?.cancel(false);
    }, [granted, walk]);
    useEffect(() => () => walk?.cancel(false), [walk]);
    const cancelWalk = useCallback(() => walk?.cancel(), [walk]);
    const dropWalk = useCallback(() => {
        walk?.cancel(false);
        setWalk(null);
    }, [walk]);

    const onCommand = useCallback(
        (c: Command) => {
            if (c.kind !== "walk_to") return controllerRef.current?.command(c);
            if (grantedRef.current !== null) startWalk(c.x, c.z);
        },
        [startWalk],
    );
    const gui = useMemo<PlayGui>(
        () => ({onCommand, world: worldEntries, onHandle, setModel, targeting}),
        [onCommand, worldEntries, onHandle, setModel, targeting],
    );
    return {
        playing,
        granted,
        view,
        clientWorld,
        play,
        stop,
        gui,
        onHoverPick,
        walk: granted ? walk : null,
        cancelWalk,
        dropWalk,
        reseed,
    };
}
