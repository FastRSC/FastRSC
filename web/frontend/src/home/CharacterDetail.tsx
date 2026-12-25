import {useCallback, useEffect, useMemo, useState} from "react";
import {BankGrid} from "@rsc-map-renderer/livemap/BankGrid.tsx";
import {EquipmentDoll} from "@rsc-map-renderer/livemap/EquipmentDoll.tsx";
import {InventoryGrid, type ItemFacts, type PackCell} from "@rsc-map-renderer/livemap/ItemGrid.tsx";
import {StatsPanel, type StatsSkill} from "@rsc-map-renderer/livemap/StatsPanel.tsx";
import {setAssetRoot} from "@rsc-map-renderer/world3d/api.ts";
import {statsLayout} from "@rsc-map-renderer/livemap/statsLayout.ts";
import {ALL_TRAITS, type Traits} from "../character/traits";
import {useItemFacts, wornItems} from "../itemFacts";
import {fetchCharacter, type CharacterDetail as Detail, type Realm} from "./api";
import {useSite} from "./boot";
import {PageIcon} from "./icons";
import {ago, skillNames, type Row} from "./logic";
import {RealmMap} from "./RealmMap";
import {Sk, SkFill} from "./Skeleton";
import {Swap} from "./Swap";
import {useOnce} from "./useData";
import {PanelTabs} from "../character/Panels";

export type Tab = "stats" | "inventory" | "equipment" | "bank";

/**
 * The stats tab while the character is still to come: its lines where the client puts them (`StatsPanel`), the realm's
 * skills, and its quest points and fatigue where it has them (`traits`), each a block, and the overall lines under them.
 */
function StatsToCome({skills, traits}: {skills: number; traits: Traits}) {
    const cells = statsLayout(skills, !traits.openpkPoints, traits.fatigue);
    const rows = Math.max(...cells.map((c) => c.row)) + 1;
    return (
        <div className="stats-panel" aria-hidden>
            <div className="stats-grid" style={{gridTemplateRows: `repeat(${rows}, auto)`}}>
                {cells.map((c) => (
                    <span
                        key={`${c.col}-${c.row}`}
                        className={c.kind === "heading" ? "stats-heading" : "stats-line"}
                        style={{gridColumn: c.col + 1, gridRow: c.row + 1}}
                    >
                        {c.kind === "skill" && <Sk w={13} h={13} />}
                        <Sk w={c.kind === "skill" ? 72 : 64} />
                    </span>
                ))}
            </div>
            <div className="stats-overall">
                {[88, 96, 84, 92].map((w, i) => (
                    <span key={i}>
                        <Sk w={w} />
                    </span>
                ))}
            </div>
        </div>
    );
}

/**
 * The game's own panels of a character (`d`, or none still to come), as the map's card and the runner show them
 * (`@livemap`): its stats tab in the client's layout, as its realm (`traits`) has it, its inventory, its equipment's
 * paper doll and its bank; `tab` the one shown.
 */
