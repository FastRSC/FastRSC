import {useMemo, useRef, useState} from "react";
import {drafted, type Shown} from "../../character/draft";
import {type Draft, EditBar, type Editor, type EditPowers, type Outcome} from "../../character/Edits";
import {FatigueFact, TileFact} from "../../character/InPlace";
import {draftRules, type Editing, Fact, fatiguePercent, Panels} from "../../character/Panels";
import type {Traits} from "../../character/traits";
import {CacheTable, QuestsTable, type QuestRow} from "../../character/Progress";
import {useItemFacts} from "../../itemFacts";
import type {StaffEdit} from "../../staff/api";
import {CACHE_FIRST, QUESTS_FIRST} from "../../staff/logic";
import type {Answer, LabCharacter} from "./game/protocol.ts";
// The site's styles the staff page draws its panels with.
import "../../home/home.css";
import "../../staff/staff.css";

const FLOOR_ROWS = 944;

/** Everything the staff page offers its highest group: the lab's world is the lab's own. */
const ALL: EditPowers = {
    items: true,
    forceEquip: true,
    spawn: true,
    stats: true,
    location: true,
    fatigue: true,
    quests: true,
    cache: true,
};

/** The character as the staff page's panels show it. */
function shownOf(c: LabCharacter): Shown {
    return {
        x: c.x,
        y: c.y,
        fatigue: c.fatigue,
        inventory: c.inventory.map((h) => ({item: h.item, amount: h.amount, noted: h.noted, worn: h.worn})),
        bank: c.bank.map((h) => ({item: h.item, amount: h.amount, noted: false, worn: false})),
        equipment: c.equipment,
        skills: c.skills,
        quests: c.quests,
        cache: c.cache,
    };
}

/**
 * The lab's editor: each edit staged is sent to the world at once (`send`, the `n`th), which makes it at its next tick
 * boundary as it makes a staff edit; until its answer comes (`answers`, with the world's character after it) it is
 * shown in place.
 */
function useLabEditor(
    send: (n: number, edit: StaffEdit) => void,
    answers: readonly Answer[],
): {editor: Editor; waiting: readonly StaffEdit[]} {
    const [waiting, setWaiting] = useState<readonly {n: number; edit: StaffEdit}[]>([]);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const nRef = useRef(0);
    const [heard, setHeard] = useState(answers);
    if (heard !== answers) {
        setHeard(answers);
        if (answers.length > 0) {
            const last = answers[answers.length - 1];
            setWaiting((w) => w.filter((x) => !answers.some((a) => a.n === x.n)));
            setOutcome(
                last.refused != null
                    ? {status: "refused", line: last.refused, world: null}
                    : {status: "applied", line: last.line, world: null},
            );
        }
    }
    const none = () => undefined;
    const editor: Editor = {
        drafts: [],
        stage: (d: Draft) => {
            const n = ++nRef.current;
            setWaiting((w) => [...w, {n, edit: d.edit}]);
            setOutcome(null);
            send(n, d.edit);
        },
        remove: none,
        discard: none,
        save: none,
        sending: false,
        outcome,
        refused: null,
        error: null,
    };
    return {editor, waiting: useMemo(() => waiting.map((w) => w.edit), [waiting])};
}

/**
 * The bot's character as the staff character page shows one (staff/Character.tsx): its facts, then one strip of tabs,
 * the game's panels and its quests and cache, each editable where it is shown; an edit goes to the world through its
 * test capability, not the staff API, and is made at the run's next tick boundary.
 */
export function CharacterPanel({
    root,
    character,
    equipmentTab,
    quests,
    traits,
    answers,
    send,
}: {
    root: string;
    character: LabCharacter | null;
    equipmentTab: boolean;
    quests: readonly QuestRow[];
    traits: Traits;
    answers: readonly Answer[];
    send: (n: number, edit: StaffEdit) => void;
}) {
    const facts = useItemFacts(root);
    const {editor, waiting} = useLabEditor(send, answers);
    const [questSort, setQuestSort] = useState(QUESTS_FIRST);
    const [cacheSort, setCacheSort] = useState(CACHE_FIRST);
    const shown = useMemo(() => (character ? shownOf(character) : null), [character]);
    const rules = useMemo(() => draftRules(facts, equipmentTab), [facts, equipmentTab]);
    const view = useMemo(() => (shown ? drafted(shown, waiting, rules) : null), [shown, waiting, rules]);
    if (!character || !view) return null;
    const edit: Editing = {powers: ALL, editor, online: true};
    return (
        <>
            <div className="st-facts bl-facts">
                <Fact label="Hits">
                    <span className="num">
                        {character.hp}/{character.maxHp}
                    </span>
                </Fact>
                <Fact label="Combat">
                    <span className="num">{character.combat}</span>
                </Fact>
                <Fact label="Tile">
                    <TileFact
                        x={view.x}
                        y={view.y % FLOOR_ROWS}
                        floor={Math.floor(view.y / FLOOR_ROWS)}
                        editor={editor}
                    />
                </Fact>
                {traits.fatigue && (
                    <Fact label="Fatigue">
                        <FatigueFact fatigue={view.fatigue} percent={fatiguePercent(view.fatigue)} editor={editor} />
                    </Fact>
                )}
            </div>
            <div className="bl-panels">
                <Panels
                    view={view}
                    questPoints={character.questPoints}
                    facts={facts}
                    combatLevel={character.combat}
                    traits={traits}
                    edit={edit}
                    equipment={equipmentTab}
                    more={[
                        {
                            key: "quests",
                            label: "Quests",
                            body: (
                                <QuestsTable
                                    questList={quests}
                                    stages={view.quests}
                                    editor={editor}
                                    sort={questSort}
                                    onSort={setQuestSort}
                                />
                            ),
                        },
                        {
                            key: "cache",
                            label: "Cache",
                            body: (
                                <CacheTable cache={view.cache} editor={editor} sort={cacheSort} onSort={setCacheSort} />
                            ),
                        },
                    ]}
                />
            </div>
            <div className="bl-editbar">
                <EditBar editor={editor} />
            </div>
        </>
    );
}
