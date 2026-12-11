// The OpenRSC client's 2D surface (Client_Base orsc/graphics/two/GraphicsController.java), ported primitive by
// primitive, so the stock GUI's pixels are the client's (docs/2026-12-09-map-client.md §13.2). One difference: a pixel
// the client would blend into its 3D scene, here drawn over nothing, keeps its coverage, and the browser blends it into
// the map under the canvas.

/** A sprite as the client holds it: a pixel of 0 is transparent, and the shifts place it within its draw box. */
export interface Sprite {
    width: number;
    height: number;
    requiresShift: boolean;
    xShift: number;
    yShift: number;
    /** The draw box the shifts are within (the client's `something1` and `something2`). */
    boxWidth: number;
    boxHeight: number;
    pixels: Int32Array;
}

/** The client's character table (Fonts.java:13): a character's glyph record is at its index times 9. */
const FONT_CHARS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!\"£$%^&*()-_=+[{]};:'@#~,<.>/?\\| ";

const CHAR_ADDRESS: Int32Array = (() => {
    const a = new Int32Array(256);
    for (let code = 0; code < 256; code++) {
        let index = FONT_CHARS.indexOf(String.fromCharCode(code));
        if (index === -1) index = 74;
        a[code] = index * 9;
    }
    return a;
})();

/** The colour codes drawColoredString reads (GraphicsController.java:1517-1580), but `@ran@`. */
const COLOURS: Record<string, number> = {
    red: 0xff0000,
    lre: 0xff9040,
    yel: 0xffff00,
    gre: 0x00ff00,
    blu: 0x0000ff,
    cya: 0x00ffff,
    mag: 0xff00ff,
    whi: 0xffffff,
    bla: 0x000000,
    dre: 0xc00000,
    ora: 0xff9040,
    or1: 0xffb000,
    or2: 0xff7000,
    or3: 0xff3000,
    gr1: 0xc0ff00,
    gr2: 0x80ff00,
    gr3: 0x40ff00,
    bl1: 0x4040ff,
    bl2: 0x0040ff,
    bl3: 0x4000ff,
    dgr: 0x00c000,
    dbl: 0x0000c0,
    dcy: 0x00c0c0,
    dor: 0xc06020,
    sub: 0xeedddd,
    eve: 0x4d33bd,
    sil: 0xc0c0c0,
    pre: 0x44eadf,
    cla: 0x7cadda,
    pin: 0xff8ed9,
};

/** GraphicsController's trigTable256 (:1777-1783): sines, then cosines, of 256ths of a turn, times 32768. */
const TRIG_256: Int32Array = (() => {
    const t = new Int32Array(512);
    for (let i = 0; i < 256; i++) {
        t[i] = Math.trunc(Math.sin(i * 0.02454369) * 32768);
        t[256 + i] = Math.trunc(Math.cos(i * 0.02454369) * 32768);
    }
    return t;
})();

const imul = Math.imul;

/** Java's int division. */
function idiv(a: number, b: number): number {
    return (a / b) | 0;
}

/** GenUtil.buildColor. */
export function rgb(r: number, g: number, b: number): number {
    return (r << 16) | (g << 8) | b;
}

/**
 * The client's pixel buffer: `pixels` the colours, `cover` how much of each the client would have drawn, 0 (nothing)
 * to 256 (opaque).
 */
export class Surface {
    readonly width: number;
    readonly height: number;
    readonly pixels: Int32Array;
    readonly cover: Uint16Array;
    clipLeft = 0;
    clipTop = 0;
    clipRight: number;
    clipBottom: number;
    readonly fonts: Int8Array[];
    /** The crowns a line's sprite header names (EntityHandler.loadCrowns: `crowns:0` to `crowns:4`). */
    crowns: readonly Sprite[] = [];
    /**
     * F1's interlace (mudclient.java:5302): boxes, gradients, circles, sprites and the minimap draw every other row,
     * from an even one; lines and text draw whole.
     */
    interlace = false;

    constructor(width: number, height: number, fonts: Int8Array[]) {
        this.width = width;
        this.height = height;
        this.pixels = new Int32Array(width * height);
        this.cover = new Uint16Array(width * height);
        this.clipRight = width;
        this.clipBottom = height;
        this.fonts = fonts;
    }

    clear(): void {
        this.pixels.fill(0);
        this.cover.fill(0);
    }

    setBounds(left: number, top: number, right: number, bottom: number): void {
        this.clipLeft = Math.max(0, left);
        this.clipTop = Math.max(0, top);
        this.clipRight = Math.min(this.width, right);
        this.clipBottom = Math.min(this.height, bottom);
    }

    resetBounds(): void {
        this.setBounds(0, 0, this.width, this.height);
    }

    /**
     * Whether drawSpriteClipping's interlace leaves out row `row` of a sprite drawn from `first` (:2574-2576, its rows'
     * alternation in plot_tran_scale_with_mask, :2763-2769): with `dummy` 1 the odd rows, with 0 every other from the
     * first.
     */
    skipsRow(row: number, first: number, dummy: number): boolean {
        return this.interlace && ((dummy === 0 ? row - first : row) & 1) !== 0;
    }

    private plot(i: number, colour: number): void {
        this.pixels[i] = colour & 0xffffff;
        this.cover[i] = 256;
    }

