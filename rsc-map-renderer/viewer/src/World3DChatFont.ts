import {asset, versioned} from "./api";
import {context2d, need} from "./need";
import {RSC_BLACK, RSC_OVERHEAD_COLOR, randomRscColor, tokenizeRscMarkup} from "./rscMarkup";

/** How many tinted glyph sheets are kept, one a colour, before they are all dropped. */
const KEPT_SHEETS = 32;

/** A glyph's rectangle in the font atlas, its offset from the pen, and its advance, in pixels. */
export interface Glyph {
    x: number;
    y: number;
    w: number;
    h: number;
    xo: number;
    yo: number;
    adv: number;
}

interface FontIndex {
    baked: number;
    lineHeight: number;
    chars: (Glyph & {c: number})[];
}

/**
 * The client's bold 12px font (font 1), baked to a white atlas and tinted per colour, with the
 * client's measuring, wrapping and drawing of game strings.
 */
export class GameFont {
    readonly lineHeight: number;
    /** The face's extent above and below the baseline, in pixels. */
    readonly ascent: number;
    readonly descent: number;
    private readonly glyphs = new Map<number, Glyph>();
    private readonly fallback: Glyph;
    private readonly atlas: HTMLImageElement;

    constructor(atlas: HTMLImageElement, idx: FontIndex) {
        this.atlas = atlas;
        this.lineHeight = idx.lineHeight;
        let asc = 1;
        let desc = 1;
        for (const c of idx.chars) {
            this.glyphs.set(c.c, c);
            asc = Math.max(asc, c.yo);
            desc = Math.max(desc, c.h - c.yo);
        }
        this.ascent = asc;
        this.descent = desc;
        // The client draws a character it has no glyph for as '='.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/graphics/two/Fonts.java#L18
        this.fallback = need(this.glyphs.get(61), "font glyph 61 ('=')");
    }

    glyph(code: number): Glyph {
        return this.glyphs.get(code) ?? this.fallback;
    }

    /**
     * The string's advance width in pixels, codes skipped.
     *
     * @see https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/graphics/two/GraphicsController.java#L2611 GraphicsController.stringWidth
     */
    width(str: string): number {
        let w = 0;
        for (let i = 0; i < str.length; i++) {
            if (str[i] === "@" && i + 4 < str.length && str[i + 4] === "@") {
                i += 4;
            } else if (str[i] === "~" && i + 4 < str.length && str[i + 4] === "~") {
                i += 4;
            } else {
                w += this.glyph(str.charCodeAt(i)).adv;
            }
        }
        return w;
    }

    /**
     * The lines the client breaks `str` into: at the last space once a line passes `wrapWidth` pixels,
     * mid-word when there is none. Codes stay in place.
     *
     * @see https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/graphics/two/GraphicsController.java#L805 GraphicsController.drawWrappedCenteredString
     */
    wrap(str: string, wrapWidth: number): string[] {
        const lines: string[] = [];
        let width = 0;
        let lastLineTerm = 0;
        let lastBreak = 0;
        for (let i = 0; i < str.length; i++) {
            if (str[i] === "@" && i + 4 < str.length && str[i + 4] === "@") {
                i += 4;
            } else if (str[i] === "~" && i + 4 < str.length && str[i + 4] === "~") {
                i += 4;
            } else {
                width += this.glyph(str.charCodeAt(i)).adv;
            }
            if (str[i] === " ") {
                lastBreak = i;
            }
            if (width > wrapWidth) {
                let lineEndsAt = lastBreak;
                if (lastBreak <= lastLineTerm) {
                    lineEndsAt = lastBreak = i;
                }
                lines.push(str.substring(lastLineTerm, lineEndsAt));
                lastLineTerm = i = 1 + lastBreak;
                width = 0;
            }
        }
        if (width > 0) {
            lines.push(str.substring(lastLineTerm));
        }
        return lines;
    }

    /** A line's height as drawn over a head, its shadow's pixel under it included. */
    get lineBox(): number {
        return this.ascent + this.descent + 1;
    }

    /**
     * Overhead chat laid out as the client draws it: the lines it wraps into, each with the colour it starts in (codes
     * carry across lines), and the client's bubble-collision metrics from the unwrapped width: `totalWidth`, and
     * `extraLinesHeight`, the height past the first line. Widths in pixels.
     *
     * @see https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L6555 mudclient.drawNPC
     */
    overhead(str: string, wrapWidth = 300, defaultColor = RSC_OVERHEAD_COLOR): OverheadText {
        const lines: OverheadLine[] = [];
        let color: string | null = defaultColor;
        let maxWidth = 1;
        for (const text of this.wrap(str, wrapWidth)) {
            const startColor = color;
            let random = color === null;
            for (const tok of tokenizeRscMarkup(text)) {
                if (tok.kind === "color") color = tok.color;
                else if (tok.kind === "random") {
                    color = null;
                    random = true;
                }
            }
            const width = this.width(text);
            maxWidth = Math.max(maxWidth, width);
            lines.push({text, color: startColor, random, width});
        }
        const totalWidth = this.width(str);
        return {
            lines,
            width: maxWidth,
            totalWidth,
            extraLinesHeight: Math.floor(totalWidth / wrapWidth) * this.lineHeight,
        };
    }

