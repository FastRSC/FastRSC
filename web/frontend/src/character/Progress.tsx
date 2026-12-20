import {type KeyboardEvent, memo, type ReactNode, useRef, useState} from "react";
import {questStageLabel} from "@rsc-map-renderer/livemap/quests.ts";
import {sortClick} from "../home/logic";
import {PhoneSort, SortHead} from "../home/SortHead";
import type {CharacterState} from "../staff/api";
import {CACHE_COLUMNS, CACHE_FIRST, QUEST_COLUMNS, QUESTS_FIRST, sortCache, sortQuests} from "../staff/logic";
import {type Editor, whole} from "./Edits";
import {RowsEdit, RowValue, type ValueAt} from "./InPlace";

/** A quest a character's stages are of. */
export interface QuestRow {
    quest: number;
    name: string;
    questPoints: number;
}

type CacheEntry = CharacterState["cache"][number];
type CacheType = CacheEntry["type"];
const CACHE_TYPES: CacheType[] = ["int", "long", "boolean", "string"];

const NO_MORE: readonly MoreTab[] = [];

/** A tab of the card past its quests and cache: its tools beside the tabs and what it shows. */
export interface MoreTab {
    key: string;
    label: string;
    tools?: ReactNode;
    body: ReactNode;
}

/**
 * The character's quests and their stages and its cache, as `stages` and `cache` show them, then `more`'s tabs. Its
 * quests' stages are edited in place with `questEditor`, its cache's values with `cacheEditor`, a new key at the foot.
 */
export function ProgressCard({
    questList,
    stages,
    cache,
    questEditor,
    cacheEditor,
    more = NO_MORE,
}: {
    questList: readonly QuestRow[];
    stages: CharacterState["quests"];
    cache: CharacterState["cache"];
    questEditor: Editor | null;
    cacheEditor: Editor | null;
    more?: readonly MoreTab[];
}) {
    const [tab, setTab] = useState("quests");
    const [questSort, setQuestSort] = useState(QUESTS_FIRST);
    const [cacheSort, setCacheSort] = useState(CACHE_FIRST);
    const tabs: {key: string; label: string}[] = [
        {key: "quests", label: "Quests"},
        {key: "cache", label: "Cache"},
        ...more,
    ];
    const shown = more.find((m) => m.key === tab);
    return (
        <section className="card st-card">
            <div className="st-tools">
                <div className="seg st-tabs" role="tablist">
                    {tabs.map((t) => (
                        <button
                            key={t.key}
                            type="button"
                            role="tab"
                            aria-selected={t.key === tab}
                            aria-pressed={t.key === tab}
                            onClick={() => setTab(t.key)}
                        >
                            {t.label}
                        </button>
                    ))}
                </div>
                {tab === "quests" && <PhoneSort columns={QUEST_COLUMNS} sort={questSort} onSort={setQuestSort} />}
                {tab === "cache" && <PhoneSort columns={CACHE_COLUMNS} sort={cacheSort} onSort={setCacheSort} />}
                {shown?.tools}
            </div>
            {tab === "quests" && (
                <QuestsTable
                    questList={questList}
                    stages={stages}
                    editor={questEditor}
                    sort={questSort}
                    onSort={setQuestSort}
                />
            )}
            {tab === "cache" && (
                <CacheTable cache={cache} editor={cacheEditor} sort={cacheSort} onSort={setCacheSort} />
            )}
            {shown?.body}
        </section>
    );
}

type QuestSort = typeof QUESTS_FIRST;
type CacheSort = typeof CACHE_FIRST;

/** The character's quests, as `stages` has them, under their sorting head: each stage edited in place with `editor`. */
export const QuestsTable = memo(function QuestsTable({
    questList,
    stages,
    editor,
    sort,
    onSort,
}: {
    questList: readonly QuestRow[];
    stages: CharacterState["quests"];
    editor: Editor | null;
    sort: QuestSort;
    onSort: (sort: QuestSort) => void;
}) {
    const byId = new Map(stages.map((q) => [q.id, q.stage]));
    const quests = sortQuests(
        questList.map((q) => ({...q, stage: byId.get(q.quest) ?? 0})),
        sort,
    );
    return (
        <>
            <SortHead
                className="st-thead st-quests"
                columns={QUEST_COLUMNS}
                sort={sort}
                rest={0}
                onSort={(c) => onSort(sortClick(sort, c.key, c.desc ?? false))}
            />
            <RowsEdit on={editor != null}>
                {(open) =>
                    quests.map((q) => (
                        <div key={q.quest} className="st-row st-quests">
                            <span className={q.stage < 0 ? "good" : q.stage === 0 ? "muted" : ""}>{q.name}</span>
                            <span className="num muted r">{q.questPoints}</span>
                            <span className="num r">
                                <RowValue
                                    text={questStageLabel(q.stage)}
                                    open={editor ? open : null}
                                    at={questStage(q, editor)}
                                />
                            </span>
                        </div>
                    ))
                }
            </RowsEdit>
        </>
    );
});

