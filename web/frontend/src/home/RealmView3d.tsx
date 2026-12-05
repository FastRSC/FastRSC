import {useEffect, useRef, useState} from "react";
import {SkFill} from "./Skeleton";

/** The decorative motions of the map follow the reader's setting (live-map-web Clouds2D.tsx:38). */
const reducedMotion = (): boolean =>
    typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Frame `frame` of the realm's 3D card, the same image for every viewer (RealmCard3d.java). */
export const frameUrl = (realm: string, frame: number): string =>
    `/api/realms/${encodeURIComponent(realm)}/card3d/${frame}.jpg`;

interface Slots {
    urls: [string | null, string | null];
    front: number;
}

/**
 * A realm's crowd in 3D: its card's frames as the website draws them, a new angle or a new crowd each frame (`frame`,
 * the card's poll). Two images stand one over the other: the next frame, once loaded and decoded, goes into the hidden
 * one, which fades in over the shown one. A frame that fails keeps the one shown. Under reduced motion the first frame is
 * held.
 */
export default function RealmView3d({realm, frame}: {realm: string; frame: number}) {
    const [slots, setSlots] = useState<Slots>({urls: [null, null], front: 0});
    const heldRef = useRef(false);

    useEffect(() => {
        if (heldRef.current) return;
        const url = frameUrl(realm, frame);
        let alive = true;
        const img = new Image();
        img.src = url;
        img.decode().then(
            () => {
                if (!alive) return;
                if (reducedMotion()) heldRef.current = true;
                setSlots((s) => {
                    if (s.urls[s.front] === url) return s;
                    const back = s.urls[s.front] == null ? s.front : 1 - s.front;
                    const urls: [string | null, string | null] = [...s.urls];
                    urls[back] = url;
                    return {urls, front: back};
                });
            },
            () => undefined,
        );
        return () => {
            alive = false;
        };
    }, [realm, frame]);

    return (
        <div className="rv" aria-hidden data-frame={slots.urls[slots.front] ?? ""}>
            {slots.urls[slots.front] == null && <SkFill />}
            {slots.urls.map(
                (url, i) =>
                    url && (
                        <div key={i} className={"rv-shot" + (slots.front === i ? " on" : "")}>
                            <img className="rv-img" src={url} alt="" draggable={false} />
                        </div>
                    ),
            )}
        </div>
    );
}
