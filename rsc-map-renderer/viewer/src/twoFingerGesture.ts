/*
 * The thresholds and the pitch test are ported from MapLibre GL JS v6.20.0, src/ui/handler/two_fingers_touch.ts:
 * https://github.com/maplibre/maplibre-gl-js/blob/v6.20.0/src/ui/handler/two_fingers_touch.ts
 *
 * Copyright (c) 2023, MapLibre contributors
 *
 * All rights reserved.
 *
 * Redistribution and use in source and binary forms, with or without modification,
 * are permitted provided that the following conditions are met:
 *
 *     * Redistributions of source code must retain the above copyright notice,
 *       this list of conditions and the following disclaimer.
 *     * Redistributions in binary form must reproduce the above copyright notice,
 *       this list of conditions and the following disclaimer in the documentation
 *       and/or other materials provided with the distribution.
 *     * Neither the name of MapLibre GL JS nor the names of its contributors
 *       may be used to endorse or promote products derived from this software
 *       without specific prior written permission.
 *
 * THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 * "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 * LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
 * A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
 * CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
 * EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
 * PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
 * PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
 * LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
 * NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
 * SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
 *
 * MapLibre's file contains code from mapbox-gl-js v1.13 and earlier, licensed under a BSD-3-Clause license:
 *
 * Copyright (c) 2020, Mapbox
 *
 * Redistribution and use in source and binary forms, with or without modification,
 * are permitted provided that the following conditions are met:
 *
 *     * Redistributions of source code must retain the above copyright notice,
 *       this list of conditions and the following disclaimer.
 *     * Redistributions in binary form must reproduce the above copyright notice,
 *       this list of conditions and the following disclaimer in the documentation
 *       and/or other materials provided with the distribution.
 *     * Neither the name of Mapbox GL JS nor the names of its contributors
 *       may be used to endorse or promote products derived from this software
 *       without specific prior written permission.
 *
 * THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 * "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 * LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
 * A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
 * CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
 * EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
 * PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
 * PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
 * LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
 * NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE,
 * EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
 */

/** A finger on the glass, in CSS pixels. */
export interface Finger {
    x: number;
    y: number;
}

/**
 * What a two-finger gesture moves: `zoom` the scale alone, `rotate` the yaw and the scale, `pitch` the tilt alone.
 */
export type TwoFingerMode = "zoom" | "rotate" | "pitch";

/** The change in the fingers' spread, in zoom levels (doublings), that makes a gesture a zoom. */
export const ZOOM_THRESHOLD = 0.1;
/**
 * The turn that makes a gesture a rotation, in pixels along the circle the fingers span at their closest: more degrees
 * for fingers close together.
 */
export const ROTATION_THRESHOLD_PX = 25;
/** How far, in pixels, each finger must move before a pitch is told from the rest. */
export const PITCH_MOVE_PX = 2;
/** How long one finger may move alone, in milliseconds, before the gesture is no pitch. */
export const PITCH_LONE_MS = 100;

const isVertical = (x: number, y: number) => Math.abs(y) > Math.abs(x);

/**
 * Tells a two-finger gesture's mode from its fingers' moves and keeps the first mode told until the gesture ends: a
 * zoom told first is never a rotation after.
 */
export class TwoFingerGesture {
    private readonly a0: Finger;
    private readonly b0: Finger;
    private readonly startX: number;
    private readonly startY: number;
    private readonly startDist: number;
    private minDist: number;
    private pitch: boolean | undefined;
    private loneSince: number | undefined;
    /** The mode told, or null while none is. */
    mode: TwoFingerMode | null = null;

    constructor(a0: Finger, b0: Finger) {
        this.a0 = a0;
        this.b0 = b0;
        this.startX = a0.x - b0.x;
        this.startY = a0.y - b0.y;
        this.startDist = Math.hypot(this.startX, this.startY);
        this.minDist = this.startDist;
        // Fingers one above the other never pitch.
        if (isVertical(this.startX, this.startY)) this.pitch = false;
    }

    /** The mode once the fingers are at `a` and `b` (the constructor's order) at `timeMs`; null while none is told. */
    update(a: Finger, b: Finger, timeMs: number): TwoFingerMode | null {
        if (this.mode) return this.mode;
        this.pitch ??= this.beginsVertically(a, b, timeMs);
        if (this.pitch) return (this.mode = "pitch");
        const x = a.x - b.x;
        const y = a.y - b.y;
        const dist = Math.hypot(x, y);
        this.minDist = Math.min(this.minDist, dist);
        if (this.startDist > 0 && dist > 0 && Math.abs(Math.log2(dist / this.startDist)) >= ZOOM_THRESHOLD) {
            return (this.mode = "zoom");
        }
        const turned = Math.abs(Math.atan2(x * this.startY - y * this.startX, x * this.startX + y * this.startY));
        // An arc of the threshold on a circle the fingers span at their closest: radians = 2 · arc / diameter.
        if (this.minDist > 0 && turned >= (2 * ROTATION_THRESHOLD_PX) / this.minDist) return (this.mode = "rotate");
        return null;
    }

    /** Whether both fingers set off vertically the same way; undefined while that is not yet told. */
    private beginsVertically(a: Finger, b: Finger, timeMs: number): boolean | undefined {
        const ax = a.x - this.a0.x;
        const ay = a.y - this.a0.y;
        const bx = b.x - this.b0.x;
        const by = b.y - this.b0.y;
        const movedA = Math.hypot(ax, ay) >= PITCH_MOVE_PX;
        const movedB = Math.hypot(bx, by) >= PITCH_MOVE_PX;
        if (!movedA && !movedB) return undefined;
        if (!movedA || !movedB) {
            this.loneSince ??= timeMs;
            return timeMs - this.loneSince < PITCH_LONE_MS ? undefined : false;
        }
        return isVertical(ax, ay) && isVertical(bx, by) && ay > 0 === by > 0;
    }
}
