import {memo, useState} from "react";
import {wholeThousands} from "@rsc-map-renderer/world3d/numbers.ts";
import {SkillIcon} from "@rsc-map-renderer/world3d/SkillIcon.tsx";
import {clientSkillNames, nextLevelAt, statsLayout} from "./statsLayout";
import "./stats.css";

/** A skill's line: its sprite name (`attack`, `woodcutting`, `runecraft`), its levels, and its whole experience. */
export interface StatsSkill {
    key: string;
    level: number;
    maxLevel: number;
    xp: number;
}

export interface StatsPanelProps {
    /** The world's skills in its own order: the authentic eighteen, then Runecraft and Harvesting where it has them. */
    skills: readonly StatsSkill[];
    /** Null leaves the line out. */
    questPoints?: number | null;
    /** Percent; null leaves the line out, as a world without fatigue does. */
    fatigue?: number | null;
    /** The game's own, as the server counts it; null shows none. */
    combatLevel?: number | null;
    /** The total and the hovered skill's experience lines, as the custom client's `S_WANT_EXP_INFO` shows them. */
    experienceInfo?: boolean;
    /** The highest level, for the hovered skill's next level. */
    levelLimit?: number;
}

const ICON_PX = 13;

/**
 * The stats tab as the custom client draws it ({@link statsLayout}): each skill as "Name: current/max" with its icon, in
 * the client's two columns, Quest Points and Fatigue after them; under them "Overall levels" (Total xp, Skill total,
 * Combat level), or, while a skill is hovered or focused, that skill's Total xp, Next level at and Xp to next level. A
 * click (or Enter, Space) picks a skill: its lines stay while the pointer moves over the others, to be selected and
 * copied, until it is clicked again.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L11070-L11124">mudclient.drawUiTabPlayerInfo</a>
 */
export const StatsPanel = memo(function StatsPanel({
    skills,
    questPoints,
    fatigue,
    combatLevel,
    experienceInfo = true,
    levelLimit = 99,
}: StatsPanelProps) {
    const [hovered, setHovered] = useState<number | null>(null);
    const [picked, setPicked] = useState<number | null>(null);
    const cells = statsLayout(skills.length, questPoints != null, fatigue != null);
    const rows = Math.max(...cells.map((c) => c.row)) + 1;
    const at = picked ?? hovered;
    const shown = at != null && at < skills.length ? skills[at] : null;
    const pick = (i: number) => setPicked((p) => (p === i ? null : i));
    let totalXp = 0;
    let skillTotal = 0;
    for (const s of skills) {
        totalXp += s.xp;
        skillTotal += s.maxLevel;
    }
    const next = shown ? nextLevelAt(shown.xp, levelLimit) : 0;
    return (
        <div className="stats-panel" role="group" aria-label="Stats" onMouseLeave={() => setHovered(null)}>
            <div className="stats-grid" style={{gridTemplateRows: `repeat(${rows}, auto)`}}>
                {cells.map((c) => {
                    const place = {gridColumn: c.col + 1, gridRow: c.row + 1};
                    if (c.kind === "heading") {
                        return (
                            <span key="heading" className="stats-heading" style={place}>
                                Skills
                            </span>
                        );
                    }
                    if (c.kind === "quest") {
                        return (
                            <span key="quest" className="stats-line" style={place}>
                                Quest Points:<b>{questPoints}</b>
                            </span>
                        );
                    }
                    if (c.kind === "fatigue") {
                        return (
                            <span key="fatigue" className="stats-line" style={place}>
                                Fatigue: <b>{fatigue}%</b>
                            </span>
                        );
                    }
                    const i = c.skill ?? 0;
                    const s = skills[i];
                    return (
                        <span
                            key={s.key}
                            className={
                                "stats-line stats-skill" + (at === i ? " on" : "") + (picked === i ? " picked" : "")
                            }
                            style={place}
                            role="button"
                            tabIndex={0}
                            aria-pressed={picked === i}
                            onMouseEnter={() => setHovered(i)}
                            onFocus={() => setHovered(i)}
                            onBlur={() => setHovered(null)}
                            onClick={() => pick(i)}
                            onKeyDown={(e) => {
                                if (e.key !== "Enter" && e.key !== " ") return;
                                e.preventDefault();
                                pick(i);
                            }}
                        >
                            <SkillIcon skill={s.key.toLowerCase()} box={ICON_PX} />
                            {clientSkillNames(s.key).short}:
                            <b className={s.level !== s.maxLevel ? "boosted" : undefined}>
                                {s.level}/{s.maxLevel}
                            </b>
                        </span>
                    );
                })}
            </div>
            <div className="stats-overall" aria-live="polite">
                {shown ? (
                    <>
                        <span className="stats-heading">{clientSkillNames(shown.key).long} skill</span>
                        <span>Total xp: {wholeThousands(shown.xp)}</span>
                        <span>Next level at: {wholeThousands(next)}</span>
                        {experienceInfo && (
                            <span>Xp to next level: {wholeThousands(Math.max(0, next - shown.xp))}</span>
                        )}
                    </>
                ) : (
                    <>
                        <span className="stats-heading">Overall levels</span>
                        {experienceInfo && <span>Total xp: {wholeThousands(totalXp)}</span>}
                        <span>Skill total: {wholeThousands(skillTotal)}</span>
                        {combatLevel != null && <span>Combat level: {combatLevel}</span>}
                    </>
                )}
            </div>
        </div>
    );
});