export function Panes({
    d,
    tab,
    facts,
    skillCount,
    traits,
}: {
    d: Detail | null;
    tab: Tab;
    facts: ItemFacts | undefined;
    skillCount: number;
    traits: Traits;
}) {
    // Each panel from its own part of `d`, which a live bot's page makes anew each tick with the parts that did not
    // change kept: a panel is drawn again only when its part changed.
    const skillMax = d?.skillMax;
    const skillCur = d?.skillCur;
    const skillXp = d?.skillXp;
    const skills = useMemo<StatsSkill[]>(() => {
        if (!skillMax || !skillCur || !skillXp) return [];
        const names = skillNames(skillMax.length);
        return skillMax.map((max, i) => ({
            key: names[i] ?? `skill${i}`,
            level: skillCur[i] ?? max,
            maxLevel: max,
            xp: skillXp[i] ?? 0,
        }));
    }, [skillMax, skillCur, skillXp]);
    const packed = d?.inventory;
    const inventory = useMemo<PackCell[] | null>(
        () => packed?.map((s) => ({id: s.id, amount: s.amount, worn: s.worn, noted: s.noted})) ?? null,
        [packed],
    );
    const banked = d?.bank;
    const bank = useMemo(() => banked?.map((s, slot) => ({slot, id: s.id, amount: s.amount})) ?? null, [banked]);
    const wornCells = d?.worn;
    const worn = useMemo(() => (wornCells ? wornItems(wornCells, facts) : []), [wornCells, facts]);
    const itemName = useCallback((id: number) => facts?.[String(id)]?.name ?? "Item", [facts]);
    return (
        <>
            <section className={"cd-pane" + (tab === "stats" ? " on" : "")} aria-label="Stats">
                <h3 className="cd-pane-title">Stats</h3>
                {d ? (
                    <StatsPanel
                        skills={skills}
                        questPoints={traits.openpkPoints ? null : d.questPoints}
                        fatigue={traits.fatigue ? d.fatigue : null}
                        combatLevel={d.combatLevel}
                    />
                ) : (
                    <StatsToCome skills={skillCount} traits={traits} />
                )}
            </section>
            <section className={"cd-pane" + (tab === "inventory" ? " on" : "")} aria-label="Inventory">
                <h3 className="cd-pane-title">Inventory</h3>
                <InventoryGrid items={inventory} defs={facts} name={itemName} />
            </section>
            <section className={"cd-pane cd-equipment" + (tab === "equipment" ? " on" : "")} aria-label="Equipment">
                <h3 className="cd-pane-title">Equipment</h3>
                <EquipmentDoll worn={worn} defs={facts} />
            </section>
            <section className={"cd-pane insp-bank" + (tab === "bank" ? " on" : "")} aria-label="Bank">
                <h3 className="cd-pane-title">Bank</h3>
                <BankGrid bank={bank} defs={facts} name={itemName} />
            </section>
        </>
    );
}

/**
 * A character of the user's in full: where it last stood on the map, and its panels ({@link Panes}). Tabs side by
 * side; on a phone, one under another. Another character's map and panels replace the last ones through their
 * placeholders ({@link Swap}): the last one's are never shown beside the next one's name.
 */
export function CharacterDetail({row, realm, now}: {row: Row; realm: Realm | null; now: number}) {
    const detail = useOnce(() => fetchCharacter(row.realm, row.account), row.key);
    const root = realm?.root ?? null;
    const traits = realm?.client ?? ALL_TRAITS;
    useEffect(() => {
        // The item and skill sprites are the character's realm's.
        if (root != null) setAssetRoot(root, true);
    }, [root]);
    const facts = useItemFacts(root);
    const skillCount = useSite()?.realms.find((r) => r.realm === row.realm)?.skills ?? 18;
    const [tab, setTab] = useState<Tab>("stats");
    // The detail whose map is in: each read its own, so a character opened again waits for its map again.
    const [mapIn, setMapIn] = useState<Detail | null>(null);
    const d = detail.data;
    const key = row.key;
    return (
        <div className="cd">
            <div className="cd-head">
                <span className="avatar">{row.account[0]}</span>
                <div className="cd-title">
                    <b>{row.account}</b>
                    <span className={`realm-tag ${row.realm}`}>{realm?.name ?? row.realm}</span>
                </div>
                <span className="spacer" />
                {row.online ? (
                    <span className="online cd-seen">
                        <span className="dot" />
                        <span className="num">W{row.online.world}</span>
                    </span>
                ) : (
                    <span className="muted num cd-seen">{ago(row.lastSeenMs, now)}</span>
                )}
            </div>
            <div className="cd-map">
                <Swap id={key} ready={d != null && mapIn === d} placeholder={<SkFill />}>
                    {realm && d && (
                        <RealmMap
                            root={realm.root}
                            center={{x: 0.5, y: 0.5}}
                            scale={0.7}
                            focus={{x: d.x, z: d.y}}
                            onReady={() => setMapIn(d)}
                            pins={[
                                {
                                    x: d.x,
                                    z: d.y,
                                    node: (
                                        <span className="me-pin">
                                            <i />
                                            <b>{row.account}</b>
                                        </span>
                                    ),
                                },
                            ]}
                        />
                    )}
                </Swap>
                <a className="btn surface cd-open" href={`/map${row.online ? `?world=${row.online.world}` : ""}`}>
                    <PageIcon name="map" />
                    Map
                </a>
            </div>
            <PanelTabs tab={tab} onPick={setTab} />
            <Swap
                id={key}
                ready={d != null && facts != null}
                placeholder={<Panes d={null} tab={tab} facts={facts} skillCount={skillCount} traits={traits} />}
                className="cd-panes"
            >
                {d && <Panes d={d} tab={tab} facts={facts} skillCount={skillCount} traits={traits} />}
            </Swap>
        </div>
    );
}
