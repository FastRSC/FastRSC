import {
    autoUpdate,
    flip,
    FloatingPortal,
    hide,
    offset,
    type OpenChangeReason,
    type Placement,
    safePolygon,
    shift,
    useDismiss,
    useFloating,
    useFocus,
    useHover,
    useInteractions,
    useMergeRefs,
    useRole,
} from "@floating-ui/react";
import {
    cloneElement,
    type PointerEvent as ReactPointerEvent,
    type ReactElement,
    type ReactNode,
    type Ref,
    useCallback,
    useEffect,
    useLayoutEffect,
    useState,
    useSyncExternalStore,
} from "react";
import {createRoot} from "react-dom/client";
import "./tooltip.css";

// Long enough that the pointer passing over a row of controls opens none of their tips.
const OPEN_MS = 500;
// An interactive tip's grace, for the pointer to cross the gap into it.
const CLOSE_MS = 120;
const FLASH_MS = 1200;

const MIDDLEWARE = [offset(6), flip({padding: 8}), shift({padding: 8}), hide()];

// The tips open: one, or an interactive one and those its own content opened.
let openTips: readonly OpenTip[] = [];
/** Closes every open tip but `keep` and those holding `at`: a press or a scroll in an interactive tip keeps it. */
function closeTipsOutside(at: Element | null, keep?: OpenTip) {
    for (const t of openTips) if (t !== keep && !(at && t.el?.contains(at))) t.close();
}

/** One tip's part in the open set; `show` is its own open state's setter. */
class OpenTip {
    el: HTMLElement | null = null;
    reference: Element | null = null;
    private readonly show: (open: boolean) => void;
    constructor(show: (open: boolean) => void) {
        this.show = show;
    }
    open(reference: Element | null) {
        this.reference = reference;
        closeTipsOutside(reference, this);
        openTips = [...openTips.filter((t) => t !== this), this];
        this.show(true);
    }
    close() {
        this.forget();
        this.show(false);
    }
    forget() {
        openTips = openTips.filter((t) => t !== this);
    }
    readonly hold = (el: HTMLElement | null) => {
        this.el = el;
    };
}

/**
 * Where a tip of `reference` goes: into the tip or the modal (one marked `data-tip-root`) it is in, so it stacks over
 * them and the pointer moving into it has not left them; else the body.
 */
function tipRoot(reference: Element | null): HTMLElement | undefined {
    return reference?.closest<HTMLElement>("[data-tip-root], .ov-tip") ?? undefined;
}

const elementOf = (t: EventTarget | null) => (t instanceof Element ? t : null);

// The element pressed, while the press lasts; and the one last pressed, whose tips stay shut till the pointer leaves.
let pressed: Element | null = null;
let quiet: Element | null = null;
let watching = false;
/**
 * Shuts the tips on what makes a tip in the way: every tip on a press anywhere, a wheel or a drag, and those in what
 * scrolled on a scroll. A press, wheel or scroll in an interactive tip keeps that tip.
 */
function watchPointer() {
    if (watching) return;
    watching = true;
    const shut = (e: Event) => closeTipsOutside(elementOf(e.target));
    // A scroll moves what is in the scrolled element: its tips go, the rest stay (a chat log scrolling itself).
    const scrolled = (e: Event) => {
        const box = elementOf(e.target);
        for (const t of openTips) {
            if (!box || (box.contains(t.reference) && !t.el?.contains(box))) t.close();
        }
    };
    const capture = {capture: true, passive: true};
    window.addEventListener(
        "pointerdown",
        (e) => {
            pressed = quiet = elementOf(e.target);
            shut(e);
        },
        capture,
    );
    const up = () => (pressed = null);
    window.addEventListener("pointerup", up, capture);
    window.addEventListener("pointercancel", up, capture);
    window.addEventListener(
        "pointermove",
        (e) => {
            if (e.buttons !== 0) shut(e);
            // A release outside the window goes unseen.
            else pressed = null;
        },
        capture,
    );
    window.addEventListener("wheel", shut, capture);
    window.addEventListener("scroll", scrolled, capture);
    window.addEventListener("dragstart", shut, capture);
}

/** The pointer gone from `el`: if it was the one pressed, its tips may open again. */
function unquiet(el: Element | null) {
    if (quiet && el?.contains(quiet)) quiet = null;
}

/** Whether the pointer is pressed in `tip`, or text of it is selected: a hover leaving then keeps it open. */
function selecting(tip: HTMLElement | null): boolean {
    if (!tip) return false;
    if (pressed && tip.contains(pressed)) return true;
    const s = window.getSelection();
    return s != null && !s.isCollapsed && tip.contains(s.anchorNode);
}

