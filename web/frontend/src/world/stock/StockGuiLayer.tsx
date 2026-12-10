import {wholeThousands} from "@world3d/numbers";
import {useEffect, useRef, useState} from "react";
import type {StockAssets} from "./assets.ts";
import {keyboardButtonAt, shownOf, StockGui} from "./gui.ts";
import {loadStockAssets} from "./load.ts";
import type {Command, GuiModel} from "./model.ts";
import {Surface} from "./surface.ts";

import {scaleFor, type StockScale} from "./scale.ts";

/** The Android client's long press, C_LONG_PRESS_TIMER 5 × 50 ms (InputImpl.java:349-357, osConfig.java). */
const LONG_PRESS_MS = 250;
/** A finger moving further than this, CSS pixels, is a swipe, not a press. */
const SLOP_PX = 8;
/** CSS pixels of a swipe a list scrolls a line by. */
const SWIPE_LINE_PX = 16;

/** Whether a key press is the page's to take: not while one types in another field. */
function typingElsewhere(e: KeyboardEvent, own: HTMLInputElement | null): boolean {
    const t = e.target;
    if (t === own) return false;
    return t instanceof HTMLElement && (t.isContentEditable || t.tagName === "INPUT" || t.tagName === "TEXTAREA");
}

/**
 * The stock game GUI over the map (docs/2026-12-09-map-client.md §13): a canvas over the map's centre, columns and
 * rail, drawn at the client's pixel size and scaled by a whole number, taking the pointer only where the GUI is. A mouse
 * works as the PC client's; touch as the Android client's (§13.4).
 */
