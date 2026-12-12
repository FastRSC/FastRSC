import {useEffect, useReducer, useRef} from "react";
import {drawPortrait, portrait, portraitNow, type PortraitImage, type PortraitSource} from "@world3d/portraits";
import {ITEMS} from "./sim.ts";
import {ItemGlyph} from "./ItemGlyph";

export type {PortraitSource};

const loaded = new Set<() => void>();
const asked = new Set<string>();

/** The game's sprite for `source` now, or null while it loads or when the bake's sprites are out of reach. */
export function sprite(source: PortraitSource): PortraitImage | null {
    const now = portraitNow(source);
    if (now !== undefined) return now;
    const key = JSON.stringify(source);
    if (!asked.has(key)) {
        asked.add(key);
        void portrait(source).then((img) => {
            if (img) for (const f of loaded) f();
        });
    }
    return null;
}

/** Re-renders the caller each time a sprite it may have drawn as missing arrives. */
export function useSpritesLoaded(): void {
    const [, bump] = useReducer((n: number) => n + 1, 0);
    useEffect(() => {
        loaded.add(bump);
        return () => void loaded.delete(bump);
    }, []);
}

/** An item's inventory sprite, `size` CSS pixels square; the lab's own drawing till it has loaded. */
export function ItemSprite({item, size}: {item: string; size: number}) {
    useSpritesLoaded();
    const ref = useRef<HTMLCanvasElement>(null);
    const img = sprite({kind: "item", id: ITEMS[item].id});
    useEffect(() => {
        if (img && ref.current) drawPortrait(ref.current, img, size, window.devicePixelRatio || 1);
    }, [img, size]);
    if (!img) return <ItemGlyph item={item} size={size} />;
    return <canvas ref={ref} style={{width: size, height: size}} />;
}
