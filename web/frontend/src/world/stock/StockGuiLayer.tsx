import {wholeThousands} from "@rsc-map-renderer/world3d/numbers.ts";
import {useEffect, useRef, useState} from "react";
import {crownsOf, type StockAssets} from "./assets.ts";
import type {ChatTab} from "./chatBox.ts";
import {keyboardButtonAt, shownOf, StockGui} from "./gui.ts";
import {AutoCamera, type CameraGround} from "./camera.ts";
import {
    autoArrow,
    cameraFrame,
    cameraKeyDown,
    FRAME_MS,
    functionKey,
    heldCameraKey,
    pageKeysRecall,
    type CameraMove,
} from "./keys.ts";
import {loadStockAssets} from "./load.ts";
import {CHAT_TOUCH_PX, swipe, type SwipeScene, TouchPress, touchSettings} from "./touch.ts";
import type {Command, GuiModel} from "./model.ts";
import type {GuiEffect, GuiHost} from "./screen.ts";
import {spriteOfImage} from "./sleep.ts";
import {Surface, type Sprite} from "./surface.ts";
import {
    cycleStockScaling,
    imageRendering,
    readStockScaling,
    scaleFor,
    stepStockScale,
    stockScales,
    type StockScale,
    writeStockScaling,
} from "./scale.ts";

/** What the page tells the GUI from outside it while it plays: a click on a view, and that the world under it changed. */
export interface StockGuiHandle {
    /** A click on a view at the page point, the client's left (primary) or right button, as the client's own. */
    click(button: "primary" | "secondary", clientX: number, clientY: number): void;
    /** What is under the pointer changed: the hover line drawn again. */
    redraw(): void;
    /** A finger's press on a view lifted at the page point (TouchPress.lift). */
    lift(press: TouchPress, clientX: number, clientY: number): void;
    /** A finger's swipe on a view, one step between page points. */
    swipe(press: TouchPress, from: {x: number; y: number}, to: {x: number; y: number}): void;
}

/** A finger moving further than this, CSS pixels, is a swipe, not a press: GestureDetector's touch slop. */
const SLOP_PX = 8;

/** A floor's rows in the map's z (World.java's 944). */
const FLOOR_ROWS = 944;

/** Client pixels at the foot the chat box's line and tabs take while playing (mudclient.java:2371-2380). */
const CHAT_STRIP_PX = 30;

/** The sleeping word's image (an image file, PacketHandler.java:2437-2453) as a sprite. */
async function decodeImage(bytes: Uint8Array): Promise<Sprite> {
    const bitmap = await createImageBitmap(new Blob([bytes.slice()]));
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    const ctx = canvas.getContext("2d");
    if (ctx === null) throw new Error("no 2d context");
    ctx.drawImage(bitmap, 0, 0);
    bitmap.close();
    return spriteOfImage(canvas.width, canvas.height, ctx.getImageData(0, 0, canvas.width, canvas.height).data);
}

/** The auto camera's ground: the character's tile and the scenery round it, none where the page gives none. */
function groundOf(at: {x: number; z: number}, scenery: ((x: number, z: number) => boolean) | undefined): CameraGround {
    return {x: at.x, z: at.z, scenery: scenery ?? (() => false)};
}

/** Whether a key press is the page's to take: not while one types in another field. */
function typingElsewhere(e: KeyboardEvent, own: HTMLInputElement | null): boolean {
    const t = e.target;
    if (t === own) return false;
    return t instanceof HTMLElement && (t.isContentEditable || t.tagName === "INPUT" || t.tagName === "TEXTAREA");
}

/**
 * The stock game GUI over the map (docs/2026-12-09-map-client.md §13): a canvas over the map's centre, columns and
 * rail, drawn at the client's pixel size and scaled up, taking the pointer only where the GUI is. A mouse works as the
 * PC client's; touch as the Android client's (§13.4).
 */