    /** GraphicsController.drawBox (:1312). */
    drawBox(x: number, y: number, width: number, height: number, colour: number): void {
        if (x < this.clipLeft) {
            width -= this.clipLeft - x;
            x = this.clipLeft;
        }
        if (this.clipTop > y) {
            height -= this.clipTop - y;
            y = this.clipTop;
        }
        if (this.clipBottom < y + height) height = this.clipBottom - y;
        if (this.clipRight < width + x) width = this.clipRight - x;
        let step = 1;
        if (this.interlace) {
            if ((y & 1) !== 0) {
                height--;
                y++;
            }
            step = 2;
        }
        for (let yi = 0; yi < height; yi += step) {
            let i = x + (y + yi) * this.width;
            for (let xi = 0; xi < width; xi++) this.plot(i++, colour);
        }
    }

    /**
     * GraphicsController.drawBoxAlpha (:1361), `alpha` of 256: the client's blend where a pixel is drawn, and where
     * nothing is, the box's colour at the coverage the blend gives it, so that what is under the canvas shows through as
     * the client's scene would.
     */
    drawBoxAlpha(x: number, y: number, width: number, height: number, colour: number, alpha: number): void {
        if (y < this.clipTop) {
            height -= this.clipTop - y;
            y = this.clipTop;
        }
        if (this.clipLeft > x) {
            width -= this.clipLeft - x;
            x = this.clipLeft;
        }
        if (this.clipRight < x + width) width = this.clipRight - x;
        if (this.clipBottom < height + y) height = this.clipBottom - y;
        const mixOld = 256 - alpha;
        const n3 = alpha * ((colour >> 16) & 255);
        const n2 = ((colour & 0xffc4) >> 8) * alpha;
        const n1 = alpha * (colour & 255);
        let step = 1;
        if (this.interlace) {
            if ((y & 1) !== 0) {
                height--;
                y++;
            }
            step = 2;
        }
        for (let yi = 0; yi < height; yi += step) {
            let i = x + (y + yi) * this.width;
            for (let xi = 0; xi < width; xi++, i++) {
                const c = this.cover[i];
                const p = this.pixels[i];
                if (c === 256) {
                    const o1 = mixOld * (p & 255);
                    const o3 = mixOld * ((p & 0xff0000) >> 16);
                    const o2 = mixOld * ((p & 0xff00) >> 8);
                    this.pixels[i] = ((o1 + n1) >> 8) + (((o2 + n2) >> 8) << 8) + (((n3 + o3) >> 8) << 16);
                } else if (alpha > 0) {
                    this.blendOver(i, colour, alpha);
                }
            }
        }
    }

    /** GraphicsController.drawBoxBorder (:1418). */
    drawBoxBorder(x: number, width: number, y: number, height: number, colour: number): void {
        this.drawLineHoriz(x, y, width, colour);
        this.drawLineHoriz(x, height - 1 + y, width, colour);
        this.drawLineVert(x, y, colour, height);
        this.drawLineVert(width + x - 1, y, colour, height);
    }

    /** GraphicsController.drawLineHoriz (:1721). */
    drawLineHoriz(x: number, y: number, width: number, colour: number): void {
        if (this.clipTop > y || y >= this.clipBottom) return;
        if (this.clipLeft > x) {
            width -= this.clipLeft - x;
            x = this.clipLeft;
        }
        if (x + width > this.clipRight) width = this.clipRight - x;
        const offset = x + this.width * y;
        for (let xi = 0; xi < width; xi++) this.plot(offset + xi, colour);
    }

    /** GraphicsController.drawLineVert (:1748). */
    drawLineVert(x: number, y: number, colour: number, height: number): void {
        if (this.clipLeft > x || x >= this.clipRight) return;
        if (y < this.clipTop) {
            height -= this.clipTop - y;
            y = this.clipTop;
        }
        if (y + height > this.clipBottom) height = this.clipBottom - y;
        const offset = x + this.width * y;
        for (let i = 0; i < height; i++) this.plot(offset + this.width * i, colour);
    }

    /**
     * GraphicsController.drawVerticalGradient (:1181), whose first row is `bottomColor` and whose rows move towards
     * `topColor`, as the client names them.
     */
    drawVerticalGradient(
        x: number,
        y: number,
        width: number,
        height: number,
        topColor: number,
        bottomColor: number,
    ): void {
        if (this.clipLeft > x) {
            width -= this.clipLeft - x;
            x = this.clipLeft;
        }
        if (this.clipRight < width + x) width = this.clipRight - x;
        const topR = (topColor >> 16) & 255;
        const topG = (topColor >> 8) & 255;
        const topB = topColor & 255;
        const btmR = (bottomColor >> 16) & 255;
        const btmG = (bottomColor >> 8) & 255;
        const btmB = bottomColor & 255;
        let step = 1;
        if (this.interlace) {
            step = 2;
            if ((y & 1) !== 0) {
                y++;
                height--;
            }
        }
        // The row written: a row clipped moves it on by one, a row drawn by the step, as the client's pointer moves.
        let dest = y;
        for (let yi = 0; yi < height; yi += step) {
            const row = y + yi;
            if (row < this.clipTop || row >= this.clipBottom) {
                dest++;
                continue;
            }
            const colour =
                (Math.trunc((topG * yi + btmG * (height - yi)) / height) << 8) +
                (Math.trunc((btmR * (height - yi) + topR * yi) / height) << 16) +
                Math.trunc((yi * topB + btmB * (height - yi)) / height);
            let i = x + dest * this.width;
            for (let xi = 0; xi < width; xi++) this.plot(i++, colour);
            dest += step;
        }
    }

