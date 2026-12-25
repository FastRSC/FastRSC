import {memo, useMemo, useState} from "react";
import {Tooltip} from "@rsc-map-renderer/world3d/ui/Tooltip.tsx";
import type {Me, Realm} from "../api";
import {PageIcon} from "../icons";
import {sortClick, type Sort} from "../logic";
import {num} from "../numbers";
import {Popdown} from "../../ui/Popdown";
import {RealmSwitch} from "../RealmSwitch";
import {follow, navigate} from "../router";
import {Sk} from "../Skeleton";
import {PhoneSort, SortHead} from "../SortHead";
import {isViewAsTab} from "../../viewAs";
import {AssignForm, RunButtons, UpdateButton} from "./Actions";
import {
    BOT_COLUMNS,
    BOTS_FIRST,
    STATE_LABEL,
    botHref,
    botRows,
    botWorlds,
    botsHref,
    fileOf,
    filterBots,
    labHref,
    memoryHref,
    reasonShown,
    shownRealm,
    stateCounts,
    statusShown,
    type BotSort,
    type StateFilter,
} from "./logic";
import {lineText, type NoteStatus, type Templates} from "./notes.ts";
import {StatusFirst} from "./NoteViews";
import {StatePill} from "./StatePill";
import {liveKey, useHosted, useHostedLive} from "./useHosted";
import "./bots.css";
import {Empty} from "../../ui/Empty";
import {Select} from "../../ui/Select";
import {PageHead} from "../../ui/PageHead";
import {SearchField} from "../../ui/SearchField";

const STATES: StateFilter[] = ["running", "faulted", "starting", "stopped", "none"];

/**
 * The user's characters of a realm with their hosted bots: the realm's switch as the hiscores', a search, filters by
 * world and state, the columns sorting; each row its bot's page, Start or Stop, Update where it runs an older version
 * than its owner saved, and Assign, which opens its form over the page under its button. `realm` the address's, else the first with a
 * bot.
 */
