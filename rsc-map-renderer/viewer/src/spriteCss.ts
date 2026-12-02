import type {SpriteSheet} from "./api";

/**
 * CSS drawing sprite `name` of `sheet`, `heightEm` tall and its width to scale, in em of the element's font, its texels
 * kept square and crisp; null when the sheet has no such sprite.
 */
export function spriteCss(sheet: SpriteSheet, name: string, heightEm: number): string | null {
    if (!Object.hasOwn(sheet.sprites, name)) return null;
    const box = sheet.sprites[name];
    if (box.h <= 0) return null;
    const k = heightEm / box.h;
    const em = (v: number) => `${(v * k).toFixed(4)}em`;
    return (
        `display:block;width:${em(box.w)};height:${em(box.h)};` +
        `background:url(${sheet.url}) ${em(-box.x)} ${em(-box.y)} / ${em(sheet.width)} ${em(sheet.height)} no-repeat;` +
        "image-rendering:pixelated;"
    );
}
