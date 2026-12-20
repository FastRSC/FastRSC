import {useEffect, useMemo, useRef, useState} from "react";
import {useItemAtlas} from "@rsc-map-renderer/livemap/ItemGrid.tsx";
import {setAssetRoot} from "@rsc-map-renderer/world3d/api.ts";
import {ItemIcon} from "@rsc-map-renderer/world3d/ItemIcon.tsx";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {ClearableInput} from "@rsc-map-renderer/world3d/ui/ClearableInput.tsx";
import {
    ApiError,
    AUCTIONS_EVERY_MS,
    fetchAuctionDelete,
    fetchAuctions,
    sendAuctionDelete,
    type AuctionDelete,
    type Me,
    type Realm,
} from "./api";
import {useSite} from "./boot";
import {useItemFacts} from "../itemFacts";
import {PageIcon} from "./icons";
import {AUCTION_COLUMNS, AUCTIONS_FIRST, each, shownListings, sortClick} from "./logic";
import {num} from "./numbers";
import {RealmSwitch} from "./RealmSwitch";
import {nameWidth, Sk, skRows} from "./Skeleton";
import {PhoneSort, SortHead} from "./SortHead";
import {usePoll} from "./useData";

const newId = () => crypto.randomUUID();

/** The page's staff delete: the listing asked for, then sent, then its world's outcome. */
interface Deleting {
    handle: string;
    what: string;
    state: "confirm" | "sending" | "done";
    outcome: AuctionDelete | null;
    error: unknown;
}

/**
 * A realm's auction house, as players see it in the game: each listing's item, amount, price for each and price, and
 * seller, read again while the page is shown; the item's name narrowing them as it is typed, a heading sorting them. A
 * realm switch only where more than one realm has the house. Staff holding `auction` delete a listing as the game's
 * "[Staff] Delete Item" does, made by a world of the realm, confirmed in place.
 */