    /**
     * Draws one overhead line at `into`'s top left, as the client does: a black shadow one pixel right and one down
     * under every glyph not itself black. `scale` is device pixels per font pixel; `into` must hold
     * `(line.width + 1) * scale` by `lineBox * scale` and be clear. A random colour is rolled anew on each draw.
     */
    drawLine(into: CanvasRenderingContext2D, line: OverheadLine, scale: number): void {
        const runs: {color: string; text: string}[] = [];
        let color = line.color ?? randomRscColor();
        let rolled = line.color === null;
        const random = new Set<number>();
        for (const tok of tokenizeRscMarkup(line.text)) {
            if (tok.kind === "color") {
                color = tok.color;
                rolled = false;
            } else if (tok.kind === "random") {
                color = randomRscColor();
                rolled = true;
            } else if (tok.kind === "text") {
                if (rolled) random.add(runs.length);
                runs.push({color, text: tok.text});
            }
        }
        into.imageSmoothingEnabled = false;
        // The shadows first, all of them under every face.
        const black = this.tinted(RSC_BLACK, false);
        let x = 0;
        for (const r of runs) {
            if (r.color !== RSC_BLACK) {
                this.drawGlyphs(into, black, r.text, x, scale, scale, 0);
                this.drawGlyphs(into, black, r.text, x, scale, 0, scale);
            }
            x += this.width(r.text);
        }
        x = 0;
        runs.forEach((r, i) => {
            this.drawGlyphs(into, this.tinted(r.color, random.has(i)), r.text, x, scale, 0, 0);
            x += this.width(r.text);
        });
    }

    /** The glyph sheet in `color`; one rolled at random is drawn into a scratch sheet rather than kept. */
    private tinted(color: string, rolled: boolean): HTMLCanvasElement {
        const kept = rolled ? undefined : this.sheets.get(color);
        if (kept) return kept;
        if (!rolled && this.sheets.size >= KEPT_SHEETS) this.sheets.clear();
        const c = rolled ? (this.rolledSheet ??= document.createElement("canvas")) : document.createElement("canvas");
        c.width = this.atlas.naturalWidth;
        c.height = this.atlas.naturalHeight;
        const g = context2d(c);
        g.drawImage(this.atlas, 0, 0);
        g.globalCompositeOperation = "source-in";
        g.fillStyle = color;
        g.fillRect(0, 0, c.width, c.height);
        if (!rolled) this.sheets.set(color, c);
        return c;
    }

    private readonly sheets = new Map<string, HTMLCanvasElement>();
    private rolledSheet: HTMLCanvasElement | null = null;

    /** The glyphs of `text` from `sheet`, the pen starting `x` font pixels in, moved `dx`, `dy` device pixels. */
    private drawGlyphs(
        g: CanvasRenderingContext2D,
        sheet: HTMLCanvasElement,
        text: string,
        x: number,
        scale: number,
        dx: number,
        dy: number,
    ): void {
        for (let i = 0; i < text.length; i++) {
            const gl = this.glyph(text.charCodeAt(i));
            if (gl.w > 0 && gl.h > 0) {
                g.drawImage(
                    sheet,
                    gl.x,
                    gl.y,
                    gl.w,
                    gl.h,
                    (x + gl.xo) * scale + dx,
                    (this.ascent - gl.yo) * scale + dy,
                    gl.w * scale,
                    gl.h * scale,
                );
            }
            x += gl.adv;
        }
    }
}

/** A line of overhead chat: its text, codes in it; the colour it starts in, null for a random one; its width, px. */
export interface OverheadLine {
    text: string;
    color: string | null;
    /** Whether it is drawn in a random colour anywhere: drawn anew each frame, as the client rolls one each frame. */
    random: boolean;
    width: number;
}

/** Overhead chat laid out: see {@link GameFont.overhead}. */
export interface OverheadText {
    lines: OverheadLine[];
    /** The widest line's width, px. */
    width: number;
    totalWidth: number;
    extraLinesHeight: number;
}

/** The baked game font. */
export function loadGameFont(): Promise<GameFont> {
    return versioned("/api/world3d/font-h12b.json")
        .then((url) => fetch(url))
        .then((r) => {
            if (!r.ok) throw new Error(`font index ${r.status}`);
            return r.json() as Promise<FontIndex>;
        })
        .then(
            (idx) =>
                new Promise<GameFont>((res, rej) => {
                    const img = new Image();
                    img.onload = () => res(new GameFont(img, idx));
                    img.onerror = rej;
                    img.src = asset(`/api/world3d/font-h12b.png?v=${idx.baked}`);
                }),
        );
}