    /**
     * GraphicsController.drawSprite(Sprite, int, int, int, int, int) (:2228-2312): the sprite scaled to `destWidth` ×
     * `destHeight`, its pixels of 0 skipped and the rest copied (plot_scale_black_mask, :919-956). A clip at the top or
     * left puts the row or column back at 0, as the client's does; a write past the pixels ends the draw, as the
     * client's caught exception does.
     */
    drawSpriteSized(sprite: Sprite, x: number, y: number, destWidth: number, destHeight: number): void {
        const spriteWidth = sprite.width;
        let srcStartX = 0;
        let srcStartY = 0;
        let scaleX = Math.trunc((spriteWidth << 16) / destWidth);
        let scaleY = Math.trunc((sprite.height << 16) / destHeight);
        if (sprite.requiresShift) {
            const bw = sprite.boxWidth;
            const bh = sprite.boxHeight;
            if (bw === 0 || bh === 0) return;
            if ((sprite.yShift * destHeight) % bh !== 0) {
                srcStartY = Math.trunc(((bh - ((destHeight * sprite.yShift) % bh)) << 16) / destHeight);
            }
            scaleX = Math.trunc((bw << 16) / destWidth);
            if ((sprite.xShift * destWidth) % bw !== 0) {
                srcStartX = Math.trunc(((bw - ((sprite.xShift * destWidth) % bw)) << 16) / destWidth);
            }
            x += Math.trunc((destWidth * sprite.xShift + bw - 1) / bw);
            scaleY = Math.trunc((bh << 16) / destHeight);
            y += Math.trunc((bh + destHeight * sprite.yShift - 1) / bh);
            destHeight = Math.trunc(((sprite.height - (srcStartY >> 16)) * destHeight) / bh);
            destWidth = Math.trunc((destWidth * (spriteWidth - (srcStartX >> 16))) / bw);
        }
        let head = x + this.width * y;
        if (y < this.clipTop) {
            const lost = this.clipTop - y;
            srcStartY += scaleY * lost;
            destHeight -= lost;
            head += this.width * lost;
            y = 0;
        }
        let stride = this.width - destWidth;
        if (y + destHeight >= this.clipBottom) destHeight -= y - this.clipBottom + destHeight + 1;
        if (x < this.clipLeft) {
            const lost = this.clipLeft - x;
            destWidth -= lost;
            stride += lost;
            head += lost;
            x = 0;
            srcStartX += scaleX * lost;
        }
        if (this.clipRight <= x + destWidth) {
            const lost = 1 + x + (destWidth - this.clipRight);
            stride += lost;
            destWidth -= lost;
        }
        let step = 1;
        if (this.interlace) {
            if ((y & 1) !== 0) {
                destHeight--;
                head += this.width;
            }
            stride += this.width;
            step = 2;
            scaleY += scaleY;
        }
        const first = srcStartX;
        for (let i = -destHeight; i < 0; i += step) {
            const rowHead = (srcStartY >> 16) * spriteWidth;
            srcStartY += scaleY;
            for (let j = -destWidth; j < 0; j++) {
                const colour = sprite.pixels[(srcStartX >> 16) + rowHead] as number | undefined;
                srcStartX += scaleX;
                if (colour === undefined) return;
                if (colour !== 0) {
                    if (head < 0 || head >= this.pixels.length) return;
                    this.plot(head, colour);
                }
                head++;
            }
            head += stride;
            srcStartX = first;
        }
    }

    /** GraphicsController.drawSprite(Sprite, int, int) (:2091): the sprite unscaled, its pixels of 0 skipped. */
    drawSprite(sprite: Sprite, x: number, y: number): void {
        if (sprite.requiresShift) {
            x += sprite.xShift;
            y += sprite.yShift;
        }
        let rows = sprite.height;
        let cols = sprite.width;
        let src = 0;
        let srcSkip = 0;
        if (this.clipTop > y) {
            const lost = this.clipTop - y;
            rows -= lost;
            y = this.clipTop;
            src += lost * cols;
        }
        if (y + rows >= this.clipBottom) rows -= 1 + (rows + y - this.clipBottom);
        if (x < this.clipLeft) {
            const lost = this.clipLeft - x;
            src += lost;
            cols -= lost;
            srcSkip += lost;
            x = this.clipLeft;
        }
        if (x + cols >= this.clipRight) {
            const lost = x + cols - this.clipRight + 1;
            cols -= lost;
            srcSkip += lost;
        }
        if (cols <= 0 || rows <= 0) return;
        let step = 1;
        if (this.interlace) {
            if ((y & 1) !== 0) {
                y++;
                rows--;
            }
            step = 2;
            srcSkip += sprite.width;
        }
        for (let r = 0; r < rows; r += step) {
            let dest = (y + r) * this.width + x;
            for (let c = 0; c < cols; c++, dest++) {
                const v = sprite.pixels[src++];
                if (v !== 0) this.plot(dest, v);
            }
            src += srcSkip;
        }
    }

