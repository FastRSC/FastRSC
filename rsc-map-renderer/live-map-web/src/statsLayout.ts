/**
 * Where the stats tab puts each of its lines, as the custom client draws it: the "Skills" heading in the left column's
 * first row, the first half of the skills (rounded down) down the left column under it, the rest down the right column
 * from the heading's row (the client sets the right column's first line back to the heading's), then Quest Points and
 * Fatigue in the next free places. rsc-c draws the authentic eighteen the same way.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L10958-L11054">mudclient.drawUiTabPlayerInfo</a>
 * @see <a href="https://gitlab.com/openrsc/rsc-c/-/blob/717c0dc/src/ui/stats-tab.c#L244-L337">rsc-c stats-tab.c</a>
 */
export interface StatsCell {
    kind: "heading" | "skill" | "quest" | "fatigue";
    /** 0 the left column, 1 the right. */
    col: 0 | 1;
    row: number;
    /** The skill's index, for a skill's line. */
    skill?: number;
}

export function statsLayout(skills: number, questPoints: boolean, fatigue: boolean): StatsCell[] {
    const left = Math.floor(skills / 2);
    const right = skills - left;
    const out: StatsCell[] = [{kind: "heading", col: 0, row: 0}];
    for (let i = 0; i < skills; i++) {
        out.push(
            i < left ? {kind: "skill", col: 0, row: 1 + i, skill: i} : {kind: "skill", col: 1, row: i - left, skill: i},
        );
    }
    // After the skills the client's pen is under the right column's last line, or back on the left when the columns differ.
    let col: 0 | 1 = left === right ? 1 : 0;
    let row = right;
    if (questPoints) out.push({kind: "quest", col, row});
    if (fatigue) {
        if (col === 0) {
            col = 1;
        } else {
            row++;
            col = 0;
        }
        out.push({kind: "fatigue", col, row});
    }
    return out;
}

/** The skills' names as the custom client's stats tab writes them (short) and its skill guide (long), by sprite name. */
const SKILL_NAMES: Record<string, {short: string; long: string}> = {
    woodcutting: {short: "Woodcut", long: "Woodcutting"},
};

/**
 * A skill's names as the clients write them, by its sprite name (`woodcutting`): the stats tab's short one and the long
 * one over its hovered line; only Woodcutting has a short one ("Woodcut").
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L18022-L18046">mudclient.loadSkills</a>
 */
export function clientSkillNames(key: string): {short: string; long: string} {
    const k = key.toLowerCase();
    if (Object.hasOwn(SKILL_NAMES, k)) return SKILL_NAMES[k];
    const name = k.charAt(0).toUpperCase() + k.slice(1);
    return {short: name, long: name};
}

/**
 * The experience each level after the first starts at, in whole points: index 0 is level 2's (83), as the client builds
 * its table.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L16926-L16934">mudclient.setExperienceArray</a>
 */
export function experienceTable(levelLimit = 99): number[] {
    const out: number[] = [];
    let experience = 0;
    for (let i = 0; i < levelLimit; i++) {
        const factor = 1 + i;
        experience += Math.floor(300 * Math.pow(2, factor / 7) + factor);
        out.push(Math.floor((experience % 2 ** 32) / 4));
    }
    return out;
}

/**
 * The "Next level at" the client shows for a skill of `xp` whole points: the table's next step past the last one it
 * has reached; past the last level, the last step.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L11110-L11117">mudclient.drawUiTabPlayerInfo</a>
 */
export function nextLevelAt(xp: number, levelLimit = 99): number {
    const table = experienceTable(levelLimit);
    let next = table[0];
    for (let level = 0; level < levelLimit - 1; level++) {
        if (table[level] <= xp) next = table[level + 1];
    }
    return next;
}
