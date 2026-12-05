import {useCallback, useEffect, useRef} from "react";
import "./pageLock.css";
import {viewportHeight} from "../viewportHeight";

const NO_ZOOM = "width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no, viewport-fit=cover";

/**
 * Holds the page still for a map rooted at `root`: the viewport is not user-scalable, Safari's pinch gestures over
 * the root are cancelled (they ignore `user-scalable=no`), and `html` gets `map-page`, under which the page neither
 * scrolls nor zooms. The maps read the touches beneath, so their own pinch zoom is untouched. `--vh-px` on `html` is
 * the visible height in pixels, kept up as the browser's toolbars come and go, for whatever must size to the screen
 * rather than to the map's root. Returns what undoes it all, the viewport's previous content restored.
 */
export function lockPageZoom(root: HTMLElement): () => void {
    let meta = document.querySelector<HTMLMetaElement>('meta[name="viewport"]');
    const added = !meta;
    if (!meta) {
        meta = document.createElement("meta");
        meta.name = "viewport";
        document.head.appendChild(meta);
    }
    const previous = meta.content;
    meta.content = NO_ZOOM;
    document.documentElement.classList.add("map-page");
    const ac = new AbortController();
    for (const type of ["gesturestart", "gesturechange", "gestureend"]) {
        root.addEventListener(type, (e) => e.preventDefault(), {passive: false, signal: ac.signal});
    }
    const html = document.documentElement;
    const setVh = () => html.style.setProperty("--vh-px", `${Math.round(viewportHeight())}px`);
    setVh();
    window.visualViewport?.addEventListener("resize", setVh, {signal: ac.signal});
    window.addEventListener("resize", setVh, {signal: ac.signal});
    const m = meta;
    return () => {
        ac.abort();
        html.classList.remove("map-page");
        html.style.removeProperty("--vh-px");
        if (added) m.remove();
        else m.content = previous;
    };
}

/**
 * {@link lockPageZoom} on the element the returned ref callback is given, for as long as it is mounted: hand it to
 * the map's root as `ref`, which may mount after the component does.
 */
export function usePageLock(): (root: HTMLElement | null) => void {
    const undoRef = useRef<(() => void) | null>(null);
    useEffect(
        () => () => {
            undoRef.current?.();
            undoRef.current = null;
        },
        [],
    );
    return useCallback((root: HTMLElement | null) => {
        undoRef.current?.();
        undoRef.current = root ? lockPageZoom(root) : null;
    }, []);
}
