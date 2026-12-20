import {memo, type ReactNode, useMemo, useState} from "react";
import {drafted, type Shown} from "../../character/draft";
import {type Draft, EditBar, type Editor, type EditPowers, type Outcome} from "../../character/Edits";
import {FatigueFact, TileFact} from "../../character/InPlace";
import {draftRules, type Editing, Fact, fatiguePercent, type PanelMore, Panels} from "../../character/Panels";
import type {Traits} from "../../character/traits";
import {CacheTable, QuestsTable, type QuestRow} from "../../character/Progress";
import {useItemAtlas} from "@rsc-map-renderer/livemap/ItemGrid.tsx";
import {BANK_CHEST} from "@rsc-map-renderer/livemap/PanelTabIcon.tsx";
import {type ItemAtlasIndex, ITEM_GAME_SCALE, ItemIcon} from "@rsc-map-renderer/world3d/ItemIcon.tsx";
import {ObjectIcon} from "@rsc-map-renderer/world3d/NpcIcon.tsx";
import {SpriteIcon} from "@rsc-map-renderer/world3d/SkillIcon.tsx";
import {useItemFacts} from "../../itemFacts";
import type {StaffEdit} from "../../staff/api";
import {CACHE_FIRST, QUESTS_FIRST} from "../../staff/logic";
import type {Answer, LabCharacter} from "./game/protocol.ts";
// The site's styles the staff page draws its panels with.
import inventoryTab from "./inventory-tab.png";
import questsTab from "./quests-tab.png";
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

/**
 * The character as the staff page's panels show it, each of its parts the same object while the character's is: a
 * moving bot draws its tile again, not its panels.
 */
function useShown(c: LabCharacter | null): Shown | null {
    const inventory = c?.inventory;
    const bank = c?.bank;
    const held = useMemo(
        () => inventory?.map((h) => ({item: h.item, amount: h.amount, noted: h.noted, worn: h.worn})),
        [inventory],
    );
    const banked = useMemo(
        () => bank?.map((h) => ({item: h.item, amount: h.amount, noted: false, worn: false})),
        [bank],
    );
    if (c === null || held === undefined || banked === undefined) return null;
    return {
        x: c.x,
        y: c.y,
        fatigue: c.fatigue,
        inventory: held,
        bank: banked,
        equipment: c.equipment,
        skills: c.skills,
        quests: c.quests,
        cache: c.cache,
    };
}

/**
 * The lab's editor: each edit staged is sent to the world at once (`send`, which numbers it), which makes it at its next tick
 * boundary as it makes a staff edit; until its answer comes (`answers`, with the world's character after it) it is
 * shown in place.
 */
function useLabEditor(
    send: (edit: StaffEdit) => number,
    answers: readonly Answer[],
): {editor: Editor; waiting: readonly StaffEdit[]} {
    const [waiting, setWaiting] = useState<readonly {n: number; edit: StaffEdit}[]>([]);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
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
    const editor = useMemo<Editor>(() => {
        const none = () => undefined;
        return {
            drafts: [],
            stage: (d: Draft) => {
                const n = send(d.edit);
                setWaiting((w) => [...w, {n, edit: d.edit}]);
                setOutcome(null);
            },
            remove: none,
            discard: none,
            save: none,
            sending: false,
            outcome,
            refused: null,
            error: null,
        };
    }, [send, outcome]);
    return {editor, waiting: useMemo(() => waiting.map((w) => w.edit), [waiting])};
}

/**
 * The bot's character as the staff character page shows one (staff/Character.tsx): its facts, then one strip of tabs,
 * the game's panels and its quests and cache, each editable where it is shown; an edit goes to the world through its
 * test capability, not the staff API, and is made at the run's next tick boundary.
 */
export const CharacterPanel = memo(function CharacterPanel({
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
    /** Sends an edit to the world, answering its number, which its answer carries. */
    send: (edit: StaffEdit) => number;
}) {
    const facts = useItemFacts(root);
    const {editor, waiting} = useLabEditor(send, answers);
    const atlas = useItemAtlas();
    const tabIcons = useMemo(() => panelIcons(atlas), [atlas]);
    const [questSort, setQuestSort] = useState(QUESTS_FIRST);
    const [cacheSort, setCacheSort] = useState(CACHE_FIRST);
    const shown = useShown(character);
    const rules = useMemo(() => draftRules(facts, equipmentTab), [facts, equipmentTab]);
    const view = useMemo(() => (shown ? drafted(shown, waiting, rules) : null), [shown, waiting, rules]);
    const edit = useMemo<Editing>(() => ({powers: ALL, editor, online: true}), [editor]);
    const stages = view?.quests;
    const cache = view?.cache;
    const more = useMemo<PanelMore[]>(
        () => [
            {
                key: "quests",
                label: "Quests",
                body: stages && (
                    <QuestsTable
                        questList={quests}
                        stages={stages}
                        editor={editor}
                        sort={questSort}
                        onSort={setQuestSort}
                    />
                ),
            },
            {
                key: "cache",
                label: "Cache",
                body: cache && <CacheTable cache={cache} editor={editor} sort={cacheSort} onSort={setCacheSort} />,
            },
        ],
        [quests, stages, cache, editor, questSort, cacheSort],
    );
    if (!character || !view) return null;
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
                    tabIcons={tabIcons}
                    more={more}
                />
            </div>
            <div className="bl-editbar">
                <EditBar editor={editor} />
            </div>
        </>
    );
});

/** The square each tab's icon is centred in: room for the largest at the game's own size. */
const TAB_ICON = 32;

/** The Bunch of keys item, whose sprite stands for the Cache: what the bot keeps. */
const BUNCH_OF_KEYS = 583;

/**
 * The tabs' icons, each at the game's own size, never scaled: the RSC client's stats tab and the custom client's
 * equipment toggle, the bank chest's preview for the bank, the Bunch of keys for the cache, and for the inventory and
 * the quests RS2's side icons (Lost City 289's `sideicons.png`), the RSC tab bar's bag being dithered through with the
 * bar's shade.
 */
function panelIcons(atlas: ItemAtlasIndex | null): Record<string, ReactNode> {
    const box = (icon: ReactNode) => (
        <span className="bl-tab-icon" aria-hidden>
            {icon}
        </span>
    );
    return {
        stats: <SpriteIcon name="tab-stats" box={TAB_ICON} />,
        inventory: box(<img src={inventoryTab} width={30} height={29} alt="" />),
        equipment: <SpriteIcon name="tab-equipment" box={TAB_ICON} />,
        bank: <ObjectIcon id={BANK_CHEST} box={TAB_ICON} />,
        quests: box(<img src={questsTab} width={22} height={23} alt="" />),
        cache: box(
            <ItemIcon atlas={atlas} id={BUNCH_OF_KEYS} name="Bunch of keys" box={64} maxScale={ITEM_GAME_SCALE} />,
        ),
    };
}