export const Bots = memo(function Bots({
    me,
    realms,
    realm: asked,
}: {
    me: Me;
    realms: readonly Realm[];
    realm: string | null;
}) {
    const hosted = useHosted();
    const readOnly = isViewAsTab();
    const [q, setQ] = useState("");
    const [world, setWorld] = useState<number | null>(null);
    const [state, setState] = useState<StateFilter>("");
    const [sort, setSort] = useState<Sort<BotSort>>(BOTS_FIRST);
    const [assigning, setAssigning] = useState<string | null>(null);
    const all = useMemo(
        () => (hosted.bots ? botRows(me.user.accounts, hosted.bots) : null),
        [me.user.accounts, hosted.bots],
    );
    const realm = shownRealm(realms, asked, hosted.bots);
    useHostedLive(hosted, realm);
    const shown = realms.find((r) => r.key === realm) ?? null;
    const here = useMemo(() => all?.filter((r) => r.realm === realm) ?? null, [all, realm]);
    const shownStatuses = useMemo(() => {
        const m = new Map<string, {status: NoteStatus; templates: Templates | null}>();
        for (const r of here ?? []) {
            const s = statusShown(r.bot, hosted.statuses.get(liveKey(r.realm, r.name)));
            if (s) m.set(r.key, s);
        }
        return m;
    }, [here, hosted.statuses]);
    const list = useMemo(() => {
        if (!here) return null;
        const texts = new Map<string, string>();
        for (const [k, s] of shownStatuses) {
            const first = s.status.lines.at(0);
            if (first) texts.set(k, lineText(first, s.templates));
        }
        return filterBots(here, {q, realm: "", world, state, statuses: texts}, sort);
    }, [here, q, world, state, sort, shownStatuses]);
    const worlds = useMemo(() => (here ? botWorlds(here, "") : []), [here]);
    const counts = useMemo(() => (here ? stateCounts(here) : null), [here]);
    const files = hosted.scripts?.files ?? null;
    return (
        <main className="st-page bt-page">
            <PageHead
                icon="bot"
                title="Bots"
                of={
                    realms.length > 1 && (
                        <RealmSwitch
                            realms={realms}
                            shown={realm}
                            href={botsHref}
                            onPick={(r) => {
                                setWorld(null);
                                setAssigning(null);
                                navigate(botsHref(r));
                            }}
                        />
                    )
                }
            >
                {realm && (
                    <a className="btn" href={memoryHref(realm, null)} onClick={follow}>
                        <PageIcon name="layers" size={14} />
                        Memory
                    </a>
                )}
                <a className="btn" href="/lab/bots">
                    <PageIcon name="code" size={14} />
                    Lab
                </a>
            </PageHead>
            <section className="card st-card bt-card">
                <div className="st-tools">
                    <SearchField
                        className="st-find bt-find"
                        label="Name or script"
                        value={q}
                        onChange={(e) => setQ(e.target.value)}
                    />
                    <Select
                        className="bt-filter"
                        label="World"
                        value={world ?? ""}
                        onChange={(v) => setWorld(v === "" ? null : Number(v))}
                    >
                        <option value="">All worlds</option>
                        {worlds.map((w) => (
                            <option key={w} value={w}>
                                World {w}
                            </option>
                        ))}
                    </Select>
                    <Select
                        className="bt-filter"
                        label="State"
                        value={state}
                        onChange={(v) => setState(v as StateFilter)}
                    >
                        <option value="">All states</option>
                        {STATES.map((s) => (
                            <option key={s} value={s}>
                                {STATE_LABEL[s === "" ? "none" : s]}
                                {counts ? ` (${num(counts[s === "" ? "none" : s])})` : ""}
                            </option>
                        ))}
                    </Select>
                    <PhoneSort columns={BOT_COLUMNS} sort={sort} onSort={setSort} />
                </div>
                <SortHead
                    className="st-thead bt-list"
                    columns={BOT_COLUMNS}
                    sort={sort}
                    rest={1}
                    onSort={(c) => setSort((x) => sortClick(x, c.key, c.desc ?? false))}
                />
                <div className="bt-rows">
                    {list == null &&
                        Array.from({length: 10}, (_, i) => (
                            <div key={i} className="st-row bt-list" aria-hidden>
                                <Sk w={80 + ((i * 37) % 60)} />
                                <span className="r">
                                    <Sk w={24} />
                                </span>
                                <Sk w={100 + ((i * 53) % 80)} />
                                <Sk w={64} />
                                <Sk w={90 + ((i * 29) % 70)} />
                                <span />
                            </div>
                        ))}
                    {list?.map((r) => {
                        const b = r.bot;
                        const file = b ? fileOf(files ?? undefined, b.entry) : null;
                        const open = assigning === r.key;
                        const why = reasonShown(b);
                        return (
                            <div key={r.key} className={"bt-item" + (open ? " open" : "")}>
                                <div className={"st-row bt-list" + (b ? "" : " none")}>
                                    <a className="bt-open" href={botHref(r.realm, r.name)} onClick={follow}>
                                        <span className="bt-name">{r.name}</span>
                                        <span className="num r">{b ? b.world : ""}</span>
                                        <span className="bt-entry-cell">
                                            {b ? (
                                                <>
                                                    <span className="bt-path">{b.entry}</span>
                                                    {file?.stuck && (
                                                        <Tooltip content={file.stuck}>
                                                            <span className="tag warn">Stuck</span>
                                                        </Tooltip>
                                                    )}
                                                </>
                                            ) : (
                                                <span className="muted">—</span>
                                            )}
                                        </span>
                                        <span className="bt-state-cell">
                                            <StatePill row={r} />
                                            {why !== "" && <span className="bt-reason muted">{why}</span>}
                                        </span>
                                        <span className="bt-status-cell">
                                            <StatusFirst
                                                status={shownStatuses.get(r.key)?.status ?? null}
                                                templates={shownStatuses.get(r.key)?.templates ?? null}
                                            />
                                        </span>
                                    </a>
                                    <span className="bt-acts">
                                        {!readOnly && b?.behind && (
                                            <UpdateButton
                                                bot={b}
                                                compact
                                                onBot={(x) => hosted.patch(x.realm, x.character, x)}
                                            />
                                        )}
                                        {!readOnly && (
                                            <Popdown
                                                open={open && shown != null}
                                                onOpen={(o) => setAssigning(o ? r.key : null)}
                                                label="Assign"
                                                buttonLabel={b ? `Assign ${r.name}` : undefined}
                                                className={"sm" + (b ? " ghost icon" : "")}
                                                trigger={b ? <PageIcon name="code" size={14} /> : "Assign"}
                                            >
                                                {shown && (
                                                    <AssignForm
                                                        realm={shown}
                                                        name={r.name}
                                                        files={files}
                                                        initialEntry={b?.entry ?? null}
                                                        initialWorld={b?.world ?? r.online ?? null}
                                                        onDone={(x) => {
                                                            hosted.patch(x.realm, x.character, x);
                                                            setAssigning(null);
                                                        }}
                                                    />
                                                )}
                                                {b && (
                                                    <a className="bt-link bt-lab" href={labHref(b.entry)}>
                                                        <PageIcon name="external" size={12} />
                                                        Open in lab
                                                    </a>
                                                )}
                                            </Popdown>
                                        )}
                                        {!readOnly && b && (
                                            <RunButtons
                                                bot={b}
                                                compact
                                                onBot={(x) => hosted.patch(x.realm, x.character, x)}
                                            />
                                        )}
                                    </span>
                                </div>
                            </div>
                        );
                    })}
                    {list?.length === 0 && <Empty />}
                </div>
                {list && here && (
                    <div className="ch-foot num">
                        {num(list.length)} / {num(here.length)}
                    </div>
                )}
            </section>
        </main>
    );
});
