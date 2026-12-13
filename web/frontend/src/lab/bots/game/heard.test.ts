import assert from "node:assert/strict";
import test from "node:test";
import {heardOf} from "./client.ts";

const line = (text: string, sender: string | null = null) => heardOf({type: 3, text, sender, colour: null}, 7);

void test("a server line is heard without its colour codes, from no one", () => {
    assert.deepEqual(line("@cya@You have been standing here for 5 mins! Please move to a new area"), {
        tick: 7,
        text: "You have been standing here for 5 mins! Please move to a new area",
        from: null,
    });
    assert.equal(
        line("@gr3@You @gr2@are @gr1@poisioned! @gr2@You @gr3@lose @gr2@3 @gr1@health.").text,
        "You are poisioned! You lose 3 health.",
    );
});

void test("global chat is a player's line, a staff member's too", () => {
    assert.deepEqual(line("@cya@Global$@ora@[@gre@Bob@ora@]: @cya@Please move to a new area"), {
        tick: 7,
        text: "Please move to a new area",
        from: "Bob",
    });
    assert.equal(line("@yel@Global$@ora@[@whi@Pmod@ora@][@gre@Ann@ora@]: @yel@hi").from, "Ann");
});

void test("a line with a sender is that player's", () => {
    assert.equal(line("hello", "Bob").from, "Bob");
});