    /** GraphicsController.a(Sprite, int, int, int, int) (:358): the sprite unscaled at `alpha` of 256. */
    drawSpriteAlpha(sprite: Sprite, x: number, y: number, alpha: number): void {
        if (sprite.requiresShift) {
            x += sprite.xShift;
            y += sprite.yShift;
        }
        let rows = sprite.height;
        let cols = sprite.width;
        let src = 0;
        let srcSkip = 0;
        if (y < this.clipTop) {
            const lost = this.clipTop - y;
            y = this.clipTop;
            rows -= lost;
            src += lost * cols;
        }
        if (rows + y >= this.clipBottom) rows -= 1 + rows + (y - this.clipBottom);
        if (x < this.clipLeft) {
            const lost = this.clipLeft - x;
            srcSkip += lost;
            src += lost;
            x = this.clipLeft;
            cols -= lost;
        }
        if (this.clipRight <= x + cols) {
            const lost = x + cols + 1 - this.clipRight;
            cols -= lost;
            srcSkip += lost;
        }
        if (cols <= 0 || rows <= 0) return;
        let step = 1;
        if (this.interlace) {
            srcSkip += sprite.width;
            step = 2;
            if ((y & 1) !== 0) {
                rows--;
                y++;
            }
        }
        const inverse = 256 - alpha;
        for (let r = 0; r < rows; r += step) {
            let i = (y + r) * this.width + x;
            for (let c = 0; c < cols; c++, i++) {
                const v = sprite.pixels[src++];
                if (v === 0) continue;
                const cover = this.cover[i];
                if (cover === 256) {
                    const d = this.pixels[i];
                    this.pixels[i] =
                        ((((alpha * (v & 0xff00) + inverse * (d & 0xff00)) & 0xff0000) +
                            ((inverse * (d & 0xff00ff) + (v & 0xff00ff) * alpha) & 0xff00ff00)) >>>
                            8) &
                        0xffffff;
                } else {
                    this.blendOver(i, v, alpha);
                }
            }
            src += srcSkip;
        }
    }

    /** `colour` at `alpha` of 256 over a pixel drawn translucent or not at all, as the client would over its scene. */
    private blendOver(i: number, colour: number, alpha: number): void {
        const c = this.cover[i];
        if (c === 0) {
            this.pixels[i] = colour & 0xffffff;
            this.cover[i] = alpha;
            return;
        }
        const p = this.pixels[i];
        const under = (c * (256 - alpha)) >> 8;
        const total = alpha + under;
        const blend = (shift: number): number =>
            Math.round((((colour >> shift) & 255) * alpha + ((p >> shift) & 255) * under) / total);
        this.pixels[i] = rgb(blend(16), blend(8), blend(0));
        this.cover[i] = total;
    }

    /**
     * GraphicsController.drawSpriteClipping (:2501) with no masks, mirror or skew, as the chat box's bar is drawn: the
     * sprite scaled to `width` × `height`, each colour channel at 255/256 twice (plot_tran_scale_with_mask, :2739-2830,
     * its colour transform 0xFFFFFFFF).
     */
    drawSpriteScaled(sprite: Sprite, x: number, y: number, width: number, height: number): void {
        let scaleX = Math.trunc((sprite.width << 16) / width);
        let scaleY = Math.trunc((sprite.height << 16) / height);
        let srcStartX = 0;
        let srcStartY = 0;
        if (sprite.requiresShift) {
            const bw = sprite.boxWidth;
            const bh = sprite.boxHeight;
            if (bw === 0 || bh === 0) return;
            scaleX = Math.trunc((bw << 16) / width);
            scaleY = Math.trunc((bh << 16) / height);
            const xs = sprite.xShift;
            const ys = sprite.yShift;
            x += Math.trunc((bw + xs * width - 1) / bw);
            y += Math.trunc((ys * height + bh - 1) / bh);
            if ((xs * width) % bw !== 0) srcStartX = Math.trunc(((bw - ((width * xs) % bw)) << 16) / width);
            if ((ys * height) % bh !== 0) srcStartY = Math.trunc(((bh - ((height * ys) % bh)) << 16) / height);
            width = Math.trunc((scaleX + ((sprite.width << 16) - (srcStartX + 1))) / scaleX);
            height = Math.trunc(((sprite.height << 16) - srcStartY - (1 - scaleY)) / scaleY);
        }
        if (y < this.clipTop) {
            const lost = this.clipTop - y;
            height -= lost;
            srcStartY += lost * scaleY;
            y = this.clipTop;
        }
        if (y + height >= this.clipBottom) height -= 1 + y + height - this.clipBottom;
        const tone = (c: number): number => (((c * 255) >> 8) * 255) >> 8;
        for (let r = 0; r < height; r++, srcStartY += scaleY) {
            const rowHead = (srcStartY >> 16) * sprite.width;
            let first = x;
            let count = width;
            let sx = srcStartX;
            if (first < this.clipLeft) {
                const lost = this.clipLeft - first;
                first = this.clipLeft;
                count = width - lost;
                sx += scaleX * lost;
            }
            if (first + count >= this.clipRight) count -= first + count - this.clipRight;
            if (this.skipsRow(y + r, y, 1)) continue;
            const row = (y + r) * this.width;
            for (let j = first; j < first + count; j++, sx += scaleX) {
                const v = sprite.pixels[rowHead + (sx >> 16)];
                if (v === 0) continue;
                let red = (v >> 16) & 255;
                let green = (v >> 8) & 255;
                let blue = v & 255;
                if (red === green && green === blue) {
                    red = (255 * red) >> 8;
                    green = (255 * green) >> 8;
                    blue = (255 * blue) >> 8;
                }
                this.plot(row + j, rgb(tone(red), tone(green), tone(blue)));
            }
        }
    }

