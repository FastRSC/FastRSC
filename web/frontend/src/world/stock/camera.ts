// The client's auto camera (Client_Base orsc/mudclient.java at 273e630b6): the eighth of a turn it looks from
// (cameraAngle), which its rotation follows a game frame at a time (:12148-12177), stepped by the arrow keys only once
// it has stopped turning (:12352-12381), and turned off scenery round the character each frame (autoRotateCamera
// :1511-1550, cameraColliding :1553-1612) unless it has zoomed in under a roof (:5057-5084).
import type {ClientWorld} from "../play/walk.ts";

/** CollisionFlag.OBJECT: a tile scenery stands on. */
const OBJECT = 0x80;

/** Whether a tile (z with its floor's rows) has scenery on it in the region the client holds; false outside it. */
export function sceneryAt(world: ClientWorld): (x: number, z: number) => boolean {
    return (x, z) => {
        // Before the first region the flags are all clear, so nothing reads as scenery.
        const lx = x - world.midRegionBaseX;
        const lz = z - world.midRegionBaseZ;
        if (lx < 0 || lz < 0 || lx >= 96 || lz >= 96) return false;
        return (world.flags[lx * 96 + lz] & OBJECT) !== 0;
    };
}

/**
 * cameraColliding (:1553-1612), whose true is a clear view: from each odd angle the three tiles between the camera and
 * the character two and then one away, from each even angle the one, have no scenery.
 */
export function cameraClear(angle: number, x: number, z: number, scenery: (x: number, z: number) => boolean): boolean {
    for (let n = 2; n >= 1; n--) {
        const blocked = (dx: number, dz: number) => scenery(x + dx * n, z + dz * n);
        switch (angle) {
            case 1:
                if (blocked(0, -1) || blocked(-1, 0) || blocked(-1, -1)) return false;
                break;
            case 3:
                if (blocked(0, 1) || blocked(-1, 0) || blocked(-1, 1)) return false;
                break;
            case 5:
                if (blocked(0, 1) || blocked(1, 0) || blocked(1, 1)) return false;
                break;
            case 7:
                if (blocked(0, -1) || blocked(1, 0) || blocked(1, -1)) return false;
                break;
            case 0:
                if (blocked(0, -1)) return false;
                break;
            case 2:
                if (blocked(-1, 0)) return false;
                break;
            case 4:
                if (blocked(0, 1)) return false;
                break;
            case 6:
                if (blocked(1, 0)) return false;
                break;
        }
    }
    return true;
}

/** Where the character stands and what is round it, for the camera's tests. */
export interface CameraGround {
    x: number;
    z: number;
    scenery: (x: number, z: number) => boolean;
}

/**
 * ORSCharacterDirection's rotation for a mob's direction (ORSCharacterDirection.java:4-13): north 128, an eighth of 256
 * less for each step round to north-east 160; the two fighting directions 128 and 0.
 */
export function directionRotation(direction: number): number {
    if (direction === 8) return 128;
    if (direction === 9) return 0;
    return (128 - 32 * direction) & 255;
}

/** The auto camera's state, as the client keeps cameraAngle, cameraRotation, m_Wc and doCameraZoom. */
export class AutoCamera {
    /** cameraAngle: the eighth of a turn the camera looks from, its rotation `angle × 32` of 256. */
    angle = 1;
    /** cameraRotation (:270): where the camera looks, in 256ths of a turn, following the angle a frame at a time. */
    rotation = 128;
    /** m_Wc: the frames the camera has been turning towards its angle; 0 once it looks along it. */
    turning = 0;
    /**
     * keyLeft and keyRight: an arrow pressed and not yet taken, which waits while the camera turns and is dropped as
     * its key is let go (ORSCApplet.java:802-803, :848-849).
     */
    left = false;
    right = false;
    /** doCameraZoom: zoomed in under a roof, which holds the angle as it is. */
    zoomed = false;

    private clear(angle: number, g: CameraGround): boolean {
        return cameraClear(angle, g.x, g.z, g.scenery);
    }

    /**
     * One frame of the game loop with the auto camera on and not in first person (handleGameInput): the rotation turns
     * towards the angle by more each frame it has been turning (:12148-12177); then, only once it has stopped
     * (`m_Wc == 0`, :12353), a waiting arrow steps the angle (:12354-12381). Whether the angle moved.
     */
    tick(g: CameraGround): boolean {
        let d = this.angle * 32 - this.rotation;
        if (d !== 0) {
            this.turning++;
            let sign = 1;
            if (d > 128) {
                sign = -1;
                d = 256 - d;
            } else if (d < -128) {
                d += 256;
            } else if (d < 0) {
                sign = -1;
                d = -d;
            }
            this.rotation = (this.rotation + Math.trunc((d * this.turning + 255) / 256) * sign) & 255;
        } else {
            this.turning = 0;
        }
        if (this.turning !== 0) return false;
        const before = this.angle;
        if (this.left) {
            this.left = false;
            this.key(true, g);
        }
        if (this.right) {
            this.right = false;
            this.key(false, g);
        }
        return this.angle !== before;
    }

    /**
     * An arrow key's step (:12354-12381): left a turn of an eighth one way, right the other; out from under a roof, on
     * to the next odd angle and past those whose view is blocked, eight at most.
     */
    key(left: boolean, g: CameraGround): void {
        const step = left ? 1 : 7;
        this.angle = (this.angle + step) & 7;
        if (this.zoomed) return;
        if ((this.angle & 1) === 0) this.angle = (this.angle + step) & 7;
        for (let i = 0; i < 8 && !this.clear(this.angle, g); i++) this.angle = (this.angle + step) & 7;
    }

    /**
     * One frame (:5057-5084, :5342-5345): zoomed in where roofs show and not yet, out on the ground floor where the
     * character's tile has no scenery over it; then, not zoomed, autoRotateCamera: off a blocked angle to the nearest
     * clear one.
     */
    frame(g: CameraGround, plane: number, hideRoofs: boolean): void {
        if (!hideRoofs && !this.zoomed) this.zoomed = true;
        if (plane === 0 && !g.scenery(g.x, g.z) && this.zoomed) this.zoomed = false;
        if (!this.zoomed) this.rotate(g);
    }

    /** autoRotateCamera (:1511-1550), as the frame calls it (its argument 94). */
    private rotate(g: CameraGround): void {
        const a = this.angle;
        if ((a & 1) === 1 && this.clear(a, g)) return;
        if ((a & 1) === 0 && this.clear(a, g)) {
            if (this.clear((a + 1) & 7, g)) this.angle = (a + 1) & 7;
            else if (this.clear((a + 7) & 7, g)) this.angle = (a + 7) & 7;
            return;
        }
        for (const d of [1, -1, 2, -2, 3, -3, 4]) {
            if (this.clear((a + 8 + d) & 7, g)) {
                this.angle = (a + d + 8) & 7;
                break;
            }
        }
        const b = this.angle;
        if ((b & 1) === 0 && this.clear(b, g)) {
            if (this.clear((b + 1) & 7, g)) this.angle = (b + 1) & 7;
            else if (this.clear((b + 7) & 7, g)) this.angle = (b + 7) & 7;
        }
    }
}
