import {useEffect, useLayoutEffect, useRef, useState} from "react";
import {drawPortrait, portrait, portraitNow, type PortraitImage, type PortraitSource} from "./portraits";

/**
 * A portrait as the map's card shows it ({@link portrait}), small: drawn to fit a `box`-pixel square, centred in it, as
 * {@link SkillIcon} draws a skill's. The square is kept, empty, while its atlas loads and for a source with no portrait.
 */
function PortraitIcon({source, box}: {source: PortraitSource; box: number}) {
    const key = JSON.stringify(source);
    const now = portraitNow(source);
    const [made, setMade] = useState<{key: string; img: PortraitImage | null} | null>(null);
    useEffect(() => {
        if (now !== undefined) return;
        let alive = true;
        void portrait(JSON.parse(key) as PortraitSource).then((img) => {
            if (alive) setMade({key, img});
        });
        return () => {
            alive = false;
        };
    }, [key, now]);
    const img = now !== undefined ? now : made?.key === key ? made.img : null;
    const ref = useRef<HTMLCanvasElement>(null);
    // Drawn before the browser paints, so the square never shows a frame of an empty canvas.
    useLayoutEffect(() => {
        if (ref.current && img) drawPortrait(ref.current, img, box, window.devicePixelRatio || 1);
    }, [img, box]);
    return (
        <span
            aria-hidden
            style={{
                display: "inline-flex",
                flex: "none",
                alignItems: "center",
                justifyContent: "center",
                width: box,
                height: box,
                overflow: "hidden",
            }}
        >
            {img && <canvas ref={ref} style={{width: box, height: box, imageRendering: "pixelated"}} />}
        </span>
    );
}

/** An NPC's portrait as the map's card shows it, small ({@link PortraitIcon}): nothing for an NPC with none. */
export function NpcIcon({id, box}: {id: number; box: number}) {
    return <PortraitIcon source={{kind: "npc", id}} box={box} />;
}

/** A scenery object's preview as the map's card shows it, small ({@link PortraitIcon}): nothing for one with none. */
export function ObjectIcon({id, box}: {id: number; box: number}) {
    return <PortraitIcon source={{kind: "object", id, dir: 0}} box={box} />;
}
