import {ApiError, type Realm, sendInvite} from "./api";
import {useSite} from "./boot";
import {HEADLINE, INVITE, LOG_IN_WITH, NO_PUBLIC_ADDRESS} from "./content";
import {PageIcon} from "./icons";
import {lazy, Suspense, useRef, useState} from "react";
import RealmView3d from "./RealmView3d";
import {useOnScreen, useRealmShot} from "./realmWarm";
import {Sk, SkFill} from "./Skeleton";

const RealmView = lazy(() => import("./RealmView"));

/** What a provider's sign-in came back with, as the website names it (`?login=`), but `ok`. */
const OUTCOMES: Record<string, string> = {
    address: NO_PUBLIC_ADDRESS,
    denied: "Not allowed",
    expired: "Expired, try again",
    failed: "Failed, try again",
    refused: "Refused",
    unavailable: "Unavailable",
};

/**
 * A first sign-in's invite code, while sign-up needs one (`?login=invite`): the website holds who the provider proved
 * and makes the user with the right code, then sends the page on.
 */
function InviteCode() {
    const [code, setCode] = useState("");
    const [busy, setBusy] = useState(false);
    const [why, setWhy] = useState<string | null>(null);
    return (
        <form
            className="ch-new lg-invite"
            onSubmit={(e) => {
                e.preventDefault();
                if (busy || code.trim() === "") return;
                setBusy(true);
                setWhy(null);
                sendInvite(code.trim()).then(
                    (r) => location.assign(r.to),
                    (e: unknown) => {
                        setBusy(false);
                        setWhy(
                            e instanceof ApiError && e.code === "invite"
                                ? INVITE.wrong
                                : e instanceof ApiError && e.code === "address"
                                  ? NO_PUBLIC_ADDRESS
                                  : OUTCOMES.failed,
                        );
                    },
                );
            }}
        >
            <div className="ch-new-row">
                <label className="field">
                    <input
                        value={code}
                        placeholder={INVITE.field}
                        aria-label={INVITE.field}
                        aria-describedby="invite-why"
                        aria-invalid={why != null}
                        spellCheck={false}
                        autoComplete="off"
                        autoFocus
                        onChange={(e) => {
                            setCode(e.target.value);
                            setWhy(null);
                        }}
                    />
                </label>
                <button type="submit" className="btn primary" disabled={busy || code.trim() === ""}>
                    {INVITE.submit}
                </button>
            </div>
            <div className="ch-new-why" id="invite-why" aria-live="polite">
                {why}
            </div>
        </form>
    );
}

/**
 * Signing in: each provider the website offers (Discord), back to `back` after; a first sign-in's invite code. Over the
 * first realm's live view, its crowd in 3D as on the home page, its map in 2D while it has no 3D card.
 */
export function Login({realms, back}: {realms: Realm[]; back: string}) {
    const site = useSite();
    const outcome = new URLSearchParams(location.search).get("login");
    const realm = realms.at(0);
    const windowRef = useRef<HTMLElement>(null);
    const shot = useRealmShot(realm?.key ?? "", useOnScreen(windowRef));
    return (
        <main className="lg-page">
            <section className="card lg-window" ref={windowRef}>
                {realm && shot?.frame != null && <RealmView3d realm={realm.key} frame={shot.frame} />}
                {realm && shot?.frame == null && (
                    <Suspense
                        fallback={
                            <div className="rv">
                                <SkFill />
                            </div>
                        }
                    >
                        <RealmView root={realm.root} shot={shot} />
                    </Suspense>
                )}
                <div className="card surface lg-card">
                    <h1 className="hm-headline">
                        {HEADLINE.name} <span>· {HEADLINE.tagline}</span>
                    </h1>
                    {outcome && Object.hasOwn(OUTCOMES, outcome) && (
                        <div className="lg-outcome">{OUTCOMES[outcome]}</div>
                    )}
                    {outcome === "invite" && <InviteCode />}
                    {outcome !== "invite" &&
                        (site?.providers ?? []).map((p) => (
                            <a
                                key={p.id}
                                className={"btn lg " + (p.id === "discord" ? "discord-btn" : "")}
                                href={`${p.start}?return=${encodeURIComponent(back)}`}
                            >
                                <PageIcon name={p.id === "discord" ? "discord" : "key"} />
                                {LOG_IN_WITH(p.name)}
                            </a>
                        ))}
                    {outcome !== "invite" && site == null && <Sk className="sk-btn" w="100%" h={40} />}
                    {outcome !== "invite" && site?.providers.length === 0 && <div className="muted">—</div>}
                </div>
            </section>
        </main>
    );
}