    /** GraphicsController.setPixel (:2485). */
    setPixel(x: number, y: number, colour: number): void {
        if (this.clipLeft <= x && this.clipTop <= y && this.clipRight > x && this.clipBottom > y) {
            this.plot(x + this.width * y, colour);
        }
    }

    /**
     * GraphicsController.drawCircle (:1431), `alpha` of 256, blended as drawBoxAlpha blends. The client bounds it by the
     * surface, not the clip.
     */
    drawCircle(x: number, y: number, radius: number, colour: number, alpha: number): void {
        const destAlpha = 256 - alpha;
        const srcR = alpha * ((colour >> 16) & 255);
        const srcG = ((colour >> 8) & 255) * alpha;
        const srcB = alpha * (colour & 255);
        let startY = y - radius;
        if (startY < 0) startY = 0;
        let endY = y + radius;
        if (this.height <= endY) endY = this.height - 1;
        let step = 1;
        if (this.interlace) {
            if ((startY & 1) !== 0) startY++;
            step = 2;
        }
        for (let py = startY; endY >= py; py += step) {
            const dy = py - y;
            const half = Math.trunc(Math.sqrt(radius * radius - dy * dy));
            let startX = x - half;
            if (startX < 0) startX = 0;
            let endX = x + half;
            if (this.width <= endX) endX = this.width - 1;
            let i = startX + this.width * py;
            for (let px = startX; endX >= px; px++, i++) {
                if (this.cover[i] === 256) {
                    const p = this.pixels[i];
                    const destB = (p & 255) * destAlpha;
                    const destG = destAlpha * ((p & 0xff00) >> 8);
                    const destR = destAlpha * ((p & 0xff0000) >> 16);
                    this.pixels[i] =
                        ((destB + srcB) >> 8) + (((srcG + destG) >> 8) << 8) + (((srcR + destR) >> 8) << 16);
                } else if (alpha > 0) {
                    this.blendOver(i, colour, alpha);
                }
            }
        }
    }

    private edgeLeft = new Int32Array(0);
    private edgeRight = new Int32Array(0);
    private edgeLeftU = new Int32Array(0);
    private edgeLeftV = new Int32Array(0);
    private edgeRightU = new Int32Array(0);
    private edgeRightV = new Int32Array(0);

