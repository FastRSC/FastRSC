// Touch as the Android client reads it with its options (docs/2026-12-09-map-client.md §13.4): InputImpl
// (Android_Client "Open RSC Android Client/src/main/java/com/openrsc/android/render/InputImpl.java" at 273e630b6) over
// Android's GestureDetector, with the options' osConfig values as packet 240 or the options panel set them. The volume
// buttons' option is kept and does nothing: a browser is not told of the volume keys.
import {OPTION} from "../own/client.ts";
import {optionBytes} from "./customSettings.ts";
import type {GuiModel} from "./model.ts";

/** GestureDetector's TAP_TIMEOUT: a press held still this long is shown (onShowPress). */
export const SHOW_PRESS_MS = 100;
/** ViewConfiguration's long press timeout: a press held longer is a long press, whose lift is no single tap. */
export const TAP_LONG_PRESS_MS = 400;
/** How recent a swipe keeps a lift or a long press from clicking (InputImpl.java:330, :350). */
export const RECENT_SWIPE_MS = 100;
/** C_LONG_PRESS_TIMER's unit (InputImpl.java:357). */
const LONG_PRESS_UNIT_MS = 50;

/** The Android client's touch options: C_HOLD_AND_CHOOSE, C_LONG_PRESS_TIMER and the swipe modes (0 off, 1, 2 inverted). */
export interface TouchSettings {
    holdAndChoose: boolean;
    longPressMs: number;
    swipeScroll: number;
    swipeZoom: number;
    swipeRotate: number;
}

export function touchSettings(model: Pick<GuiModel, "options">): TouchSettings {
    const o = optionBytes(model);
    return {
        holdAndChoose: o[OPTION.holdAndChoose] === 1,
        longPressMs: o[OPTION.longPress] * LONG_PRESS_UNIT_MS,
        swipeScroll: o[OPTION.swipeScroll],
        swipeZoom: o[OPTION.swipeZoom],
        swipeRotate: o[OPTION.swipeRotate],
    };
}

/**
 * What a touch's press comes to as it lifts: the left button (onSingleTapUp, or hold and choose's lift), the menu
 * closed (hold and choose's lift off it, InputImpl.java:327-328), or nothing.
 */
export type Lift = "click" | "close_menu" | null;

/** A box in the client's pixels: the right-click menu's with its 10-pixel margin. */
export interface Box {
    x: number;
    y: number;
    width: number;
    height: number;
}

/**
 * One finger's press, from its landing to its lift (InputImpl.onTouch, :316-365, and the GestureDetector callbacks,
 * :44-75): with hold and choose, the right button once it is held C_LONG_PRESS_TIMER × 50 ms and the lift the left, on
 * the menu or closing it; without, the right button as the press is shown and the left as a single tap lifts. A move
 * past `slop` from where it landed is a swipe (onScroll), for as long as it lasts.
 */
export class TouchPress {
    /** Out of the tap's region: GestureDetector's touch slop passed, the press no tap. */
    swiping = false;
    private lastSwipe = -Infinity;
    readonly settings: TouchSettings;
    /** Where the finger landed, in page pixels. */
    readonly x: number;
    readonly y: number;
    private readonly downAt: number;
    private readonly slop: number;

    constructor(settings: TouchSettings, x: number, y: number, downAt: number, slop: number) {
        this.settings = settings;
        this.x = x;
        this.y = y;
        this.downAt = downAt;
        this.slop = slop;
    }

    /** When the right button's timer runs out, from the landing. */
    get rightAfter(): number {
        return this.settings.holdAndChoose ? this.settings.longPressMs : SHOW_PRESS_MS;
    }

    /** The finger moved to `x`, `y` at `at`: whether the move is a swipe's (onScroll's). */
    move(x: number, y: number, at: number): boolean {
        if (!this.swiping && Math.hypot(x - this.x, y - this.y) > this.slop) this.swiping = true;
        if (this.swiping) this.lastSwipe = at;
        return this.swiping;
    }

    /**
     * The timer ran out at `at`: whether it is the right button. With hold and choose unless a swipe moved in the last
     * 100 ms (:350-355); without, onShowPress, which a swipe cancels.
     */
    right(at: number): boolean {
        return this.settings.holdAndChoose ? at - this.lastSwipe >= RECENT_SWIPE_MS : !this.swiping;
    }

