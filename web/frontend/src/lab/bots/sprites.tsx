import {useEffect, useReducer, useRef} from "react";
import {drawPortrait, portrait, portraitNow, type PortraitImage} from "@world3d/portraits";
import {item} from "./gamedata/index.ts";
import {ItemGlyph} from "./ItemGlyph";

const loaded = new Set<() => void>();
const asked = new Set<number>();

/** An item's inventory sprite now, or null while it loads or when the bake's sprites are out of reach. */
function itemSprite(id: number): PortraitImage | null {
    const source = {kind: "item", id} as const;
    const now = portraitNow(source);
    if (now !== undefined) return now;
    if (!asked.has(id)) {
        asked.add(id);
        void portrait(source).then((img) => {
            if (img) for (const f of loaded) f();
        });
    }
    return null;
}

/** Re-renders the caller each time a sprite it may have drawn as missing arrives. */
function useSpritesLoaded(): void {
    const [, bump] = useReducer((n: number) => n + 1, 0);
    useEffect(() => {
        loaded.add(bump);
        return () => void loaded.delete(bump);
    }, []);
}

/** An item's inventory sprite, `size` CSS pixels square; the lab's own drawing till it has loaded. */
export function ItemSprite({id, size}: {id: number; size: number}) {
    useSpritesLoaded();
    const ref = useRef<HTMLCanvasElement>(null);
    const img = itemSprite(id);
    useEffect(() => {
        if (img && ref.current) drawPortrait(ref.current, img, size, window.devicePixelRatio || 1);
    }, [img, size]);
    if (!img) return <ItemGlyph item={item(id).name} size={size} />;
    return <canvas ref={ref} style={{width: size, height: size}} />;
}
