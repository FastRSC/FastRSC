import type {ReactNode, RefObject} from "react";
import {Popover} from "@base-ui/react/popover";
import "./popup.css";

/**
 * A panel over the page under its button, as a picker's list (Picker.tsx): its first field focused on opening; Escape,
 * a click outside it or `onOpen(false)` closing it, the button focused again. `trigger` is the button's face.
 */
export function Popdown({
    open,
    onOpen,
    trigger,
    label,
    buttonLabel,
    className,
    align = "end",
    children,
}: {
    open: boolean;
    onOpen: (open: boolean) => void;
    trigger: ReactNode;
    /** The panel's name. */
    label: string;
    /** The button's name, where its face has none. */
    buttonLabel?: string;
    /** The button's classes beside `btn`. */
    className?: string;
    align?: "start" | "center" | "end";
    children: ReactNode;
}) {
    return (
        <Popover.Root open={open} onOpenChange={onOpen}>
            <Popover.Trigger className={"btn" + (className ? ` ${className}` : "")} aria-label={buttonLabel}>
                {trigger}
            </Popover.Trigger>
            <Popover.Portal className="ov">
                <Popover.Positioner className="pop-at" align={align} sideOffset={4} collisionPadding={8}>
                    <Popover.Popup className="panel surface pop pd-pop" aria-label={label}>
                        {children}
                    </Popover.Popup>
                </Popover.Positioner>
            </Popover.Portal>
        </Popover.Root>
    );
}

/**
 * A panel as Popdown's, under an element that is not its button (`anchor`): open while `open`; Escape or a click
 * outside it asks `onOpen(false)`.
 */
export function PopAt({
    open,
    onOpen,
    anchor,
    label,
    className,
    align = "end",
    children,
}: {
    open: boolean;
    onOpen: (open: boolean) => void;
    anchor: RefObject<HTMLElement | null>;
    label: string;
    /** The panel's classes beside its own. */
    className?: string;
    align?: "start" | "center" | "end";
    children: ReactNode;
}) {
    return (
        <Popover.Root open={open} onOpenChange={onOpen}>
            <Popover.Portal className="ov">
                <Popover.Positioner
                    className="pop-at"
                    anchor={anchor}
                    align={align}
                    sideOffset={4}
                    collisionPadding={8}
                >
                    <Popover.Popup
                        className={"panel surface pop" + (className ? ` ${className}` : "")}
                        aria-label={label}
                    >
                        {children}
                    </Popover.Popup>
                </Popover.Positioner>
            </Popover.Portal>
        </Popover.Root>
    );
}