    /**
     * The finger lifted at `at`, client point `px`, `py`, with `menu` the open right-click menu's box or null. With hold
     * and choose (:320-334): on the menu the left button, off it the menu closes; with none open, the left button unless
     * a swipe moved in the last 100 ms. Without (onSingleTapUp): the left button for a tap that never swiped and was let
     * go before it became a long press.
     */
    lift(at: number, px: number, py: number, menu: Box | null): Lift {
        if (!this.settings.holdAndChoose) return !this.swiping && at - this.downAt < TAP_LONG_PRESS_MS ? "click" : null;
        if (menu !== null) {
            const on = menu.x <= px && menu.y <= py && menu.x + menu.width >= px && py <= menu.y + menu.height;
            return on ? "click" : "close_menu";
        }
        return at - this.lastSwipe < RECENT_SWIPE_MS ? null : "click";
    }
}

/** What the client is showing that a swipe reads (InputImpl.onScroll, :78-144). */
export interface SwipeScene {
    /** topMouseMenuVisible: a swipe does nothing while the right-click menu is open. */
    menuOpen: boolean;
    /** showUiTab ≠ 0: a panel that may scroll. */
    panelOpen: boolean;
    /** hasScroll of the chat box's open tab (more than four lines), the swipe touching its strip (:90-92). */
    chatList: boolean;
    /** isShowDialogBank: of the client's scrolling interfaces that keep the camera still, the one the page has (:98-102). */
    bank: boolean;
    /** optionCameraModeAuto. */
    cameraAuto: boolean;
}

/** One of onScroll's moves: C_LAST_ZOOM's, cameraPitch's and cameraRotation's steps, the auto camera's arrow, runScroll. */
export type SwipeMove =
    | {kind: "zoom"; by: number}
    | {kind: "pitch"; by: number}
    | {kind: "turn"; by: number}
    | {kind: "arrow"; left: boolean}
    | {kind: "scroll"; by: number};

/** onScroll's threshold, in the screen's pixels, past which a swipe from where it landed is vertical (:94). */
const VERTICAL_PX = 70;
/** How near the screen's foot, in its pixels, a swipe touches the chat box (:90). */
export const CHAT_TOUCH_PX = 130;

/**
 * InputImpl.onScroll (:78-144) for one move of a swipe: `distanceX` and `distanceY` the move from the last, last less
 * now, in the screen's pixels; `fromStartY` the finger's distance below where it landed; `screenPerClient` the screen's
 * pixels a client pixel takes. The zoom is S_ZOOM_VIEW_TOGGLE's, which both realms set; its bounds are the view's. A
 * swipe's vertical distance is clamped to a pixel, so each move zooms by up to 5, tilts by up to 10 and scrolls a line.
 */
export function swipe(
    t: TouchSettings,
    scene: SwipeScene,
    distanceX: number,
    distanceY: number,
    fromStartY: number,
    screenPerClient: number,
): SwipeMove[] {
    if (scene.menuOpen) return [];
    const dy = Math.max(-1, Math.min(1, distanceY));
    const moves: SwipeMove[] = [];
    const vertical = Math.abs(fromStartY) >= VERTICAL_PX;
    const zoomable = (!scene.chatList && !scene.panelOpen) || t.swipeScroll === 0;
    if (vertical && !scene.bank && zoomable) {
        if (t.swipeZoom !== 0) {
            const by = (t.swipeZoom === 2 ? -1 : 1) * Math.trunc(-dy * 5);
            if (by !== 0) moves.push({kind: "zoom", by});
        }
    } else if (!scene.bank) {
        const by = Math.trunc(-dy * 10);
        if (by !== 0) moves.push({kind: "pitch", by});
    }
    if (!scene.bank && t.swipeRotate !== 0) {
        const dir = t.swipeRotate === 2 ? -1 : 1;
        if (!scene.cameraAuto) {
            const by = Math.trunc(dir * (distanceX / screenPerClient) * 0.5);
            if (by !== 0) moves.push({kind: "turn", by});
        } else {
            moves.push({kind: "arrow", left: dir * distanceX > 0});
        }
    }
    if ((scene.bank || !zoomable) && t.swipeScroll !== 0) {
        const by = Math.trunc((t.swipeScroll === 2 ? -1 : 1) * dy);
        if (by !== 0) moves.push({kind: "scroll", by});
    }
    return moves;
}
