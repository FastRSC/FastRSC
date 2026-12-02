import {useEffect, useRef, useState} from "react";

/** The screens livemap.css lays out as a phone: narrow, or short under a finger. */
export const PHONE_MEDIA = "(max-width: 760px), (pointer: coarse) and (max-height: 500px)";

/**
 * The button that slides the page's `#sidebar` in over the map on a phone, where livemap.css hides it off screen; on
 * a wider screen the button is hidden and the sidebar keeps its column. It belongs in `#app`, and marks it
 * `sidebar-open` while open; a tap outside the sidebar or Escape closes it.
 */
export function SidebarToggle() {
    const [open, setOpen] = useState(false);
    const ref = useRef<HTMLButtonElement>(null);
    useEffect(() => {
        const app = ref.current?.closest("#app");
        if (!app) return;
        app.classList.toggle("sidebar-open", open);
        if (!open) return;
        const close = (e: Event) => {
            if (
                e instanceof KeyboardEvent
                    ? e.key === "Escape"
                    : !(e.target as Element).closest("#sidebar, .sidebar-toggle")
            ) {
                setOpen(false);
            }
        };
        // Over the map the tap lands on livemap.css's shade, so nothing under it acts on it.
        document.addEventListener("pointerdown", close, true);
        document.addEventListener("keydown", close);
        return () => {
            app.classList.remove("sidebar-open");
            document.removeEventListener("pointerdown", close, true);
            document.removeEventListener("keydown", close);
        };
    }, [open]);
    return (
        <button
            ref={ref}
            type="button"
            className="sidebar-toggle"
            aria-label={open ? "close the menu" : "open the menu"}
            aria-expanded={open}
            onClick={() => setOpen((o) => !o)}
        >
            ☰
        </button>
    );
}
