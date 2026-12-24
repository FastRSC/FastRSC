// `bot.players`' filters on lab bots in one run: names by their hashes whatever their case
// (DataConversions.java:548-575), distance, the nearest first, the user's own characters, nobody attackable outside
// the Wilderness (Player.java:910-927), and names given with a filter. The filters' rules are the engine's
// (bot-lang-rs/engine host.rs `players_answer`, pvp.rs).
import assert from "node:assert/strict";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession} from "./session.ts";

const WATCHER = `let got = "";
function names(ps: readonly Player[]): string {
    let s = "";
    for (const p of ps) s = s + p.name + ",";
    return s + ";";
}
export function onTick(): Action {
    if (bot.players().length < 2) return idle();
    got = names(bot.players({nameIn: ["LABNEAR", "labfar"], sort: "distance"}))
        + names(bot.players({maxDistance: 2}))
        + names(bot.players({sort: "distance", limit: 1}))
        + names(bot.players({myUser: true, sort: "distance"}))
        + names(bot.players({attackable: true}))
        + names(bot.players({nameNotIn: ["labNear"]}))
        + names(bot.players(["Labfar", "Nobody"], {skulled: false}));
    return bot.stop("Seen");
}

export const scriptConfig = {lab: {start: {x: 505, y: 441}}};
`;

const standing = (x: number) => `export function onTick(): Action {
    return idle();
}

export const scriptConfig = {lab: {start: {x: ${x}, y: 441}}};
`;

void worldTest(
    "bot.players' filters: names in any case, distance, nearest first, own characters, attackable",
    async () => {
        const s = await LabSession.start(nodeWorldSource("radium"), {
            seed: "1",
            files: new Map([
                ["watcher.ts", WATCHER],
                ["near.ts", standing(506)],
                ["far.ts", standing(509)],
            ]),
            bots: [
                {name: "Labwatcher", entry: "watcher.ts"},
                {name: "Labnear", entry: "near.ts"},
                {name: "Labfar", entry: "far.ts"},
            ],
        });
        const watcher = s.bot("Labwatcher") ?? assert.fail();
        for (let i = 0; i < 30 && watcher.stopped === null; i++) await s.step();
        assert.equal(watcher.stopped, "Seen");
        assert.deepEqual(watcher.state["watcher.ts#got"].split(";"), [
            "Labnear,Labfar,",
            "Labnear,",
            "Labnear,",
            "Labnear,Labfar,",
            "",
            "Labfar,",
            "Labfar,",
            "",
        ]);
        s.close();
    },
);