export function Auctions({realms, realm, me}: {realms: Realm[]; realm: string | null; me: Me | null}) {
    const site = useSite();
    const houses = realms.filter((r) => site?.realms.find((s) => s.realm === r.key)?.auctionHouse === true);
    const shown = houses.find((r) => r.key === realm) ?? houses.at(0) ?? null;
    const key = shown?.key ?? "";
    const root = shown?.root ?? null;
    useEffect(() => {
        if (root != null) setAssetRoot(root, true);
    }, [root]);
    const atlas = useItemAtlas();
    const facts = useItemFacts(root);
    const data = usePoll(() => fetchAuctions(key), key === "" ? null : AUCTIONS_EVERY_MS, key);
    const [typed, setTyped] = useState("");
    const [sort, setSort] = useState(AUCTIONS_FIRST);
    const name = (item: number) => facts?.[String(item)]?.name ?? "";
    const rows = useMemo(
        () => (data ? shownListings(data.listings, (item) => facts?.[String(item)]?.name ?? "", typed, sort) : null),
        [data, facts, typed, sort],
    );
    const staff = me?.session.capabilities.includes("auction") === true;
    const [deleting, setDeleting] = useState<Deleting | null>(null);
    // A listing deleted stays shown as removed until the listings are read again.
    const [gone, setGone] = useState<{of: unknown; handles: ReadonlySet<string>}>(() => ({
        of: null,
        handles: new Set(),
    }));
    const aliveRef = useRef(true);
    useEffect(() => {
        aliveRef.current = true;
        return () => {
            aliveRef.current = false;
        };
    }, []);
    const confirm = (d: Deleting) => {
        const id = newId();
        setDeleting({...d, state: "sending"});
        void (async () => {
            let o: AuctionDelete | null = null;
            let error: unknown = null;
            for (let tries = 0; aliveRef.current; tries++) {
                try {
                    o = o == null ? await sendAuctionDelete(key, id, d.handle) : await fetchAuctionDelete(id);
                    if (o.status !== "pending") break;
                } catch (e) {
                    // A refusal answers the delete; a lost answer is asked again under the same id.
                    if (e instanceof ApiError && e.status !== 0 && e.status < 500) {
                        error = e;
                        break;
                    }
                    await new Promise((r) => setTimeout(r, Math.min(5000, 500 * 2 ** Math.min(tries, 4))));
                }
            }
            if (!aliveRef.current) return;
            setDeleting({...d, state: "done", outcome: o, error});
            if (o?.status === "applied") {
                setGone((g) => ({of: data, handles: new Set(g.of === data ? g.handles : []).add(d.handle)}));
            }
        })();
    };
    const note =
        deleting?.state === "done"
            ? deleting.error instanceof Error
                ? `${deleting.what}: ${deleting.error.message}`
                : deleting.outcome
                  ? `${deleting.what}: ${deleting.outcome.line ?? deleting.outcome.status}`
                  : ""
            : "";
    const cls = "st-row ah-list" + (staff ? " staff" : "");
    return (
        <main className="st-page ah-page">
            <div className="page-head ah-head">
                <h1>
                    <PageIcon name="gavel" /> Auction house
                </h1>
                {shown && houses.length === 1 && <span className="chip surface ah-realm">{shown.name}</span>}
                {houses.length > 1 && (
                    <RealmSwitch realms={houses} shown={key} href={(r) => `/auctions/${encodeURIComponent(r)}`} />
                )}
            </div>
            <section className="card st-card">
                <div className="st-tools">
                    <form className="field st-find ah-find" role="search" onSubmit={(e) => e.preventDefault()}>
                        <Icon name="search" />
                        <ClearableInput
                            value={typed}
                            aria-label="Item"
                            placeholder="Item"
                            maxLength={64}
                            spellCheck={false}
                            autoComplete="off"
                            onChange={(e) => setTyped(e.target.value)}
                        />
                    </form>
                    <span
                        className={"ah-note" + (deleting?.outcome?.status === "applied" ? " good" : " muted")}
                        aria-live="polite"
                    >
                        {note}
                    </span>
                    <PhoneSort columns={AUCTION_COLUMNS} sort={sort} onSort={setSort} />
                </div>
                <SortHead
                    className={"st-thead ah-list" + (staff ? " staff" : "")}
                    columns={AUCTION_COLUMNS}
                    sort={sort}
                    rest={staff ? 1 : 0}
                    onSort={(c) => setSort(sortClick(sort, c.key, c.desc ?? false))}
                />
                {rows == null &&
                    skRows(8).map((i) => (
                        <div key={i} className={cls} aria-hidden>
                            <span className="ah-item">
                                <Sk w={32} h={24} />
                                <Sk w={nameWidth(i)} />
                            </span>
                            <span className="r">
                                <Sk w={28} />
                            </span>
                            <span className="r">
                                <Sk w={48} />
                            </span>
                            <span className="r">
                                <Sk w={56} />
                            </span>
                            <span>
                                <Sk w={nameWidth(i + 3)} />
                            </span>
                            {staff && <span />}
                        </div>
                    ))}
                {rows?.map((l) => {
                    const removed = gone.of === data && gone.handles.has(l.handle);
                    const mine = deleting?.handle === l.handle ? deleting : null;
                    const what = `${name(l.item) || `Item ${l.item}`} x${num(l.amount)}`;
                    return (
                        <div key={l.handle} className={cls + (removed ? " gone" : "")}>
                            <span className="ah-item">
                                <span className="ah-icon">
                                    <ItemIcon
                                        atlas={atlas}
                                        id={l.item}
                                        name={name(l.item) || `Item ${String(l.item)}`}
                                        box={32}
                                    />
                                </span>
                                <span className="ah-name">{name(l.item)}</span>
                            </span>
                            <span className="num r">{num(l.amount)}</span>
                            <span className="num r">{num(each(l))}</span>
                            <span className="num r">{num(l.price)}</span>
                            <span className="ah-seller">{l.seller}</span>
                            {staff && (
                                <span className="r">
                                    {removed ? (
                                        <button type="button" className="btn sm ah-act" disabled>
                                            Removed
                                        </button>
                                    ) : mine?.state === "confirm" ? (
                                        <button
                                            type="button"
                                            className="btn sm danger ah-act"
                                            autoFocus
                                            onClick={() => confirm(mine)}
                                            onBlur={() => setDeleting((d) => (d === mine ? null : d))}
                                            onKeyDown={(e) => {
                                                if (e.key === "Escape") setDeleting(null);
                                            }}
                                        >
                                            Confirm
                                        </button>
                                    ) : (
                                        <button
                                            type="button"
                                            className="btn sm ah-act"
                                            disabled={mine?.state === "sending" || deleting?.state === "sending"}
                                            onClick={() =>
                                                setDeleting({
                                                    handle: l.handle,
                                                    what,
                                                    state: "confirm",
                                                    outcome: null,
                                                    error: null,
                                                })
                                            }
                                        >
                                            Delete
                                        </button>
                                    )}
                                </span>
                            )}
                        </div>
                    );
                })}
                {rows?.length === 0 && <div className="st-empty muted">—</div>}
            </section>
        </main>
    );
}
