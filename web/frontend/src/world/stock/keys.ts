// The client's camera and function keys while the page plays: PC_Client's keyPressed and keyReleased
// (orsc/ORSCApplet.java:786-862) and what the game loop does with them each 20 ms (Client_Base orsc/mudclient.java
// :12352-12433 at 273e630b6).

/**
 * A camera move: a turn in degrees (positive as the map's yaw grows, the client's cameraRotation falling), a zoom in the
 * client's C_LAST_ZOOM steps (positive further out; the realms' S_ZOOM_VIEW_TOGGLE makes Up and Down zoom), the zoom put
 * back to C_LAST_ZOOM's 75 (F3); the auto camera's angle, an eighth of a turn its rotation `angle × 32` of 256
 * (camera.ts); F4's first-person view on or off (toggleFirstPersonView, :18938-18943: the zoom back to 75, the pitch 0
 * in first person and the default out of it, the rotation the character's facing); F1's interlacing on or off, which
 * draws the 3D scene on every other line with its fog nearer (:5346-5357).
 */
export type CameraMove =
    | {kind: "turn"; degrees: number}
    | {kind: "zoom"; by: number}
    /** cameraPitch's step, of 1024 to the turn: a swipe's in first person. */
    | {kind: "pitch"; by: number}
    | {kind: "zoom_reset"}
    | {kind: "angle"; angle: number}
    | {kind: "first_person"; on: boolean}
    | {kind: "interlace"; on: boolean};

/** The client's game loop: one update each 20 ms. */
export const FRAME_MS = 20;

/** A cameraRotation step of 2 in 256, in degrees. */
const MANUAL_TURN = (2 * 360) / 256;

const CAMERA_KEYS = new Set(["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"]);

/** Whether a key is one the camera's loop reads while held. */
export function heldCameraKey(key: string): boolean {
    return CAMERA_KEYS.has(key);
}

/**
 * A key's move as it is pressed: F3's zoom reset. The auto camera's arrows step its angle (camera.ts AutoCamera.key);
 * on manual, and in first person, the arrows are read while held ({@link cameraFrame}).
 */
export function cameraKeyDown(key: string): CameraMove | null {
    return key === "F3" ? {kind: "zoom_reset"} : null;
}

/** The arrow the auto camera steps by as it is pressed (:12352-12353): left or right, not in first person. */
export function autoArrow(key: string, auto: boolean, firstPerson: boolean): "left" | "right" | null {
    if (!auto || firstPerson) return null;
    if (key === "ArrowLeft") return "left";
    if (key === "ArrowRight") return "right";
    return null;
}

/**
 * The move of one game-loop update with `held` keys down, the camera on manual or in first person (:12382-12406): left
 * before right before down before up, a turn of 2/256 or a zoom of 2. With the auto camera none, as the loop's
 * else-chain is skipped.
 */
export function cameraFrame(held: ReadonlySet<string>, auto: boolean): CameraMove | null {
    if (auto) return null;
    if (held.has("ArrowLeft")) return {kind: "turn", degrees: -MANUAL_TURN};
    if (held.has("ArrowRight")) return {kind: "turn", degrees: MANUAL_TURN};
    if (held.has("ArrowDown")) return {kind: "zoom", by: 2};
    if (held.has("ArrowUp")) return {kind: "zoom", by: -2};
    return null;
}

/**
 * Whether Page Up and Down recall the chat line's history: only with the camera on manual, the same else-chain's last
 * links (:12415-12433).
 */
export function pageKeysRecall(auto: boolean): boolean {
    return !auto;
}

/**
 * The function keys keyPressed acts on (ORSCApplet.java:795-801) besides F3: F1 interlacing, F2 the side menu overlay,
 * F4 the first-person view, F10 the scaling's algorithm, F11 and F12 the scale down and up.
 */
export type FunctionKey = "interlace" | "overlay" | "first_person" | "scaling" | "scale_down" | "scale_up";

export function functionKey(key: string): FunctionKey | null {
    switch (key) {
        case "F1":
            return "interlace";
        case "F2":
            return "overlay";
        case "F4":
            return "first_person";
        case "F10":
            return "scaling";
        case "F11":
            return "scale_down";
        case "F12":
            return "scale_up";
        default:
            return null;
    }
}
