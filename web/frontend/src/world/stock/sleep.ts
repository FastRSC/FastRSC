// The sleep screen while the page plays (Client_Base orsc/mudclient.java at 273e630b6: drawGame's sleeping branch
// :5000-5044, the word sent :12493-12523, didClickForNewCaptcha :12533-12543; PacketHandler.java's 117, 194 and 84,
// :402-413, :2437-2453). Line numbers are mudclient.java's unless a comment names another file.
import type {SleepScreen as Sleeping} from "./model.ts";
import {INPUT_MAX, typed} from "./prompts.ts";
import {Surface, type Sprite} from "./surface.ts";
import type {Frame} from "./screen.ts";

/**
 * GraphicsController.fade2black (orsc/graphics/two/GraphicsController.java:2317-2332): each pixel to about 15/16 of
 * itself, which the screen gets each frame it sleeps, so the scene under it goes black.
 */
export function fade2black(p: number): number {
    const c = p & 0xffffff;
    // The client's last mask, -2143338689, is 0x3f3f3f on a colour's bits.
    return ((c >>> 4) & 0x0f0f0f) + ((c & 0xf8f8f9) >>> 3) + ((c & 0xfefeff) >>> 1) + ((c >>> 2) & 0x3f3f3f);
}

/** The sleep screen's state between frames: its faded layer, the word typed and the status line. */
export class SleepScreenUi {
    /** inputTextCurrent while asleep. */
    word = "";
    /** sleepingStatusText: "Please wait..." once a word is sent, until the next image. */
    private status: string | null = null;
    private image: Uint8Array | null | undefined = undefined;
    /** What the screen draws over, faded a step each frame: the map under it goes black as the client's scene does. */
    private layer: Surface | null = null;

    /** Awake: the next sleep starts afresh. */
    reset(): void {
        this.word = "";
        this.status = null;
        this.image = undefined;
        this.layer = null;
    }

    /** A key while asleep, which the screen takes: Enter sends the word typed (:12493-12506). */
    key(key: string, send: (word: string) => void): boolean {
        if (key !== "Enter") {
            this.word = typed(this.word, key, INPUT_MAX);
        } else if (this.word.length > 0) {
            send(this.word);
            this.word = "";
            this.status = "Please wait...";
        }
        return true;
    }

    /**
     * One frame of the screen: the faded layer, its ZZZs, the lines, the word typed, the image (`sprite`, decoded from
     * the packet's image, null while there is none) or the status line, and "click here", whose left click asks for
     * another word ("-null-", :12508-12521). The chat box's tabs are drawn after it by the caller.
     */
    draw(f: Frame, sleep: Sleeping, sprite: Sprite | null, touch: boolean, random: () => number): void {
        const {s, pointer} = f;
        if (sleep.image !== this.image) {
            // A new word (showSleepScreen :2442-2448): the text and the status cleared.
            if (this.image !== undefined) {
                this.word = "";
                this.status = null;
            }
            this.image = sleep.image;
        }
        const status = sleep.wrong ? "Incorrect - Please wait..." : this.status;
        let layer = this.layer;
        if (layer?.width !== s.width || layer.height !== s.height) {
            layer = this.layer = new Surface(s.width, s.height, s.fonts);
        }
        for (let i = 0; i < layer.pixels.length; i++) {
            layer.pixels[i] = fade2black(layer.pixels[i]);
            layer.cover[i] = 256 - (((256 - layer.cover[i]) * 15) >> 4);
        }
        const half = Math.trunc(s.width / 2);
        const up = touch ? 80 : 0;
        const upMore = touch ? 110 : 0;
        if (random() < 0.15) {
            const x = Math.trunc(random() * 80);
            const colour = Math.trunc(16777215 * random());
            layer.drawStringCentered("ZZZ", x, Math.trunc(334 * random()), colour, 5);
        }
        if (random() < 0.15) {
            const x = s.width - Math.trunc(80 * random());
            const colour = Math.trunc(random() * 16777215);
            layer.drawStringCentered("ZZZ", x, Math.trunc(334 * random()), colour, 5);
        }
        layer.drawBox(half - 100, 160 - up, 200, 40, 0);
        if (touch) {
            layer.drawStringCentered(`You are sleeping - Fatigue: ${sleep.fatigue}%`, half, 31, 0xffff00, 7);
        } else {
            layer.drawStringCentered("You are sleeping", half, 50, 0xffff00, 7);
            layer.drawStringCentered(`Fatigue: ${sleep.fatigue}%`, half, 90, 0xffff00, 7);
        }
        layer.drawStringCentered("When you want to wake up just use your", half, 140 - up, 0xffffff, 5);
        layer.drawStringCentered("keyboard to type the word in the box below", half, 160 - up, 0xffffff, 5);
        layer.drawStringCentered(this.word + "*", half, 180 - up, 0xffff, 5);
        if (status !== null) layer.drawStringCentered(status, half, 260 - upMore, 0xff0000, 5);
        else if (sprite !== null) layer.drawSprite(sprite, half - 127, 230 - upMore);
        layer.drawBoxBorder(half - 128, 257, 229 - upMore, 42, 0xffffff);
        layer.drawStringCentered("If you can't read the word", half, 290 - upMore, 0xffffff, 1);
        layer.drawStringCentered("@yel@click here@whi@ to get a different one", half, 305 - upMore, 0xffffff, 1);
        s.pixels.set(layer.pixels);
        s.cover.set(layer.cover);
        const {x: mx, y: my} = pointer;
        const onNew = touch
            ? half - 150 < mx && half + 150 > mx && 165 < my && my < 215
            : half - 200 < mx && half + 200 > mx && 275 < my && my < 320;
        if (f.click === 1 && onNew) {
            f.host.command({kind: "sleep_word", word: "-null-"});
            this.status = "Please wait...";
            this.word = "";
        }
        f.click = 0;
    }
}

/**
 * The word's image as the PC client reads it (ORSCApplet.getSpriteFromByteArray, PC_Client orsc/ORSCApplet.java:531-553):
 * each pixel's ARGB, unshifted, a pixel of 0 left out as drawSprite leaves it.
 */
export function spriteOfImage(width: number, height: number, rgba: Uint8ClampedArray): Sprite {
    const pixels = new Int32Array(width * height);
    for (let i = 0; i < pixels.length; i++) {
        const o = i * 4;
        pixels[i] = (rgba[o + 3] << 24) | (rgba[o] << 16) | (rgba[o + 1] << 8) | rgba[o + 2];
    }
    return {width, height, requiresShift: false, xShift: 0, yShift: 0, boxWidth: width, boxHeight: height, pixels};
}
