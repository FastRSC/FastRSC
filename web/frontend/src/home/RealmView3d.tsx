import {useEffect, useRef, useState} from "react";
import {type CardView, FADE_MS, joinCards, offerFrame} from "./cardSync";
import {SkFill} from "./Skeleton";

/** The decorative motions of the map follow the reader's setting (live-map-web Clouds2D.tsx:38). */
const reducedMotion = (): boolean =>
    typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Settles once `shot` is no longer seen: at once, or when its fade out ends (or a second fade's time on). */
const faded = (shot: HTMLElement): Promise<void> =>
    Number(getComputedStyle(shot).opacity) === 0
        ? Promise.resolve()
        : new Promise((done) => {
              shot.addEventListener("transitionend", () => done(), {once: true});
              setTimeout(done, FADE_MS);
          });

/** Frame `frame` of the realm's 3D card, the same image for every viewer (RealmCard3d.java). */
export const frameUrl = (realm: string, frame: number): string =>
    `/api/realms/${encodeURIComponent(realm)}/card3d/${frame}.jpg`;

/**
 * A realm's crowd in 3D: its card's frames as the website draws them, a new angle or a new crowd each frame (`frame`,
 * the card's poll). Two images stand one over the other: the next frame is decoded into the hidden one, which then fades
 * in over the shown one, the page's cards together ({@link joinCards}); until then the shown one stays. Under reduced
 * motion the first frame is held.
 */
export default function RealmView3d({realm, frame}: {realm: string; frame: number}) {
    const rootRef = useRef<HTMLDivElement>(null);
    const viewRef = useRef<CardView | null>(null);
    const [shown, setShown] = useState(false);

    useEffect(() => {
        const root = rootRef.current;
        if (!root) return;
        const shots = [...root.querySelectorAll<HTMLDivElement>(".rv-shot")];
        const imgs = [...root.querySelectorAll<HTMLImageElement>(".rv-img")];
        let front = -1;
        let showing: string | null = null;
        let staged: string | null = null;
        const back = () => (front === 0 ? 1 : 0);
        const view: CardView = {
            shown: () => showing,
            stage: async (url) => {
                const b = back();
                await faded(shots[b]);
                staged = url;
                if (imgs[b].getAttribute("src") !== url) imgs[b].src = url;
                await imgs[b].decode();
            },
            flip: () => {
                if (staged == null) return;
                const b = back();
                shots[b].classList.add("on");
                if (front >= 0) shots[front].classList.remove("on");
                front = b;
                showing = staged;
                staged = null;
                root.dataset.frame = showing;
                setShown(true);
            },
        };
        viewRef.current = view;
        const leave = joinCards(view);
        return () => {
            leave();
            viewRef.current = null;
        };
    }, []);

    useEffect(() => {
        const view = viewRef.current;
        if (!view || (view.shown() != null && reducedMotion())) return;
        offerFrame(view, frameUrl(realm, frame));
    }, [realm, frame]);

    return (
        <div className="rv" aria-hidden ref={rootRef}>
            {!shown && <SkFill />}
            {[0, 1].map((i) => (
                <div key={i} className="rv-shot">
                    <img className="rv-img" alt="" draggable={false} />
                </div>
            ))}
        </div>
    );
}