export function StockGuiLayer({
    model,
    onCommand,
    onBankMemory,
    scale: scaleSetting,
}: {
    model: GuiModel;
    onCommand: (c: Command) => void;
    /** `B`: the bank as last banked, opened or closed. */
    onBankMemory: () => void;
    scale: StockScale;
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
    const drawRef = useRef<() => void>(() => undefined);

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
        drawRef.current();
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
        const s = new Surface(w, h, assets.fonts);
        const ctx = canvas.getContext("2d");
        if (!ctx) return;
        const image = ctx.createImageData(w, h);
        const grid = boxRef.current?.parentElement;
        let frame = 0;
        const host = {command: (c: Command) => commandRef.current(c), num: wholeThousands};
        const wants = () => gui.wantsPointer(w, gui.pointer.x, gui.pointer.y, modelRef.current);
        const draw = () => {
            if (frame !== 0) return;
            frame = requestAnimationFrame(() => {
                frame = 0;
                gui.draw(s, assets, modelRef.current, host);
                s.toRgba(image.data);
                ctx.putImageData(image, 0, 0);
                canvas.style.pointerEvents = wants() ? "auto" : "none";
                const shown = shownOf(gui, modelRef.current);
                canvas.dataset.tab = shown.tab;
                canvas.dataset.screen = shown.screen;
                canvas.dataset.scale = String(k);
                // The rail's controls would show through an open panel's or screen's translucent boxes: they step aside
                // for it (the option menu, at the top left, leaves them).
                const covers = shown.tab !== "" || shown.screen.split(" ").some((n) => n !== "" && n !== "menu");
                if (covers) grid?.setAttribute("data-stock-open", "");
                else grid?.removeAttribute("data-stock-open");
                // A held button scrolls the client's lists frame by frame.
                if (gui.pointer.down !== 0) draw();
            });
        };
        drawRef.current = draw;
        const at = (e: PointerEvent | WheelEvent) => {
            const r = canvas.getBoundingClientRect();
            gui.pointer.x = Math.floor((e.clientX - r.left) / css);
            gui.pointer.y = Math.floor((e.clientY - r.top) / css);
        };
        // A touch: the pointer goes to the finger as it lands, a tap clicks as it lifts, a long press is the right
        // button and the menu then takes the finger's lift (InputImpl.java:318-365).
        let touch: {x: number; y: number; timer: number; long: boolean; swiped: boolean; lastY: number} | null = null;
        const touchDown = (e: PointerEvent) => {
            gui.touch = true;
            at(e);
            gui.pointer.down = 0;
            const t = {x: e.clientX, y: e.clientY, timer: 0, long: false, swiped: false, lastY: e.clientY};
            t.timer = window.setTimeout(() => {
                if (touch !== t || t.swiped) return;
                t.long = true;
                gui.click = 2;
                draw();
            }, LONG_PRESS_MS);
            touch = t;
            draw();
        };
        const touchMove = (e: PointerEvent) => {
            const t = touch;
            if (!t) return;
            at(e);
            if (!t.swiped && Math.hypot(e.clientX - t.x, e.clientY - t.y) > SLOP_PX && !t.long) {
                t.swiped = true;
                window.clearTimeout(t.timer);
            }
            if (t.swiped) {
                const lines = Math.trunc((t.lastY - e.clientY) / SWIPE_LINE_PX);
                if (lines !== 0) {
                    gui.pointer.wheel = (gui.pointer.wheel ?? 0) + lines;
                    t.lastY -= lines * SWIPE_LINE_PX;
                }
            }
            draw();
        };
        const touchUp = (e: PointerEvent) => {
            const t = touch;
            if (!t) return;
            touch = null;
            window.clearTimeout(t.timer);
            at(e);
            if (t.long) {
                // On the menu (with its margin), the lift chooses the line under it; off it, the menu just closes.
                const box = gui.menuBox(s);
                const on =
                    box !== null &&
                    gui.pointer.x >= box.x &&
                    gui.pointer.x < box.x + box.width &&
                    gui.pointer.y >= box.y &&
                    gui.pointer.y < box.y + box.height;
                if (on) gui.click = 1;
                else gui.closeAll();
            } else if (!t.swiped) {
                gui.click = 1;
            }
            draw();
        };
        const move = (e: PointerEvent) => {
            if (e.pointerType === "touch") {
                touchMove(e);
                return;
            }
            gui.touch = false;
            at(e);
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
                if (!gui.wantsPointer(w, x, y, modelRef.current)) {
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
            if (e.target !== canvas) return;
            at(e);
            gui.click = e.button === 2 ? 2 : 1;
            gui.pointer.down = e.button === 0 ? 1 : 0;
            e.preventDefault();
            draw();
        };
        const up = (e: PointerEvent) => {
            if (e.pointerType === "touch") {
                touchUp(e);
                return;
            }
            gui.pointer.down = 0;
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
        const type = (key: string): boolean => {
            const bank = modelRef.current.bank;
            if (bank !== null && gui.bankSearchFocused) {
                if (key === "Escape" || key === "Enter") gui.bankSearchFocused = false;
                else if (key === "Backspace") gui.bankSearch = gui.bankSearch.slice(0, -1);
                else if (key.length === 1 && gui.bankSearch.length < 30) gui.bankSearch += key;
                else return false;
            } else if (gui.key(key, s, assets, modelRef.current, host)) {
                // Taken by an open screen (the option menu's numbers).
            } else if (key === "Escape" && gui.anythingOpen()) {
                gui.closeAll();
            } else if (key === "Escape" && bank?.memory === true) {
                memoryRef.current();
            } else if (key === "/" && bank !== null) {
                gui.bankSearchFocused = true;
            } else if (key === "b" || key === "B") {
                if (bank === null || bank.memory) memoryRef.current();
                else return false;
            } else {
                return false;
            }
            draw();
            return true;
        };
        const key = (e: KeyboardEvent) => {
            if (typingElsewhere(e, keys) || e.ctrlKey || e.metaKey || e.altKey) return;
            if (!type(e.key)) return;
            e.preventDefault();
            e.stopPropagation();
        };
        // The on-screen keyboard's text, which some keyboards send only as input.
        const input = () => {
            for (const ch of keys.value) type(ch);
            keys.value = "";
        };
        const noMenu = (e: MouseEvent) => e.preventDefault();
        window.addEventListener("pointermove", move, {passive: true});
        window.addEventListener("pointerdown", down, {capture: true});
        window.addEventListener("pointerup", up, {passive: true});
        window.addEventListener("pointercancel", cancel, {passive: true});
        document.documentElement.addEventListener("pointerleave", leave, {passive: true});
        canvas.addEventListener("contextmenu", noMenu);
        canvas.addEventListener("wheel", wheel, {passive: false});
        window.addEventListener("keydown", key, {capture: true});
        keys.addEventListener("input", input);
        // The end column and the rail start below the bar.
        grid?.style.setProperty("--stock-bar-h", `${36 * css}px`);
        draw();
        return () => {
            cancelAnimationFrame(frame);
            if (touch) window.clearTimeout(touch.timer);
            drawRef.current = () => undefined;
            window.removeEventListener("pointermove", move);
            window.removeEventListener("pointerdown", down, {capture: true});
            window.removeEventListener("pointerup", up);
            window.removeEventListener("pointercancel", cancel);
            document.documentElement.removeEventListener("pointerleave", leave);
            canvas.removeEventListener("contextmenu", noMenu);
            canvas.removeEventListener("wheel", wheel);
            window.removeEventListener("keydown", key, {capture: true});
            keys.removeEventListener("input", input);
            grid?.style.removeProperty("--stock-bar-h");
            grid?.removeAttribute("data-stock-open");
        };
    }, [assets, size, scaleSetting, gui]);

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
