import assert from "node:assert/strict";
import {test} from "node:test";
import {Conversation} from "./dialog.ts";

void test("a menu opened while an NPC talks to the bot is that NPC's, and counts on through its conversation", () => {
    const c = new Conversation(640);
    assert.equal(c.gap, 7);
    c.npcSaid(40, 10);
    c.menuOpened(11);
    assert.deepEqual([c.menuNpc, c.menuOrdinal, c.talking], [40, 0, 40]);
    c.sent({kind: "answer", option: 1}, 12);
    c.menuClosed();
    c.npcSaid(40, 13);
    c.menuOpened(14);
    assert.deepEqual([c.menuNpc, c.menuOrdinal, c.cancelled], [40, 1, false]);
    assert.ok(c.inDialog(21) && !c.inDialog(22));
});

void test("a menu long after the NPC's last line is no NPC's", () => {
    const c = new Conversation(640);
    c.npcSaid(40, 10);
    c.menuOpened(18);
    assert.deepEqual([c.menuNpc, c.talking], [-1, -1]);
});

void test("a send but an answer cancels the menu and starts the count again; a busy reply ends the conversation", () => {
    const c = new Conversation(640);
    c.npcSaid(40, 10);
    c.menuOpened(11);
    c.sent({kind: "chat", text: "hi"}, 12);
    assert.ok(!c.cancelled);
    c.sent({kind: "npc_talk", index: 41}, 12);
    assert.deepEqual([c.cancelled, c.menuNpc, c.menuOrdinal], [true, -1, 0]);
    c.serverSaid("The guard is busy at the moment", 13);
    assert.ok(!c.inDialog(13));
});

void test("a faster world's conversation goes quiet for more of its ticks", () => {
    assert.equal(new Conversation(320).gap, 11);
});