export function StockGuiLayer({
    model,
    onCommand,
    onBankMemory,
    scale: scaleSetting,
    world,
    onHandle,
    playing = false,
    onCamera,
    onChatTab,
    onScale,
    scenery,
    rotation,
}: {
    model: GuiModel;
    onCommand: (c: Command) => GuiEffect | undefined;
    /** `B`: the bank as last banked, opened or closed. */
    onBankMemory: () => void;
    scale: StockScale;
    /** While the page plays: the world's menu entries under the pointer. */
    world?: GuiHost["world"];
    onHandle?: (h: StockGuiHandle | null) => void;
    /** The page plays the character: its input boxes, chat box, sleep screen and keys (gui.ts `playing`). */
    playing?: boolean;
    /** The camera keys' moves while playing. */
    onCamera?: (move: CameraMove) => void;
    /** A chat box tab chosen while playing. */
    onChatTab?: (tab: ChatTab) => void;
    /** F11 and F12's scale, which the page keeps as its setting. */
    onScale?: (scale: StockScale) => void;
    /**
     * Whether a tile (z with its floor's rows) has scenery in the region the character's client holds (camera.ts
     * sceneryAt), for the auto camera's view; without it the auto camera never finds its view blocked.
     */
    scenery?: (x: number, z: number) => boolean;
    /**
     * The 3D camera's rotation as the client's cameraRotation (StockGuiFor rotationOf), which the auto camera turns on
     * from when it takes over; null where unknown.
     */
    rotation?: () => number | null;
}) {
    const boxRef = useRef<HTMLDivElement>(null);
    const canvasRef = useRef<HTMLCanvasElement>(null);
    const keysRef = useRef<HTMLInputElement>(null);
    const [assets, setAssets] = useState<StockAssets | null>(null);
    const [size, setSize] = useState<{w: number; h: number; dpr: number} | null>(null);
    const [gui] = useState(() => new StockGui());
    const modelRef = useRef(model);
    const commandRef = useRef(onCommand);
    const memoryRef = useRef(onBankMemory);
    const worldRef = useRef(world);
    const cameraRef = useRef(onCamera);
    const chatTabRef = useRef(onChatTab);
    const scaleRef = useRef(onScale);
    const sceneryRef = useRef(scenery);
    const rotationRef = useRef(rotation);
    const playingRef = useRef(playing);
    const [scaling, setScaling] = useState(readStockScaling);
    const [camera] = useState(() => new AutoCamera());
    const drawRef = useRef<() => void>(() => undefined);
    const firstPersonRef = useRef(false);
    const interlaceRef = useRef(false);

    /** The auto camera's frame (camera.ts), as the model moves: its angle sent where it turns. */
    const autoFrame = () => {
        const model = modelRef.current;
        const at = model.at;
        if (!playingRef.current || at === null || model.settings?.camera !== 1 || firstPersonRef.current) return;
        const before = camera.angle;
        const plane = Math.floor(at.z / FLOOR_ROWS);
        camera.frame(groundOf(at, sceneryRef.current), plane, model.options?.hideRoofs ?? false);
        if (camera.angle !== before) cameraRef.current?.({kind: "angle", angle: camera.angle});
    };

    useEffect(() => {
        let alive = true;
        loadStockAssets().then(
            (a) => {
                if (alive) setAssets(a);
            },
            () => undefined,
        );
        return () => {
            alive = false;
        };
    }, []);

    useEffect(() => {
        const box = boxRef.current;
        if (!box) return;
        const measure = () => setSize({w: box.clientWidth, h: box.clientHeight, dpr: window.devicePixelRatio || 1});
        const observer = new ResizeObserver(measure);
        observer.observe(box);
        return () => observer.disconnect();
    }, []);

    useEffect(() => {
        modelRef.current = model;
        commandRef.current = onCommand;
        memoryRef.current = onBankMemory;
        worldRef.current = world;
        cameraRef.current = onCamera;
        chatTabRef.current = onChatTab;
        scaleRef.current = onScale;
        sceneryRef.current = scenery;
        rotationRef.current = rotation;
        playingRef.current = playing;
        drawRef.current();
        autoFrame();
    });

    useEffect(() => {
        const canvas = canvasRef.current;
        const keys = keysRef.current;
        if (!canvas || !keys || !assets || !size) return;
        const deviceW = Math.round(size.w * size.dpr);
        const deviceH = Math.round(size.h * size.dpr);
        const k = scaleFor(scaleSetting, deviceW, deviceH, size.dpr);
        const w = Math.max(1, Math.floor(deviceW / k));
        const h = Math.max(1, Math.floor(deviceH / k));
        canvas.width = w;
        canvas.height = h;
        // CSS pixels a client pixel takes.
        const css = k / size.dpr;
        canvas.style.width = `${w * css}px`;
        canvas.style.height = `${h * css}px`;
        canvas.style.imageRendering = imageRendering(scaling);
        const s = new Surface(w, h, assets.fonts);
        s.crowns = crownsOf(assets);
        const ctx = canvas.getContext("2d");
        if (!ctx) return;
        const image = ctx.createImageData(w, h);
        const grid = boxRef.current?.parentElement;
        let frame = 0;
        const host: GuiHost = {
            command: (c: Command) => {
                const e = commandRef.current(c);
                if (e) gui.effect(e);
            },
            num: wholeThousands,
            chatTab: (tab: ChatTab) => chatTabRef.current?.(tab),
            openUrl: (url: string) => window.open(url, "_blank", "noopener"),
            world: (add, touch) => worldRef.current?.(add, touch),
        };
        const wants = () => gui.wantsPointer(w, gui.pointer.x, gui.pointer.y, modelRef.current, h);
        // The sleeping word's image, decoded as it comes; until then, or where it does not decode, the box is empty.
        let sleepImage: Uint8Array | null = null;
        const decodeSleep = (bytes: Uint8Array | null) => {
            if (bytes === sleepImage) return;
            sleepImage = bytes;
            gui.sleepSprite = null;
            if (bytes === null) return;
            decodeImage(bytes).then(
                (sprite) => {
                    if (sleepImage !== bytes) return;
                    gui.sleepSprite = sprite;
                    draw();
                },
                () => undefined,
            );
        };
        let wasAsking = false;
        const draw = () => {
            if (frame !== 0) return;
            frame = requestAnimationFrame(() => {
                frame = 0;
                const model = modelRef.current;
                const playing = playingRef.current;
                gui.playing = playing;
                gui.now = performance.now();
                gui.keyboardShown = document.activeElement === keys;
                // The game screen's surface interlaced as F1 left it, the GUI over the scene included (:5302).
                s.interlace = playing && interlaceRef.current;
                decodeSleep(playing ? (model.sleep?.image ?? null) : null);
                gui.draw(s, assets, model, host);
                // A box asking for words, on touch, raises the keyboard as the Android client does; a browser may hold
                // it back until the next tap, which the keyboard button then gives.
                const asking = playing && (gui.prompts.prompt !== null || model.sleep !== null);
                if (asking && !wasAsking && gui.touch) keys.focus();
                wasAsking = asking;
                if (playing) grid?.style.setProperty("--stock-chat-h", `${CHAT_STRIP_PX * css}px`);
                else grid?.style.removeProperty("--stock-chat-h");
                s.toRgba(image.data);
                ctx.putImageData(image, 0, 0);
                canvas.style.pointerEvents = wants() ? "auto" : "none";
                const shown = shownOf(gui, modelRef.current);
                canvas.dataset.tab = shown.tab;
                canvas.dataset.screen = shown.screen;
                canvas.dataset.scale = String(k);
                canvas.dataset.menu = JSON.stringify(gui.menuLines(s));
                // The rail's controls would show through an open panel's or screen's translucent boxes: they step aside
                // for it (the option menu, at the top left, leaves them).
                const covers = shown.tab !== "" || shown.screen.split(" ").some((n) => n !== "" && n !== "menu");
                if (covers) grid?.setAttribute("data-stock-open", "");
                else grid?.removeAttribute("data-stock-open");
                // A held button scrolls the client's lists frame by frame; the click cross, the sleep screen and the chat
                // box's fading lines and flashing tabs change by themselves.
                const moving =
                    gui.animating(gui.now) || (playing && (model.sleep !== null || gui.chat.animating(gui.now)));
                if (gui.pointer.down !== 0 || moving) draw();
            });
        };
        drawRef.current = draw;
        const pointAt = (clientX: number, clientY: number) => {
            const r = canvas.getBoundingClientRect();
            gui.pointer.x = Math.floor((clientX - r.left) / css);
            gui.pointer.y = Math.floor((clientY - r.top) / css);
        };
        const at = (e: PointerEvent | WheelEvent) => pointAt(e.clientX, e.clientY);
        // A press's lift (TouchPress.lift): the left button, or the menu put down.
        const lifted = (press: TouchPress) => {
            const lift = press.lift(performance.now(), gui.pointer.x, gui.pointer.y, gui.menuBox(s));
            if (lift === "click") gui.click = 1;
            else if (lift === "close_menu") gui.closeMenu();
            draw();
        };
        // One step of a swipe (InputImpl.onScroll, touch.ts swipe), in the screen's pixels: the zoom, the tilt the
        // client shows only in first person (getCameraPitch, mudclient.java:18945-18947), the manual camera's turn or
        // the auto camera's arrow, and runScroll's line: an open panel's or the bank's list, else the chat box's.
        const swipeStep = (press: TouchPress, from: {x: number; y: number}, to: {x: number; y: number}) => {
            const model = modelRef.current;
            const dpr = size.dpr;
            const foot = canvas.getBoundingClientRect().bottom;
            const scene: SwipeScene = {
                menuOpen: gui.menuBox(s) !== null,
                panelOpen: gui.showUiTab !== 0,
                chatList: gui.chat.scrollable() && (foot - Math.max(to.y, press.y)) * dpr <= CHAT_TOUCH_PX,
                bank: model.bank !== null,
                cameraAuto: model.settings?.camera === 1,
            };
            const dx = (from.x - to.x) * dpr;
            const dy = (from.y - to.y) * dpr;
            for (const m of swipe(press.settings, scene, dx, dy, (to.y - press.y) * dpr, k)) {
                if (m.kind === "zoom") cameraRef.current?.({kind: "zoom", by: m.by});
                else if (m.kind === "pitch") {
                    if (firstPersonRef.current) cameraRef.current?.({kind: "pitch", by: m.by});
                } else if (m.kind === "turn") cameraRef.current?.({kind: "turn", degrees: (-m.by * 360) / 256});
                else if (m.kind === "arrow") {
                    if (m.left) camera.left = true;
                    else camera.right = true;
                } else if (gui.showUiTab !== 0 || model.bank !== null || gui.partySetup.visible) {
                    gui.pointer.wheel = (gui.pointer.wheel ?? 0) + m.by;
                } else gui.chat.wheel(s, m.by);
            }
            draw();
        };
        onHandle?.({
            click: (button, clientX, clientY) => {
                pointAt(clientX, clientY);
                gui.click = button === "secondary" ? 2 : 1;
                draw();
            },
            redraw: draw,
            lift: (press, clientX, clientY) => {
                gui.touch = true;
                pointAt(clientX, clientY);
                lifted(press);
            },
            swipe: swipeStep,
        });
        // A finger on the GUI (touch.ts TouchPress): the pointer goes to it as it lands and moves; the right button as
        // its timer runs out, its lift and its swipe as the options have them (InputImpl.java:44-144, :316-365).
        let touch: {press: TouchPress; timer: number; last: {x: number; y: number}} | null = null;
        const touchDown = (e: PointerEvent) => {
            gui.touch = true;
            at(e);
            gui.pointer.down = 0;
            const press = new TouchPress(
                touchSettings(modelRef.current),
                e.clientX,
                e.clientY,
                performance.now(),
                SLOP_PX,
            );
            const t = {press, timer: 0, last: {x: e.clientX, y: e.clientY}};
            t.timer = window.setTimeout(() => {
                if (touch !== t || !press.right(performance.now())) return;
                gui.click = 2;
                // onShowPress holds the right button (InputImpl.java:54-63).
                gui.pointer.down = 2;
                draw();
            }, press.rightAfter);
            touch = t;
            draw();
        };
        const touchMove = (e: PointerEvent) => {
            const t = touch;
            if (!t) return;
            at(e);
            const from = t.last;
            t.last = {x: e.clientX, y: e.clientY};
            if (t.press.move(e.clientX, e.clientY, performance.now())) swipeStep(t.press, from, t.last);
            else draw();
        };
        const touchUp = (e: PointerEvent) => {
            const t = touch;
            if (!t) return;
            touch = null;
            window.clearTimeout(t.timer);
            at(e);
            lifted(t.press);
        };
        // A mouse press the GUI took, whose drag holds its button again each move.
        let pressed = false;
        const move = (e: PointerEvent) => {
            if (e.pointerType === "touch") {
                touchMove(e);
                return;
            }
            gui.touch = false;
            at(e);
            // mouseDragged holds the button dragging again (PC_Client orsc/ORSCApplet.java:718-719).
            if (pressed) gui.pointer.down = (e.buttons & 2) !== 0 ? 2 : (e.buttons & 1) !== 0 ? 1 : 0;
            canvas.style.pointerEvents = wants() ? "auto" : "none";
            draw();
        };
        // On the canvas a press is the GUI's; elsewhere a touch still moves the client's pointer, so a tap on the map
        // closes an open panel as a tap outside it does in the Android client.
        const down = (e: PointerEvent) => {
            if (e.pointerType === "touch") {
                gui.touch = true;
                const r = canvas.getBoundingClientRect();
                const x = Math.floor((e.clientX - r.left) / css);
                const y = Math.floor((e.clientY - r.top) / css);
                if (!gui.wantsPointer(w, x, y, modelRef.current, h)) {
                    at(e);
                    draw();
                    return;
                }
                e.preventDefault();
                e.stopPropagation();
                canvas.setPointerCapture(e.pointerId);
                // The keyboard opens in the tap's own handler, as browsers require.
                if (keyboardButtonAt(w, x, y)) {
                    if (document.activeElement === keys) keys.blur();
                    else keys.focus();
                }
                touchDown(e);
                return;
            }
            if (e.target !== canvas) {
                if (!takesLine(e)) return;
                e.stopPropagation();
            }
            at(e);
            gui.click = e.button === 2 ? 2 : 1;
            gui.pointer.down = e.button === 0 ? 1 : e.button === 2 ? 2 : 0;
            pressed = true;
            e.preventDefault();
            draw();
        };
        const up = (e: PointerEvent) => {
            if (e.pointerType === "touch") {
                touchUp(e);
                return;
            }
            gui.pointer.down = 0;
            pressed = false;
            draw();
        };
        const cancel = (e: PointerEvent) => {
            if (e.pointerType !== "touch" || !touch) return;
            window.clearTimeout(touch.timer);
            touch = null;
        };
        const leave = () => {
            if (gui.touch) return;
            gui.pointer.x = -1;
            gui.pointer.y = -1;
            draw();
        };
        const wheel = (e: WheelEvent) => {
            at(e);
            gui.pointer.wheel = (gui.pointer.wheel ?? 0) + Math.sign(e.deltaY);
            e.preventDefault();
            draw();
        };
        const clientAt = (e: MouseEvent): {x: number; y: number} => {
            const r = canvas.getBoundingClientRect();
            return {x: Math.floor((e.clientX - r.left) / css), y: Math.floor((e.clientY - r.top) / css)};
        };
        // The wheel over the chat box's open list scrolls it, wherever the map is under it.
        const chatWheel = (e: WheelEvent) => {
            if (e.target === canvas) return;
            const {x, y} = clientAt(e);
            if (x < 0 || x >= w || y < 0 || y >= h || !gui.wheelsChat(s, y, modelRef.current)) return;
            gui.chat.wheel(s, Math.sign(e.deltaY));
            e.preventDefault();
            e.stopPropagation();
            draw();
        };
        // A right click on a chat line (a left one with one mouse button) opens its menu, wherever the map is under it.
        const takesLine = (e: MouseEvent): boolean => {
            const one = modelRef.current.settings?.mouse === 1;
            if (e.button !== 2 && !(one && e.button === 0)) return false;
            const {x, y} = clientAt(e);
            return gui.takesLineClick(s, x, y, modelRef.current);
        };
        const lineMenu = (e: MouseEvent) => {
            if (e.target === canvas || !takesLine(e)) return;
            e.preventDefault();
            e.stopPropagation();
        };
        // The camera's keys held, read each 20 ms as the client's game loop reads them.
        const held = new Set<string>();
        let ticker = 0;
        const auto = () => modelRef.current.settings?.camera === 1;
        // The auto camera's arrows and Page keys are the manual camera's in first person (:12352).
        const autoNow = () => auto() && !firstPersonRef.current;
        const tick = () => {
            const move = cameraFrame(held, autoNow());
            if (move !== null) cameraRef.current?.(move);
        };
        const release = (key: string) => {
            held.delete(key);
            if (held.size === 0 && ticker !== 0) {
                window.clearInterval(ticker);
                ticker = 0;
            }
        };
        // The auto camera's game loop, each 20 ms: its turn and its waiting arrows (camera.ts tick). Off it, it follows
        // the 3D camera, which the manual keys, first person and the map turn.
        const autoTick = () => {
            const at = modelRef.current.at;
            if (!playingRef.current || at === null) return;
            if (!autoNow()) {
                const r = rotationRef.current?.() ?? null;
                if (r !== null) camera.rotation = r;
                return;
            }
            if (camera.tick(groundOf(at, sceneryRef.current)))
                cameraRef.current?.({kind: "angle", angle: camera.angle});
        };
        const autoTicker = window.setInterval(autoTick, FRAME_MS);
        // keyPressed's function keys (ORSCApplet.java:795-801).
        const functionKeyDown = (key: string): boolean => {
            const f = functionKey(key);
            if (f === null) return false;
            if (f === "interlace") {
                interlaceRef.current = !interlaceRef.current;
                cameraRef.current?.({kind: "interlace", on: interlaceRef.current});
                draw();
            } else if (f === "overlay") {
                gui.overlay = !gui.overlay;
                draw();
            } else if (f === "first_person") {
                firstPersonRef.current = !firstPersonRef.current;
                cameraRef.current?.({kind: "first_person", on: firstPersonRef.current});
            } else {
                const current = k / Math.max(1, Math.round(size.dpr));
                if (f === "scaling") {
                    const next = cycleStockScaling(scaling, current);
                    writeStockScaling(next.scaling);
                    setScaling(next.scaling);
                    if (next.scale !== current) scaleRef.current?.(next.scale);
                } else {
                    const next = stepStockScale(current, f === "scale_up", stockScales(scaling, size.w, size.h));
                    if (next !== current) scaleRef.current?.(next);
                }
            }
            return true;
        };
        const cameraKey = (key: string): boolean => {
            const move = cameraKeyDown(key);
            if (move !== null) cameraRef.current?.(move);
            const arrow = autoArrow(key, auto(), firstPersonRef.current);
            if (arrow === "left") camera.left = true;
            if (arrow === "right") camera.right = true;
            if (heldCameraKey(key)) {
                held.add(key);
                if (ticker === 0) ticker = window.setInterval(tick, FRAME_MS);
            }
            return functionKeyDown(key) || move !== null || heldCameraKey(key);
        };
        const type = (key: string): boolean => {
            if (playingRef.current && (key === "PageUp" || key === "PageDown") && !pageKeysRecall(autoNow())) {
                return false;
            }
            if (!gui.pageKey(key, s, assets, modelRef.current, host, () => memoryRef.current())) return false;
            draw();
            return true;
        };
        const key = (e: KeyboardEvent) => {
            if (typingElsewhere(e, keys) || e.ctrlKey || e.metaKey || e.altKey) return;
            const taken = playingRef.current && cameraKey(e.key);
            if (!type(e.key) && !taken) return;
            e.preventDefault();
            e.stopPropagation();
        };
        const keyUp = (e: KeyboardEvent) => {
            if (e.key === "ArrowLeft") camera.left = false;
            if (e.key === "ArrowRight") camera.right = false;
            release(e.key);
        };
        // ScaledWindow.focusLost's resetArrowKeys (ScaledWindow.java:404-409).
        const blur = () => {
            camera.left = false;
            camera.right = false;
            for (const k of [...held]) release(k);
        };
        // The on-screen keyboard's text, which some keyboards send only as input, and its backspace.
        const input = () => {
            for (const ch of keys.value) type(ch);
            keys.value = "";
        };
        const beforeInput = (e: InputEvent) => {
            if (e.inputType !== "deleteContentBackward") return;
            e.preventDefault();
            type("Backspace");
        };
        const noMenu = (e: MouseEvent) => e.preventDefault();
        window.addEventListener("pointermove", move, {passive: true});
        window.addEventListener("pointerdown", down, {capture: true});
        window.addEventListener("pointerup", up, {passive: true});
        window.addEventListener("pointercancel", cancel, {passive: true});
        document.documentElement.addEventListener("pointerleave", leave, {passive: true});
        canvas.addEventListener("contextmenu", noMenu);
        canvas.addEventListener("wheel", wheel, {passive: false});
        window.addEventListener("wheel", chatWheel, {passive: false, capture: true});
        window.addEventListener("contextmenu", lineMenu, {capture: true});
        window.addEventListener("keydown", key, {capture: true});
        window.addEventListener("keyup", keyUp, {passive: true});
        window.addEventListener("blur", blur, {passive: true});
        keys.addEventListener("input", input);
        keys.addEventListener("beforeinput", beforeInput);
        // The end column and the rail start below the bar.
        grid?.style.setProperty("--stock-bar-h", `${36 * css}px`);
        draw();
        return () => {
            cancelAnimationFrame(frame);
            if (touch) window.clearTimeout(touch.timer);
            drawRef.current = () => undefined;
            onHandle?.(null);
            window.removeEventListener("pointermove", move);
            window.removeEventListener("pointerdown", down, {capture: true});
            window.removeEventListener("pointerup", up);
            window.removeEventListener("pointercancel", cancel);
            document.documentElement.removeEventListener("pointerleave", leave);
            canvas.removeEventListener("contextmenu", noMenu);
            canvas.removeEventListener("wheel", wheel);
            window.removeEventListener("wheel", chatWheel, {capture: true});
            window.removeEventListener("contextmenu", lineMenu, {capture: true});
            window.removeEventListener("keydown", key, {capture: true});
            window.removeEventListener("keyup", keyUp);
            window.removeEventListener("blur", blur);
            window.clearInterval(ticker);
            window.clearInterval(autoTicker);
            keys.removeEventListener("input", input);
            keys.removeEventListener("beforeinput", beforeInput);
            grid?.style.removeProperty("--stock-bar-h");
            grid?.style.removeProperty("--stock-chat-h");
            grid?.removeAttribute("data-stock-open");
        };
    }, [assets, size, scaleSetting, scaling, gui, camera, onHandle]);

    return (
        <div className="r-stock" data-region="stock" ref={boxRef}>
            <canvas ref={canvasRef} className="stock-gui" data-control="stock-gui" />
            <input
                ref={keysRef}
                className="stock-keys"
                aria-hidden
                tabIndex={-1}
                autoComplete="off"
                autoCapitalize="off"
                spellCheck={false}
            />
        </div>
    );
}