    /**
     * GraphicsController.drawMinimapSprite (:1771), in the client's argument order: the sprite turned by `rotation`
     * 256ths of a turn and scaled by `scale` / 128 round its draw box's middle at `x`, `y`. A sprite without shifts is
     * drawn whole, its pixels of 0 black (plot_horiz_line, :635); one with shifts skips them (plot_trans_horiz_line,
     * :697). Its rows are bounded by the clip and the surface, its columns by the clip.
     */
    drawMinimapSprite(sprite: Sprite, y: number, x: number, scale: number, rotation: number): void {
        const height = this.height;
        let left = -idiv(sprite.boxWidth, 2);
        let top = -idiv(sprite.boxHeight, 2);
        if (sprite.requiresShift) {
            left += sprite.xShift;
            top += sprite.yShift;
        }
        const right = sprite.width + left;
        const bottom = sprite.height + top;
        rotation &= 255;
        const sin = imul(TRIG_256[rotation], scale);
        const cos = imul(TRIG_256[rotation + 256], scale);
        // The corners: the sprite's top left, top right, bottom right and bottom left.
        const x1 = x + ((imul(cos, left) + imul(top, sin)) >> 22);
        const y1 = y + ((imul(top, cos) - imul(left, sin)) >> 22);
        const x2 = ((imul(right, cos) + imul(top, sin)) >> 22) + x;
        const y2 = y + ((imul(cos, top) - imul(right, sin)) >> 22);
        const x3 = ((imul(sin, bottom) + imul(cos, right)) >> 22) + x;
        const y3 = ((imul(cos, bottom) - imul(sin, right)) >> 22) + y;
        const x4 = ((imul(left, cos) + imul(sin, bottom)) >> 22) + x;
        const y4 = y + ((imul(bottom, cos) - imul(left, sin)) >> 22);

        let minY = y1;
        let maxY = y1;
        if (y1 > y2) minY = y2;
        else if (y2 > y1) maxY = y2;
        if (minY > y3) minY = y3;
        else if (y3 > maxY) maxY = y3;
        if (minY > y4) minY = y4;
        else if (y4 > maxY) maxY = y4;
        if (this.clipTop > minY) minY = this.clipTop;
        if (this.edgeLeft.length !== height + 1) {
            this.edgeLeft = new Int32Array(height + 1);
            this.edgeRight = new Int32Array(height + 1);
            this.edgeLeftU = new Int32Array(height + 1);
            this.edgeLeftV = new Int32Array(height + 1);
            this.edgeRightU = new Int32Array(height + 1);
            this.edgeRightV = new Int32Array(height + 1);
        }
        const eL = this.edgeLeft;
        const eR = this.edgeRight;
        const eLU = this.edgeLeftU;
        const eLV = this.edgeLeftV;
        const eRU = this.edgeRightU;
        const eRV = this.edgeRightV;
        if (maxY > this.clipBottom) maxY = this.clipBottom;
        for (let row = minY; row <= maxY; row++) {
            eL[row] = 99999999;
            eR[row] = -99999999;
        }

        // The four edges' walks share their steps: an edge with no height keeps the last edge's, as the client's do.
        const lastU = sprite.width - 1;
        const lastV = sprite.height - 1;
        let stepX = 0;
        let stepU = 0;
        let stepV = 0;
        let from: number;
        let to: number;
        let ex: number;
        let u: number;
        let v: number;

        // Top left to bottom left.
        if (y1 > y4) {
            to = y1;
            v = lastV << 8;
            from = y4;
            ex = x4 << 8;
        } else {
            to = y4;
            from = y1;
            v = 0;
            ex = x1 << 8;
        }
        if (y1 !== y4) {
            stepV = idiv(lastV << 8, y4 - y1);
            stepX = idiv((x4 - x1) << 8, y4 - y1);
        }
        if (from < 0) {
            ex = (ex - imul(stepX, from)) | 0;
            v = (v - imul(from, stepV)) | 0;
            from = 0;
        }
        if (height - 1 < to) to = height - 1;
        for (let row = from; to >= row; row++) {
            eL[row] = eR[row] = ex;
            ex = (ex + stepX) | 0;
            eRU[row] = 0;
            eLU[row] = 0;
            eLV[row] = eRV[row] = v;
            v = (v + stepV) | 0;
        }

        // Top left to top right.
        if (y1 !== y2) {
            stepX = idiv((x2 - x1) << 8, y2 - y1);
            stepU = idiv(lastU << 8, y2 - y1);
        }
        if (y2 < y1) {
            u = lastU << 8;
            to = y1;
            from = y2;
            ex = x2 << 8;
        } else {
            ex = x1 << 8;
            from = y1;
            u = 0;
            to = y2;
        }
        if (height - 1 < to) to = height - 1;
        if (from < 0) {
            u = (u - imul(stepU, from)) | 0;
            ex = (ex - imul(stepX, from)) | 0;
            from = 0;
        }
        for (let row = from; to >= row; row++) {
            if (eL[row] > ex) {
                eL[row] = ex;
                eLU[row] = u;
                eLV[row] = 0;
            }
            if (ex > eR[row]) {
                eR[row] = ex;
                eRU[row] = u;
                eRV[row] = 0;
            }
            ex = (ex + stepX) | 0;
            u = (u + stepU) | 0;
        }

        // Top right to bottom right.
        if (y3 >= y2) {
            u = lastU << 8;
            v = 0;
            from = y2;
            ex = x2 << 8;
            to = y3;
        } else {
            u = lastU << 8;
            to = y2;
            v = lastV << 8;
            ex = x3 << 8;
            from = y3;
        }
        if (y2 !== y3) {
            stepV = idiv(lastV << 8, y3 - y2);
            stepX = idiv((x3 - x2) << 8, y3 - y2);
        }
        if (to > height - 1) to = height - 1;
        if (from < 0) {
            ex = (ex - imul(stepX, from)) | 0;
            v = (v - imul(stepV, from)) | 0;
            from = 0;
        }
        for (let row = from; row <= to; row++) {
            if (eL[row] > ex) {
                eL[row] = ex;
                eLU[row] = u;
                eLV[row] = v;
            }
            if (ex > eR[row]) {
                eR[row] = ex;
                eRU[row] = u;
                eRV[row] = v;
            }
            ex = (ex + stepX) | 0;
            v = (v + stepV) | 0;
        }

        // Bottom right to bottom left.
        if (y4 !== y3) {
            stepX = idiv((x4 - x3) << 8, y4 - y3);
            stepU = idiv(-lastU << 8, y4 - y3);
        }
        if (y4 < y3) {
            u = 0;
            to = y3;
            from = y4;
            v = lastV << 8;
            ex = x4 << 8;
        } else {
            from = y3;
            v = lastV << 8;
            ex = x3 << 8;
            u = lastU << 8;
            to = y4;
        }
        if (from < 0) {
            ex = (ex - imul(from, stepX)) | 0;
            u = (u - imul(from, stepU)) | 0;
            from = 0;
        }
        if (height - 1 < to) to = height - 1;
        for (let row = from; to >= row; row++) {
            if (ex < eL[row]) {
                eL[row] = ex;
                eLU[row] = u;
                eLV[row] = v;
            }
            if (ex > eR[row]) {
                eR[row] = ex;
                eRU[row] = u;
                eRV[row] = v;
            }
            ex = (ex + stepX) | 0;
            u = (u + stepU) | 0;
        }

        const src = sprite.pixels;
        const srcWidth = sprite.width;
        let rowHead = imul(minY, this.width);
        for (let row = minY; row < maxY; row++, rowHead += this.width) {
            if (this.interlace && (row & 1) !== 0) continue;
            let start = eL[row] >> 8;
            let end = eR[row] >> 8;
            if (end - start <= 0) continue;
            let su = eLU[row] << 9;
            const du = idiv(((eRU[row] << 9) - su) | 0, end - start);
            let sv = eLV[row] << 9;
            const dv = idiv(((eRV[row] << 9) - sv) | 0, end - start);
            if (end > this.clipRight) end = this.clipRight;
            if (start < this.clipLeft) {
                sv = (sv + imul(this.clipLeft - start, dv)) | 0;
                su = (su + imul(this.clipLeft - start, du)) | 0;
                start = this.clipLeft;
            }
            let dest = start + rowHead;
            for (let n = start - end; n < 0; n++, dest++) {
                const colour = src[(sv >> 17) * srcWidth + (su >> 17)];
                if (!sprite.requiresShift || colour !== 0) this.plot(dest, colour);
                su = (su + du) | 0;
                sv = (sv + dv) | 0;
            }
        }
    }

