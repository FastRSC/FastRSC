import {
    autoUpdate,
    flip,
    FloatingFocusManager,
    FloatingPortal,
    offset,
    shift,
    useClick,
    useDismiss,
    useFloating,
    useInteractions,
    useRole,
} from "@floating-ui/react";
import {type SubmitEvent, useState} from "react";
import type {Auth} from "./useAuth";

export function LockButton({auth}: {auth: Auth}) {
    const [open, setOpen] = useState(false);
    const [pw, setPw] = useState("");
    const [err, setErr] = useState(false);
    const [busy, setBusy] = useState(false);
    const [reference, setReference] = useState<HTMLElement | null>(null);
    const [floating, setFloating] = useState<HTMLElement | null>(null);
    const {floatingStyles, context} = useFloating({
        open,
        elements: {reference, floating},
        onOpenChange: setOpen,
        placement: "bottom-end",
        middleware: [offset(4), flip({padding: 8}), shift({padding: 8})],
        whileElementsMounted: autoUpdate,
    });
    const {getReferenceProps, getFloatingProps} = useInteractions([
        useClick(context),
        useDismiss(context),
        useRole(context, {role: "dialog"}),
    ]);

    if (!auth.authEnabled) {
        return null;
    }

    if (auth.authed) {
        return (
            <button type="button" className="lock-btn unlocked" onClick={() => void auth.logout()}>
                🔓 unlocked
            </button>
        );
    }

    const submit = async (e: SubmitEvent) => {
        e.preventDefault();
        setBusy(true);
        setErr(false);
        try {
            const ok = await auth.login(pw);
            if (ok) {
                setOpen(false);
                setPw("");
            } else {
                setErr(true);
            }
        } catch {
            setErr(true);
        } finally {
            setBusy(false);
        }
    };

    return (
        <div className="lock-wrap">
            <button ref={setReference} type="button" className="lock-btn locked" {...getReferenceProps()}>
                🔒 locked
            </button>
            {open && (
                <FloatingPortal>
                    <FloatingFocusManager context={context} modal={false}>
                        <form
                            ref={setFloating}
                            className="lock-form"
                            style={floatingStyles}
                            {...getFloatingProps({onSubmit: (e) => void submit(e)})}
                        >
                            <input
                                type="password"
                                placeholder="password"
                                value={pw}
                                onChange={(e) => {
                                    setPw(e.target.value);
                                    setErr(false);
                                }}
                            />
                            <button type="submit" disabled={busy || pw.length === 0}>
                                unlock
                            </button>
                            {err && <span className="lock-err">wrong password</span>}
                        </form>
                    </FloatingFocusManager>
                </FloatingPortal>
            )}
        </div>
    );
}
