import {useEffect, useState} from "react";
import {fetchSpriteSheet, onAssetsChange, type SpriteSheet} from "./api";

let lastSheet: SpriteSheet | null = null;
onAssetsChange(() => {
    lastSheet = null;
});

function useSpriteSheet(): SpriteSheet | null {
    const [sheet, setSheet] = useState(lastSheet);
    useEffect(() => {
        let alive = true;
        const loading = fetchSpriteSheet();
        loading.then(
            (s) => {
                if (fetchSpriteSheet() === loading) lastSheet = s;
                if (alive) setSheet(s);
            },
            () => undefined,
        );
        return () => {
            alive = false;
        };
    }, []);
    return sheet;
}

/**
 * A sprite of the client's sheet (`sprites.json`) by name, drawn to fit a `box`-pixel square, centred in it: at the
 * largest whole scale that fits (at least 1x, cropped to the square), or, with `shrink`, scaled down to fit when the
 * sprite is larger than the square. The square is kept, empty, while the sheet loads and for a name it has no sprite for.
 */
export function SpriteIcon({name, box, shrink = false}: {name: string; box: number; shrink?: boolean}) {
    const sheet = useSpriteSheet();
    const f = sheet && Object.hasOwn(sheet.sprites, name) ? sheet.sprites[name] : null;
    const fit = f ? Math.min(box / f.w, box / f.h) : 1;
    const s = shrink && fit < 1 ? fit : Math.max(1, Math.floor(fit));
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
            {sheet && f && (
                <span
                    style={{
                        width: f.w * s,
                        height: f.h * s,
                        backgroundImage: `url(${sheet.url})`,
                        backgroundSize: `${sheet.width * s}px ${sheet.height * s}px`,
                        backgroundPosition: `${-f.x * s}px ${-f.y * s}px`,
                        imageRendering: "pixelated",
                    }}
                />
            )}
        </span>
    );
}

/**
 * A skill's icon from the client, `skill` as the bot API names it (`ATTACK`), drawn at the largest whole scale that
 * fits a `box`-pixel square (at least 1x, cropped to it), centred in it. The square is kept, empty, while the sheet
 * loads and for a skill the client has no icon for.
 */
export function SkillIcon({skill, box}: {skill: string; box: number}) {
    return <SpriteIcon name={`skill-${skill.toLowerCase()}`} box={box} />;
}
