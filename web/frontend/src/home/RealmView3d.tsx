import {useEffect, useRef, useState} from "react";
import {type CardView, FADE_MS, joinCards, offerFrame} from "./cardSync";
import {SkFill} from "./Skeleton";
import {gameUrl} from "../pageState";

/** Frame `frame` of the realm's 3D card, the same image for every viewer, the game process's (RealmCard3d.java). */
export const frameUrl = (realm: string, frame: number): string =>
    gameUrl(`/api/realms/${encodeURIComponent(realm)}/card3d/${frame}.jpg`);

/**
 * A realm's crowd in 3D: its card's frames as the website draws them, a new angle or a new crowd each frame (`frame`,
 * the card's poll). Two slots stand one over the other: the next frame is loaded and decoded in an image of its own,
 * put in the hidden slot, and faded in over the shown one, which stays whole under it until the fade is over; the
 * page's cards change together ({@link joinCards}), and the frame after is loaded while this one shows.
 */
export default function RealmView3d({
    realm,
    frame,
    onShown,
}: {
    realm: string;
    frame: number;
    /** Called with each frame's address ({@link frameUrl}) as it begins to fade in. */
    onShown?: (url: string) => void;
}) {
    const rootRef = useRef<HTMLDivElement>(null);
    const viewRef = useRef<CardView | null>(null);
    const [shown, setShown] = useState(false);
    const onShownRef = useRef(onShown);
    useEffect(() => {
        onShownRef.current = onShown;
    }, [onShown]);

    useEffect(() => {
        const root = rootRef.current;
        if (!root) return;
        const shots = [...root.querySelectorAll<HTMLDivElement>(".rv3-shot")];
        let front = -1;
        let showing: string | null = null;
        let staged: string | null = null;
        let settled: Promise<void> = Promise.resolve();
        // A stage put in only while it is the last one asked for and nothing has flipped since: one that settles late,
        // after its round gave up on it, never lands in a slot that is shown or holds a later frame.
        let flips = 0;
        let stages = 0;
        // The fade's end: its slot's opacity transition over, or, should the event not come, its slot found whole after it.
        let settle: (() => void) | null = null;
        let fadeTimer: ReturnType<typeof setTimeout> | undefined;
        const onEnd = (e: TransitionEvent) => {
            if (e.target === shots[front] && e.propertyName === "opacity") settle?.();
        };
        root.addEventListener("transitionend", onEnd);
        const back = () => (front === 0 ? 1 : 0);
        const view: CardView = {
            shown: () => showing,
            stage: async (url) => {
                const token = ++stages;
                await settled;
                const flipped = flips;
                const slot = shots[back()];
                const held = slot.querySelector("img");
                if (staged === url && held) {
                    await held.decode();
                    if (token !== stages || flipped !== flips) throw new Error("superseded");
                    return;
                }
                // An image of its own: an image whose address changes can settle its decode on the one it held before.
                const img = new Image();
                img.className = "rv-img";
                img.alt = "";
                img.draggable = false;
                img.src = url;
                await img.decode();
                if (token !== stages || flipped !== flips) throw new Error("superseded");
                slot.replaceChildren(img);
                staged = url;
            },
            flip: () => {
                if (staged == null) return;
                const top = shots[back()];
                const under = front >= 0 ? shots[front] : null;
                top.classList.add("on");
                if (under) {
                    under.classList.remove("on");
                    under.classList.add("under");
                }
                front = back();
                flips++;
                showing = staged;
                staged = null;
                root.dataset.frame = showing;
                setShown(true);
                onShownRef.current?.(showing);
                settled = new Promise((done) => {
                    settle = () => {
                        settle = null;
                        clearTimeout(fadeTimer);
                        under?.classList.remove("under");
                        done();
                    };
                    const over = () => {
                        if (Number(getComputedStyle(top).opacity) >= 1) settle?.();
                        else fadeTimer = setTimeout(over, 100);
                    };
                    fadeTimer = setTimeout(over, FADE_MS + 250);
                });
            },
        };
        viewRef.current = view;
        const leave = joinCards(view);
        return () => {
            leave();
            viewRef.current = null;
            root.removeEventListener("transitionend", onEnd);
            clearTimeout(fadeTimer);
        };
    }, []);

    useEffect(() => {
        const view = viewRef.current;
        if (!view) return;
        offerFrame(view, frameUrl(realm, frame), frameUrl(realm, frame + 1));
    }, [realm, frame]);

    return (
        <div className="rv" aria-hidden ref={rootRef}>
            {!shown && <SkFill />}
            <div className="rv3-shot" />
            <div className="rv3-shot" />
        </div>
    );
}
