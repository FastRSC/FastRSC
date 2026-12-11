// The views' clicks while the page plays (docs/2026-11-24-world-map.md §7.8): read round the 3D and 2D views, in the
// capture phase. A mouse's left click is the client's left click, its right click the right, and the views keep their
// own drags, zoom and hover. A finger is the Android client's (stock/touch.ts): its press the right button and its lift
// the left as the options' hold and choose has them, and its swipe the options' swipe modes in place of the view's own
// drag; two fingers are the view's. What a click names is what the view last reported under the pointer (its hover
// pick), which on touch the page asks for by a mouse move of its own at the point before it acts.
import {TouchPress, type TouchSettings} from "../stock/touch.ts";

/** How far a press may move and still be a click, in CSS pixels; a finger past it swipes. */
export const CLICK_PX = 6;

export type Button = "primary" | "secondary";

/** A pointer event as the gesture reads it. */
export interface PointerIn {
    id: number;
    x: number;
    y: number;
    /** 0 left, 2 right; touch presses are 0. */
    button: number;
    touch: boolean;
}

/** What a mouse press came to: a click to act on at the point, or nothing. */
export type Outcome = {button: Button; x: number; y: number} | null;

/** One mouse press, from down to up: a click where it never moved further than {@link CLICK_PX}. */
export class Gesture {
    private press: {id: number; x: number; y: number; button: number; done: boolean} | null = null;

    down(p: PointerIn): void {
        if (p.button !== 0 && p.button !== 2) return;
        this.press = {id: p.id, x: p.x, y: p.y, button: p.button, done: false};
    }

    move(p: PointerIn): void {
        const s = this.press;
        if (s?.id === p.id && Math.hypot(p.x - s.x, p.y - s.y) >= CLICK_PX) s.done = true;
    }

    up(p: PointerIn): Outcome {
        const s = this.press;
        if (s?.id !== p.id) return null;
        this.press = null;
        if (s.done || Math.hypot(p.x - s.x, p.y - s.y) >= CLICK_PX) return null;
        return {button: s.button === 2 ? "secondary" : "primary", x: p.x, y: p.y};
    }

    cancel(p: PointerIn): void {
        if (this.press?.id === p.id) this.press = null;
    }
}

/**
 * The fingers on a view: one finger's press as the Android client reads it ({@link TouchPress}), with the options as it
 * lands; a second finger (a pinch) ends it, and is the view's.
 */
export class Fingers {
    private press: {id: number; p: TouchPress; last: {x: number; y: number}; done: boolean} | null = null;
    private pointers = 0;

    /** A finger landed: the press it starts, for its right button's timer, or null under a second finger. */
    down(p: PointerIn, settings: TouchSettings, at: number): TouchPress | null {
        this.pointers++;
        if (this.pointers > 1) {
            if (this.press) this.press.done = true;
            return null;
        }
        const press = new TouchPress(settings, p.x, p.y, at, CLICK_PX);
        this.press = {id: p.id, p: press, last: {x: p.x, y: p.y}, done: false};
        return press;
    }

    /** A finger moved: the swipe's step from the last point, for a press of one finger past its slop. */
    move(p: PointerIn, at: number): {press: TouchPress; from: {x: number; y: number}} | null {
        const s = this.press;
        if (s?.id !== p.id || s.done) return null;
        const from = s.last;
        s.last = {x: p.x, y: p.y};
        return s.p.move(p.x, p.y, at) ? {press: s.p, from} : null;
    }

    /** The press's timer ran out: where the finger is, for the right button, or null where it is none. */
    right(id: number, at: number): {x: number; y: number} | null {
        const s = this.press;
        return s?.id === id && !s.done && s.p.right(at) ? s.last : null;
    }

    /** A finger lifted: its press, to lift, unless a second finger ended it. */
    up(p: PointerIn): TouchPress | null {
        this.pointers = Math.max(0, this.pointers - 1);
        const s = this.press;
        if (s?.id !== p.id) return null;
        this.press = null;
        return s.done ? null : s.p;
    }