/** The character's cache under its sorting head, each value edited in place with `editor`, a new key at the foot. */
export const CacheTable = memo(function CacheTable({
    cache,
    editor,
    sort,
    onSort,
}: {
    cache: CharacterState["cache"];
    editor: Editor | null;
    sort: CacheSort;
    onSort: (sort: CacheSort) => void;
}) {
    return (
        <>
            <SortHead
                className="st-thead st-cache"
                columns={CACHE_COLUMNS}
                sort={sort}
                rest={0}
                onSort={(c) => onSort(sortClick(sort, c.key, c.desc ?? false))}
            />
            <RowsEdit on={editor != null}>
                {(open) =>
                    sortCache(cache, sort).map((c) => (
                        <div key={c.key} className="st-row st-cache">
                            <span className="num">{c.key}</span>
                            <span className="muted">{c.type}</span>
                            <span className="num r">
                                <RowValue text={c.value} open={editor ? open : null} at={cacheValue(c, editor)} />
                            </span>
                        </div>
                    ))
                }
            </RowsEdit>
            {cache.length === 0 && <div className="st-empty muted">—</div>}
            {editor && <NewCacheKey editor={editor} />}
        </>
    );
});

/** A quest's stage opened in place: a stage typed (-1 complete, 0 not started), or its Complete and Reset. */
function questStage(q: QuestRow & {stage: number}, editor: Editor | null): ValueAt {
    const set = (stage: number) =>
        editor?.stage({
            edit: {kind: "quest", quest: q.quest, stage},
            what: q.name,
            before: questStageLabel(q.stage),
            after: questStageLabel(stage),
        });
    const stageOf = (t: string) => {
        const n = whole(t);
        return n != null && n >= -1 ? n : null;
    };
    return {
        key: `q${q.quest}`,
        label: `${q.name} stage`,
        value: String(q.stage),
        accepts: (t) => stageOf(t) != null,
        onText: (t) => {
            const n = stageOf(t);
            if (n != null && n !== q.stage) set(n);
        },
        ops: [
            {label: "Complete", ok: q.stage !== -1, run: () => set(-1)},
            {label: "Reset", ok: q.stage !== 0, run: () => set(0)},
        ],
    };
}

/** A cache entry's value opened in place: a value typed, or its Delete. */
function cacheValue(c: CacheEntry, editor: Editor | null): ValueAt {
    return {
        key: `c${c.key}`,
        label: `Cache ${c.key}`,
        value: c.value,
        words: true,
        accepts: (t) => t.trim() !== "",
        onText: (t) =>
            editor?.stage({
                edit: {kind: "cache", key: c.key, type: c.type, value: t},
                what: `Cache ${c.key}`,
                before: c.value,
                after: t,
            }),
        ops: [
            {
                label: "Delete",
                ok: true,
                cls: "danger",
                run: () =>
                    editor?.stage({
                        edit: {kind: "cache", key: c.key, type: null, value: null},
                        what: `Cache ${c.key}`,
                        before: c.value,
                        after: "—",
                    }),
            },
        ],
    };
}

/** A new cache key, its type and value, laid out as a row of the table: Enter or Add stages it and clears the row. */
function NewCacheKey({editor}: {editor: Editor}) {
    const [key, setKey] = useState("");
    const [type, setType] = useState<CacheType>("int");
    const [value, setValue] = useState("");
    const keyRef = useRef<HTMLInputElement>(null);
    const k = key.trim();
    const v = value.trim();
    const ok = k !== "" && v !== "";
    const add = () => {
        if (!ok) return;
        editor.stage({edit: {kind: "cache", key: k, type, value: v}, what: `Cache ${k}`, before: "—", after: v});
        setKey("");
        setValue("");
        keyRef.current?.focus();
    };
    const onEnter = (e: KeyboardEvent) => {
        if (e.key !== "Enter") return;
        e.preventDefault();
        add();
    };
    return (
        <div className="st-row st-cache st-cache-new">
            <label className="field st-reason">
                <input
                    ref={keyRef}
                    aria-label="Key"
                    placeholder="Key"
                    value={key}
                    onChange={(e) => setKey(e.target.value)}
                    onKeyDown={onEnter}
                />
            </label>
            <label className="field st-rank-field">
                <select aria-label="Type" value={type} onChange={(e) => setType(e.target.value as CacheType)}>
                    {CACHE_TYPES.map((t) => (
                        <option key={t} value={t}>
                            {t}
                        </option>
                    ))}
                </select>
            </label>
            <span className="st-cache-add">
                <label className="field st-reason">
                    <input
                        aria-label="Value"
                        placeholder="Value"
                        value={value}
                        onChange={(e) => setValue(e.target.value)}
                        onKeyDown={onEnter}
                    />
                </label>
                <button type="button" className="btn sm primary" disabled={!ok} onClick={add}>
                    Add
                </button>
            </span>
        </div>
    );
}
