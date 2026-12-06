import assert from "node:assert/strict";
import {test} from "node:test";
import {PAGES, type InfoLine} from "./content.ts";
import {anchorOf} from "./logic.ts";

void test("each small page's sections have anchors of their own", () => {
    for (const [path, page] of Object.entries(PAGES)) {
        const anchors = page.sections.map((s) => anchorOf(s.heading));
        assert.equal(new Set(anchors).size, anchors.length, path);
        assert.ok(
            anchors.every((a) => /^[a-z0-9]+(-[a-z0-9]+)*$/.test(a)),
            path,
        );
    }
});

void test("the FAQ says what custom content Kimchi has, in bullets, after whether it is free, then links the wiki", () => {
    const sections = PAGES["/faq"].sections;
    const at = sections.findIndex((s) => s.heading === "What custom content does Kimchi have?");
    assert.equal(sections[at - 1]?.heading, "Is it free?");
    assert.equal(anchorOf(sections[at].heading), "what-custom-content-does-kimchi-have");
    const [list, wiki, ...rest] = sections[at].lines;
    assert.deepEqual(list, {
        list: [
            "1x or 2x XP rate with 30% faster in-game action speeds (skilling and fighting)",
            "Playable with IdleRSC bots",
            "Improved trading with bank certificates instead of old market certificates",
            "Ability to uncert market certificates directly in bank",
            "Auction House",
            "Custom items, sceneries, skills, monsters, and quests",
            "Graphical reworks",
            "Batched skilling activities & Regular Ironman, Hardcore Ironman, and Ultimate Ironman modes available",
            "Fatigue disabled (optional to turn off XP gain using sleep)",
            "Global$ PM everyone chat enabled",
        ],
    } satisfies InfoLine);
    assert.deepEqual(wiki, [
        "More on the OpenRSC wiki: ",
        {text: "RSC Coleslaw", href: "https://rsc.vet/wiki/index.php/RSC_Cabbage#RSC_Coleslaw"},
    ]);
    assert.deepEqual(rest, []);
});