    /**
     * GraphicsController.drawSpriteClipping (:2501) as the GUI calls it, unmirrored and unskewed: the sprite scaled
     * into `width` by `height`, its grey pixels tinted by `colorMask`, its blue-grey ones by `blueMask`
     * (plot_tran_scale_with_mask, :2739).
     */
    drawSpriteClipping(
        sprite: Sprite,
        x: number,
        y: number,
        width: number,
        height: number,
        colorMask: number,
        blueMask: number,
        dummy = 1,
    ): void {
        if (colorMask === 0) colorMask = 0xffffff;
        const spriteWidth = sprite.width;
        let srcStartX = 0;
        let srcStartY = 0;
        let scaleX = Math.trunc((spriteWidth << 16) / width);
        let scaleY = Math.trunc((sprite.height << 16) / height);
        if (sprite.requiresShift) {
            const boxW = sprite.boxWidth;
            const boxH = sprite.boxHeight;
            if (boxW === 0 || boxH === 0) return;
            scaleX = Math.trunc((boxW << 16) / width);
            scaleY = Math.trunc((boxH << 16) / height);
            const xShift = sprite.xShift;
            const yShift = sprite.yShift;
            x += Math.trunc((boxW + xShift * width - 1) / boxW);
            const dy = Math.trunc((yShift * height + boxH - 1) / boxH);
            if ((xShift * width) % boxW !== 0)
                srcStartX = Math.trunc(((boxW - ((width * xShift) % boxW)) << 16) / width);
            y += dy;
            if ((yShift * height) % boxH !== 0)
                srcStartY = Math.trunc(((boxH - ((height * yShift) % boxH)) << 16) / height);
            width = Math.trunc((scaleX + ((sprite.width << 16) - (srcStartX + 1))) / scaleX);
            height = Math.trunc(((sprite.height << 16) - srcStartY - (1 - scaleY)) / scaleY);
        }
        let destRowHead = this.width * y;
        const destFirstColumn = x << 16;
        if (y < this.clipTop) {
            const lost = this.clipTop - y;
            height -= lost;
            srcStartY += lost * scaleY;
            destRowHead += this.width * lost;
            y = this.clipTop;
        }
        if (y + height >= this.clipBottom) height -= 1 + y + height - this.clipBottom;

        const maskR = (colorMask >> 16) & 0xff;
        const maskG = (colorMask >> 8) & 0xff;
        const maskB = colorMask & 0xff;
        if (blueMask === 0) blueMask = 0xffffff;
        const firstColumn = srcStartX;
        const firstRow = y;
        for (let i = 0; i < height; i++) {
            if (this.skipsRow(firstRow + i, firstRow, dummy)) {
                srcStartY += scaleY;
                destRowHead += this.width;
                continue;
            }
            const srcRowHead = (srcStartY >> 16) * spriteWidth;
            let duFirstColumn = destFirstColumn >> 16;
            let duColumnCount = width;
            if (duFirstColumn < this.clipLeft) {
                const lost = this.clipLeft - duFirstColumn;
                duFirstColumn = this.clipLeft;
                duColumnCount = width - lost;
                srcStartX += scaleX * lost;
            }
            if (duFirstColumn + duColumnCount >= this.clipRight) {
                duColumnCount -= duColumnCount + duFirstColumn - this.clipRight;
            }
            for (let j = duFirstColumn; j < duColumnCount + duFirstColumn; j++) {
                const colour = sprite.pixels[srcRowHead + (srcStartX >> 16)];
                if (colour !== 0) {
                    let r = (colour >> 16) & 0xff;
                    let g = (colour >> 8) & 0xff;
                    let b = colour & 0xff;
                    if (r === g && g === b) {
                        r = (maskR * r) >> 8;
                        g = (maskG * g) >> 8;
                        b = (maskB * b) >> 8;
                    } else if (blueMask !== 0xffffff && r === g && b !== r) {
                        const shifter = r * b;
                        r = (((blueMask >> 16) & 0xff) * shifter) >> 16;
                        g = (((blueMask >> 8) & 0xff) * shifter) >> 16;
                        b = ((blueMask & 0xff) * shifter) >> 16;
                    }
                    // The client's colourTransform 0xFFFFFFFF: the sprite at 255 of 256, the canvas at 1.
                    const p = this.pixels[destRowHead + j];
                    const under = this.cover[destRowHead + j] === 0 ? 0 : 1;
                    this.plot(
                        destRowHead + j,
                        (((((r * 255) >> 8) * 255 + ((p >> 16) & 0xff) * under) >> 8) << 16) +
                            (((((g * 255) >> 8) * 255 + ((p >> 8) & 0xff) * under) >> 8) << 8) +
                            ((((b * 255) >> 8) * 255 + (p & 0xff) * under) >> 8),
                    );
                }
                srcStartX += scaleX;
            }
            srcStartY += scaleY;
            srcStartX = firstColumn;
            destRowHead += this.width;
        }
    }