    cancel(p: PointerIn): void {
        this.pointers = Math.max(0, this.pointers - 1);
        if (this.press?.id === p.id) this.press = null;
    }
}

/** The GUI a finger on a view plays through. */
export interface ViewTouch {
    /** The options' touch settings as the GUI has them. */
    settings(): TouchSettings;
    /** A press lifted at the page point. */
    lift(press: TouchPress, x: number, y: number): void;
    /** A swipe's step between page points. */
    swipe(press: TouchPress, from: {x: number; y: number}, to: {x: number; y: number}): void;
}

/**
 * Listens round `el`, the 3D view's host (`#world3d-view`) or the 2D map (`#map`), and tells `act` each click and
 * `touch` each finger's lift and swipe. A finger's click or lift first moves a mouse to the point on `hoverTarget()`
 * (the 3D canvas, or Leaflet's container) and waits two frames for the view's hover report. The returned function
 * stops it.
 */
export function listenViewClicks(
    el: HTMLElement,
    hoverTarget: () => Element | null,
    act: (button: Button, x: number, y: number) => void,
    touch: ViewTouch,
): () => void {
    const gesture = new Gesture();
    const fingers = new Fingers();
    const timers = new Map<number, ReturnType<typeof setTimeout>>();
    const off = new AbortController();
    const opts = {capture: true, signal: off.signal};
    const of = (e: PointerEvent): PointerIn => ({
        id: e.pointerId,
        x: e.clientX,
        y: e.clientY,
        button: e.button,
        touch: e.pointerType === "touch",
    });
    const stopTimer = (id: number) => {
        clearTimeout(timers.get(id));
        timers.delete(id);
    };
    const hovered = (x: number, y: number, then: () => void) => {
        const target = hoverTarget();
        target?.dispatchEvent(
            target instanceof HTMLCanvasElement
                ? new PointerEvent("pointermove", {clientX: x, clientY: y, pointerType: "mouse", bubbles: true})
                : new MouseEvent("mousemove", {clientX: x, clientY: y, bubbles: true}),
        );
        requestAnimationFrame(() => requestAnimationFrame(then));
    };
    el.addEventListener(
        "pointerdown",
        (e) => {
            if (!e.isTrusted) return;
            const p = of(e);
            if (!p.touch) {
                gesture.down(p);
                return;
            }
            const press = fingers.down(p, touch.settings(), performance.now());
            if (press === null) return;
            timers.set(
                p.id,
                setTimeout(() => {
                    timers.delete(p.id);
                    const at = fingers.right(p.id, performance.now());
                    if (at) hovered(at.x, at.y, () => act("secondary", at.x, at.y));
                }, press.rightAfter),
            );
        },
        opts,
    );
    el.addEventListener(
        "pointermove",
        (e) => {
            if (!e.isTrusted) return;
            const p = of(e);
            if (!p.touch) {
                gesture.move(p);
                return;
            }
            const step = fingers.move(p, performance.now());
            if (step === null) return;
            // The swipe is the client's, not the view's drag.
            e.stopImmediatePropagation();
            touch.swipe(step.press, step.from, {x: p.x, y: p.y});
        },
        opts,
    );
    el.addEventListener(
        "pointerup",
        (e) => {
            if (!e.isTrusted) return;
            const p = of(e);
            if (!p.touch) {
                const o = gesture.up(p);
                if (o) act(o.button, o.x, o.y);
                return;
            }
            stopTimer(p.id);
            const press = fingers.up(p);
            if (press) hovered(p.x, p.y, () => touch.lift(press, p.x, p.y));
        },
        opts,
    );
    el.addEventListener(
        "pointercancel",
        (e) => {
            stopTimer(e.pointerId);
            const p = of(e);
            if (p.touch) fingers.cancel(p);
            else gesture.cancel(p);
        },
        opts,
    );
    // The browser's own menu never opens over a view that plays.
    el.addEventListener("contextmenu", (e) => e.preventDefault(), opts);
    return () => {
        off.abort();
        for (const t of timers.values()) clearTimeout(t);
        timers.clear();
    };
}
