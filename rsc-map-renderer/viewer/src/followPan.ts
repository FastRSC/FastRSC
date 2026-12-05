/**
 * Whether a one-finger or left-button pan lets go of a follow: one that has moved `lockPx` pixels past the click's
 * slack, never the finger a pinch or twist leaves on the glass as it ends, which zoomed or turned about the followed.
 * The pan only asks the host to drop the follow; the camera follows whatever the host names, and nothing else.
 */
export function panLetsGo(pan: {moved?: number; afterGesture?: boolean}, lockPx: number): boolean {
    return !pan.afterGesture && (pan.moved ?? 0) >= lockPx;
}