    /** GraphicsController.fontHeight (:2334). */
    fontHeight(font: number): number {
        return [12, 14, 14, 15, 15, 19, 24, 29][font] ?? 0;
    }

    /** GraphicsController.stringWidth (:2612). */
    stringWidth(font: number, str: string): number {
        const data = this.fonts[font];
        let width = 0;
        for (let i = 0; i < str.length; i++) {
            if (str[i] === "@" && i + 4 < str.length && str[i + 4] === "@") {
                i += 4;
            } else if (str[i] === "~" && i + 4 < str.length && str[i + 4] === "~") {
                i += 4;
            } else {
                let c = str.charCodeAt(i);
                if (c >= 256) c = 32;
                width += data[CHAR_ADDRESS[c] + 7];
            }
        }
        return width;
    }

    /** GraphicsController.drawString (:2224). */
    drawString(str: string, x: number, y: number, colour: number, font: number): void {
        this.drawColoredString(x, y, str, font, colour);
    }

    /** GraphicsController.drawColoredStringCentered (:1691). */
    drawStringCentered(str: string, x: number, y: number, colour: number, font: number): void {
        this.drawColoredString(x - Math.trunc(this.stringWidth(font, str) / 2), y, str, font, colour);
    }

    /**
     * GraphicsController.drawColoredString (:1487), logged in: a crown first where `crown` names one (its top byte the
     * crown's number from 1, the rest the colour it is tinted by, :1490-1511), then `@col@` codes, `~nnn~` and `~nnnn~`
     * columns, and each glyph of a colour other than black over its black shadow, one pixel right and one down.
     */
    drawColoredString(x: number, y: number, str: string, font: number, colour: number, crown = 0): void {
        if (crown > 0) {
            const sprite = this.crowns[(crown >>> 24) - 1] as Sprite | undefined;
            if (sprite !== undefined) {
                this.drawSpriteClipping(sprite, x, y - sprite.height, sprite.width, sprite.height, crown & 0xffffff, 0);
                x += sprite.width + 5;
            }
        }
        const data = this.fonts[font];
        for (let i = 0; i < str.length; i++) {
            if (str[i] === "@" && i + 4 < str.length && str[i + 4] === "@") {
                const key = str.substring(i + 1, i + 4).toLowerCase();
                const c = COLOURS[key] as number | undefined;
                if (c !== undefined) colour = c;
                else if (key === "ran") colour = Math.trunc(0xffffff * Math.random());
                i += 4;
            } else if (str[i] === "~" && i + 4 < str.length && str[i + 4] === "~") {
                const n = str.substring(i + 1, i + 4);
                if (/^[0-9]{3}$/.test(n)) x = Number(n);
                i += 4;
            } else if (str[i] === "~" && i + 5 < str.length && str[i + 5] === "~") {
                const n = str.substring(i + 1, i + 5);
                if (/^[0-9]{4}$/.test(n)) x = Number(n);
                i += 5;
            } else {
                let c = str.charCodeAt(i);
                if (c === 160) c = 32;
                if (c >= 256) c = 32;
                const addr = CHAR_ADDRESS[c];
                if (colour !== 0) {
                    this.plotCharacter(data, 1 + x, 0, addr, y);
                    this.plotCharacter(data, x, 0, addr, y + 1);
                }
                this.plotCharacter(data, x, colour, addr, y);
                x += data[addr + 7];
            }
        }
    }

    /** GraphicsController.plotCharacter (:151) and plotLetter (:2351); the client's fonts are none anti-aliased. */
    private plotCharacter(data: Int8Array, x: number, colour: number, addr: number, y: number): void {
        let width = data[addr + 3];
        let height = data[addr + 4];
        let left = x + data[addr + 5];
        let top = y - data[addr + 6];
        let src = (data[addr] << 14) + (data[addr + 1] << 7) + data[addr + 2];
        if (top < this.clipTop) {
            const lost = this.clipTop - top;
            src += lost * width;
            height -= lost;
            top = this.clipTop;
        }
        if (top + height >= this.clipBottom) height -= 1 + top + height - this.clipBottom;
        let srcStride = 0;
        if (this.clipLeft > left) {
            const lost = this.clipLeft - left;
            srcStride += lost;
            width -= lost;
            src += lost;
            left = this.clipLeft;
        }
        if (this.clipRight <= width + left) {
            const lost = width + left - this.clipRight + 1;
            srcStride += lost;
            width -= lost;
        }
        if (width <= 0 || height <= 0) return;
        for (let r = 0; r < height; r++) {
            let dest = (top + r) * this.width + left;
            for (let c = 0; c < width; c++, dest++) {
                if (data[src++] !== 0) this.plot(dest, colour);
            }
            src += srcStride;
        }
    }

    /** The buffer as RGBA, each pixel's coverage its alpha. */
    toRgba(out: Uint8ClampedArray): void {
        for (let i = 0, o = 0; i < this.pixels.length; i++, o += 4) {
            const p = this.pixels[i];
            out[o] = (p >> 16) & 255;
            out[o + 1] = (p >> 8) & 255;
            out[o + 2] = p & 255;
            out[o + 3] = Math.min(255, this.cover[i]);
        }
    }
}