/**
 * The side of `reference` away from its neighbours, so its tip covers none of the group the pointer is in: above a
 * control in a row (or a grid), beside one in a column, on the roomier side. Looks a few wrappers up for them.
 */
function awaySide(reference: Element | null): Placement {
    let el = reference;
    for (let depth = 0; el?.parentElement && depth < 3; depth++, el = el.parentElement) {
        const box = el.getBoundingClientRect();
        let row = false;
        let column = false;
        for (const other of el.parentElement.children) {
            if (other === el) continue;
            const b = other.getBoundingClientRect();
            if (b.width === 0 || b.height === 0) continue;
            const sameRow = Math.min(b.bottom, box.bottom) > Math.max(b.top, box.top);
            const sameColumn = Math.min(b.right, box.right) > Math.max(b.left, box.left);
            if (sameRow && !sameColumn) row = true;
            else if (sameColumn && !sameRow) column = true;
        }
        if (row) return "top";
        if (column) return box.left > window.innerWidth - box.right ? "left" : "right";
    }
    return "top";
}

const shown = (content: ReactNode) => content != null && content !== false && content !== "";

type Child = ReactElement<{
    ref?: Ref<Element>;
    onPointerLeave?: (e: ReactPointerEvent) => void;
}>;

export interface TooltipProps {
    /** What it says. Nothing (null, undefined, false or "") shows no tip and leaves `children` as it is. */
    content: ReactNode;
    /** The one element it describes, which must take a ref and DOM props; omitted with `anchor`. */
    children?: Child;
    /** An element rendered elsewhere (a map marker's), described in place of `children`. */
    anchor?: Element | null;
    /** The side it goes; by default the side away from the element's neighbours. It flips and shifts to stay in the window. */
    placement?: Placement;
    /** Wider, for a few lines or a small table. */
    wide?: boolean;
    /** The pointer can move into it, select its text and press what it holds; otherwise the pointer passes through it. */
    interactive?: boolean;
}

/**
 * A tip on an element: it opens on hovering it a moment, or on keyboard focus; never under a finger. A press, scroll,
 * wheel or drag anywhere closes it, as does Escape or the pointer leaving; pressed, the element shows no tip again
 * until the pointer has left it. One shows at a time, and it never takes a click from what it covers: the pointer
 * passes through it, but into an `interactive` one.
 */
export function Tooltip({content, children, anchor, placement, wide = false, interactive = false}: TooltipProps) {
    const has = shown(content);
    const [open, setOpen] = useState(false);
    const [side, setSide] = useState<Placement>("top");
    const [self] = useState(() => new OpenTip(setOpen));

    const onOpenChange = (next: boolean, _event?: Event, reason?: OpenChangeReason) => {
        if (next) {
            const reference = elements.domReference;
            if (!has || pressed || (quiet && reference?.contains(quiet))) return;
            if (!placement) setSide(awaySide(reference));
            self.open(reference);
        } else if (!(interactive && (reason === "hover" || reason === "safe-polygon") && selecting(self.el))) {
            self.close();
        }
    };
    useEffect(() => {
        if (has) watchPointer();
    }, [has]);
    useEffect(() => () => self.forget(), [self]);

    const {refs, floatingStyles, context, middlewareData, elements} = useFloating({
        open: open && has,
        onOpenChange,
        placement: placement ?? side,
        strategy: "fixed",
        // Placed by left and top, not a transform, so a tip opened from inside it is placed against the window.
        transform: false,
        middleware: MIDDLEWARE,
        whileElementsMounted: autoUpdate,
        ...(anchor !== undefined ? {elements: {reference: anchor}} : {}),
    });
    const {getReferenceProps, getFloatingProps} = useInteractions([
        // An anchor is entered before it is handed over: its first move opens it.
        useHover(context, {
            enabled: has,
            mouseOnly: true,
            move: anchor !== undefined,
            delay: {open: OPEN_MS, close: interactive ? CLOSE_MS : 0},
            ...(interactive ? {handleClose: safePolygon()} : {}),
        }),
        useFocus(context, {enabled: has}),
        useDismiss(context),
        useRole(context, {role: "tooltip"}),
    ]);

    const onPointerLeave = (e: ReactPointerEvent) => {
        children?.props.onPointerLeave?.(e);
        unquiet(e.currentTarget);
    };
    useEffect(() => {
        if (anchor == null || !has) return;
        const leave = () => unquiet(anchor);
        anchor.addEventListener("pointerleave", leave);
        return () => anchor.removeEventListener("pointerleave", leave);
    }, [anchor, has]);

    const childRef = children?.props.ref;
    // eslint-disable-next-line @typescript-eslint/unbound-method -- floating-ui's setter, a bound callback ref
    const referenceRef = useMergeRefs([refs.setReference, childRef]);
    const floatingMerged = useCallback(
        (el: HTMLDivElement | null) => {
            refs.setFloating(el);
            self.hold(el);
        },
        [refs, self],
    );

    const hidden = middlewareData.hide?.referenceHidden === true;
    return (
        <>
            {children &&
                // eslint-disable-next-line @eslint-react/no-clone-element -- the tip's one child wears the reference's props and ref, as it wore its title
                cloneElement(children, getReferenceProps({...children.props, ref: referenceRef, onPointerLeave}))}
            {open && has && (
                <FloatingPortal root={tipRoot(elements.domReference)}>
                    <div
                        ref={floatingMerged}
                        // Focusable, so a click in it keeps the focus that opened it from closing it.
                        tabIndex={-1}
                        className={"ov-tip" + (wide ? " wide" : "") + (interactive ? " interactive" : "")}
                        style={hidden ? {...floatingStyles, visibility: "hidden"} : floatingStyles}
                        {...getFloatingProps()}
                    >
                        {content}
                    </div>
                </FloatingPortal>
            )}
        </>
    );
}

