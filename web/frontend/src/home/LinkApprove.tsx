import {Fragment, useRef, useState, type ClipboardEvent, type KeyboardEvent} from "react";
import {ApiError, denyCode, linkCode} from "./api";
import {codeChars, requestedAgo} from "./logic";

const LENGTH = 8;

/**
 * A launcher's or runner's sign-in approved (docs/launcher.md §4.3): the user types the code it shows them, which no
 * address carries, into eight boxes, sees the address that asked and how long ago, by the server's word, and approves
 * or refuses it; the launcher or runner, polling, gets its session or stops.
 */
export function LinkApprove() {
    const [chars, setChars] = useState<string[]>(() => Array<string>(LENGTH).fill(""));
    const [pending, setPending] = useState<{ip: string; ageSeconds: number} | null>(null);
    const [done, setDone] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const [wrong, setWrong] = useState(false);
    const [shake, setShake] = useState(false);
    const boxesRef = useRef<(HTMLInputElement | null)[]>([]);
    const code = chars.join("");
    const full = chars.every((c) => c !== "");
    const focus = (i: number) => {
        const box = boxesRef.current[Math.max(0, Math.min(LENGTH - 1, i))];
        box?.focus();
        box?.select();
    };
    // Characters from box `at` on, as far as they reach; the focus on the box after the last.
    const fill = (at: number, typed: string[]) => {
        if (typed.length === 0) return;
        setWrong(false);
        setChars((was) => {
            const next = [...was];
            typed.slice(0, LENGTH - at).forEach((c, k) => (next[at + k] = c));
            return next;
        });
        focus(at + typed.length);
    };
    const clear = (i: number) => {
        setWrong(false);
        setChars((was) => was.map((c, k) => (k === i ? "" : c)));
    };
    const onKeyDown = (i: number, e: KeyboardEvent<HTMLInputElement>) => {
        if (e.key === "Backspace") {
            e.preventDefault();
            if (chars[i] !== "") {
                clear(i);
            } else if (i > 0) {
                clear(i - 1);
                focus(i - 1);
            }
        } else if (e.key === "ArrowLeft") {
            e.preventDefault();
            focus(i - 1);
        } else if (e.key === "ArrowRight") {
            e.preventDefault();
            focus(i + 1);
        }
    };
    const onPaste = (i: number, e: ClipboardEvent<HTMLInputElement>) => {
        e.preventDefault();
        const typed = codeChars(e.clipboardData.getData("text"));
        fill(typed.length >= LENGTH ? 0 : i, typed);
    };
    const failed = (e: unknown) => {
        setBusy(false);
        setDone(e instanceof ApiError ? e.message : "Something went wrong.");
    };
    let body;
    if (done != null) {
        body = <p>{done}</p>;
    } else if (pending == null) {
        body = (
            <form
                className="lk-form"
                onSubmit={(e) => {
                    e.preventDefault();
                    if (!full || busy) return;
                    setBusy(true);
                    linkCode(code, false).then(
                        (r) => {
                            setBusy(false);
                            setPending({ip: r.ip, ageSeconds: r.ageSeconds});
                        },
                        () => {
                            setBusy(false);
                            setWrong(true);
                            setShake(true);
                            focus(LENGTH - 1);
                        },
                    );
                }}
            >
                <h1 className="card-title">Sign in to FastRSC</h1>
                <p className="lk-lead">Enter the code shown in the launcher.</p>
                <div
                    className={shake ? "lk-code shake" : "lk-code"}
                    role="group"
                    aria-label="Code"
                    aria-describedby={wrong ? "lk-error" : undefined}
                    onAnimationEnd={() => setShake(false)}
                >
                    {chars.map((c, i) => (
                        <Fragment key={i}>
                            {i === LENGTH / 2 && (
                                <span className="lk-dash" aria-hidden="true">
                                    –
                                </span>
                            )}
                            <input
                                ref={(el) => {
                                    boxesRef.current[i] = el;
                                }}
                                className="lk-box"
                                value={c}
                                aria-label={String(i + 1)}
                                aria-invalid={wrong}
                                autoComplete="one-time-code"
                                inputMode="text"
                                autoCapitalize="characters"
                                autoCorrect="off"
                                spellCheck={false}
                                autoFocus={i === 0}
                                onFocus={(e) => e.target.select()}
                                onKeyDown={(e) => onKeyDown(i, e)}
                                onPaste={(e) => onPaste(i, e)}
                                onChange={(e) => {
                                    const typed = codeChars(e.target.value);
                                    if (typed.length === 0) clear(i);
                                    else fill(typed.length >= LENGTH ? 0 : i, typed);
                                }}
                            />
                        </Fragment>
                    ))}
                </div>
                <p id="lk-error" className="lk-error" role="alert">
                    {wrong ? "That code didn't work." : ""}
                </p>
                <button type="submit" className="btn primary lk-continue" disabled={!full || busy}>
                    Continue
                </button>
            </form>
        );
    } else {
        body = (
            <>
                <h1 className="card-title">Sign in to FastRSC?</h1>
                <p>
                    {pending.ip} requested access {requestedAgo(pending.ageSeconds)}
                </p>
                <p>Only approve this request if you initiated it.</p>
                <div className="la-actions">
                    <button
                        type="button"
                        className="btn primary"
                        disabled={busy}
                        onClick={() => {
                            setBusy(true);
                            linkCode(code, true).then(() => setDone("Signed in. You can close this tab."), failed);
                        }}
                    >
                        Approve
                    </button>
                    <button
                        type="button"
                        className="btn"
                        disabled={busy}
                        onClick={() => {
                            setBusy(true);
                            denyCode(code).then(() => setDone("Cancelled."), failed);
                        }}
                    >
                        Cancel
                    </button>
                </div>
            </>
        );
    }
    return (
        <main className="ac-page la-page">
            <section className="card la-card lk-card">{body}</section>
        </main>
    );
}