/**
 * The tips of the elements under `root` that the DOM builds rather than React (a nameplate): an element's `data-tip`
 * is its tip, shown as a {@link Tooltip}'s and kept up to date while it shows.
 */
export function DataTips({root}: {root: HTMLElement | null}) {
    // Numbered, so each element's tip starts afresh.
    const [at, setAt] = useState<{el: HTMLElement; n: number} | null>(null);
    const [text, setText] = useState("");
    useEffect(() => {
        if (!root) return;
        const over = (e: PointerEvent) => {
            const el = e.target instanceof Element ? e.target.closest<HTMLElement>("[data-tip]") : null;
            if (!el || !root.contains(el)) return;
            setAt((was) => (was?.el === el ? was : {el, n: (was?.n ?? 0) + 1}));
            setText(el.dataset.tip ?? "");
        };
        root.addEventListener("pointerover", over);
        return () => root.removeEventListener("pointerover", over);
    }, [root]);
    const el = at?.el ?? null;
    useEffect(() => {
        if (!el) return;
        const seen = new MutationObserver(() => setText(el.dataset.tip ?? ""));
        seen.observe(el, {attributes: true, attributeFilter: ["data-tip"]});
        return () => seen.disconnect();
    }, [el]);
    return at && <Tooltip key={at.n} anchor={at.el} content={text} />;
}

interface Flash {
    id: number;
    at: Element;
    message: string;
}

let flashes: readonly Flash[] = [];
let flashId = 0;
const flashListeners = new Set<() => void>();
function publishFlashes(next: readonly Flash[]) {
    flashes = next;
    for (const l of flashListeners) l();
}
const subscribeFlashes = (l: () => void) => {
    flashListeners.add(l);
    return () => {
        flashListeners.delete(l);
    };
};

function FlashLayer() {
    const all = useSyncExternalStore(subscribeFlashes, () => flashes);
    return all.map((f) => <FlashTip key={f.id} flash={f} />);
}

// Over the text clicked where the element is wider than its text, as a value in a wide column.
function textBox(at: Element): DOMRect {
    const range = document.createRange();
    range.selectNodeContents(at);
    const text = range.getBoundingClientRect();
    const box = at.getBoundingClientRect();
    return text.width > 0 && text.width < box.width ? text : box;
}

function FlashTip({flash}: {flash: Flash}) {
    const [floating, setFloating] = useState<HTMLElement | null>(null);
    const {refs, floatingStyles} = useFloating({
        open: true,
        placement: "top",
        strategy: "fixed",
        middleware: MIDDLEWARE,
        whileElementsMounted: autoUpdate,
        elements: {floating},
    });
    useLayoutEffect(() => {
        refs.setPositionReference({getBoundingClientRect: () => textBox(flash.at), contextElement: flash.at});
    }, [refs, flash.at]);
    return (
        <FloatingPortal root={tipRoot(flash.at)}>
            <div ref={setFloating} className="ov-tip flash" role="status" style={floatingStyles}>
                {flash.message}
            </div>
        </FloatingPortal>
    );
}

let flashRootMounted = false;

/**
 * Shows `message` in a tip just above `at` for a moment: the confirmation of a click on it, where the eye already is.
 * It closes the tip open, if any.
 */
export function flashAt(at: Element, message = "Copied"): void {
    if (!flashRootMounted) {
        flashRootMounted = true;
        const host = document.createElement("div");
        host.hidden = true;
        document.body.appendChild(host);
        createRoot(host).render(<FlashLayer />);
    }
    closeTipsOutside(at);
    const id = ++flashId;
    publishFlashes([...flashes.filter((f) => f.at !== at), {id, at, message}]);
    window.setTimeout(() => publishFlashes(flashes.filter((f) => f.id !== id)), FLASH_MS);
}
