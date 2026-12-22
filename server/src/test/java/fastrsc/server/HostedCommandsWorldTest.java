package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.Shop;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.Frame;
import fastrsc.server.ops.InboundLog;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.HostedCommandSamples;
import fastrsc.server.protocol.HostedCommandSamples.Sample;
import fastrsc.server.protocol.HostedCommandSamples.State;
import fastrsc.server.protocol.HostedCommandSamples.Two;
import fastrsc.server.protocol.HostedDecoder;
import fastrsc.server.protocol.HostedFacts;
import fastrsc.server.protocol.Inbound;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;
import java.util.function.Function;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Every hosted command against the custom client's packet of the same fields, in a real world (docs/hosted-engine.md §4):
 * one scenario of a player, Sub, and a partner on a socket, Pal, played twice, Sub on a socket and then on a seat, on a
 * stock world and on one with the bank's notes, drop amounts, the equipment tab, custom banks, presets and batches on.
 * Each command is sent in each state a bot meets it in (a bank closed and open, a duel to decline and none, a shop closed
 * and open). The two runs read the same record from each of Sub's packets and commands, and give the same digests tick
 * by tick and the same bytes to Pal; Sub's records on the seat carry, tick by tick, what the custom client reads of its
 * packets on the socket (docs/hosted-engine.md §3). A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedCommandsWorldTest {

    private static final String SUB = "Sub";
    private static final String PAL = "Pal";
    private static final long SEED = 5;

    private static final int COINS = 10;
    private static final int LOGS = 14;
    private static final int BONES = 20;
    private static final int AIR_RUNE = 33;
    private static final int MIND_RUNE = 35;
    private static final int BRONZE_DAGGER = 62;
    private static final int BRONZE_AXE = 87;
    private static final int BRONZE_HELMET = 104;
    private static final int COOKED_MEAT = 132;
    private static final int BREAD = 138;
    private static final int TINDERBOX = 166;
    private static final int SLEEPING_BAG = 1263;
    private static final int MAN = 11;

    private static final Map<String, String> STOCK = Map.of();
    private static final Map<String, String> ALL_ON = Map.of("want_bank_notes", "true", "want_drop_x", "true", "want_equipment_tab",
            "true", "want_custom_banks", "true", "want_cert_deposit", "true", "batch_progression", "true", "want_bank_presets", "true");

    /** What a step is made of, read on the game thread before it: the players', the man's and the inventory's. */
    record Spot(int sub, int pal, int subX, int subY, int palX, int palY, int npc, int npcX, int npcY, List<Integer> inv, int[] scenery, int[] boundary,
            int helmetSlot) {

        /** The item's first slot, or the first slot where Sub no longer holds it: the world says what that does. */
        int slot(int id) {
            return Math.max(0, inv.indexOf(id));
        }
    }

    /** A packet one player sends: Sub's as a command or as the client's packet, Pal's always as its packet. */
    record Send(String who, Sample sample) {}

    /** Game-thread work before an act. */
    interface Setup {
        void on(GameWorld world, Player sub, Player pal, fastrsc.server.player.Shops shops);
    }

    /** An act: its setup, its steps (each one tick's sends), then idle ticks. */
    record Act(String name, Setup setup, List<Function<Spot, List<Send>>> steps, int idle) {}

    private static Two t() {
        return new Two();
    }

    private static Send sub(Sample s) {
        return new Send(SUB, s);
    }

    private static Send pal(Sample s) {
        return new Send(PAL, s);
    }

    private static Function<Spot, List<Send>> one(Function<Spot, Sample> s) {
        return at -> List.of(sub(s.apply(at)));
    }

    private static Act act(String name, int idle, List<Function<Spot, List<Send>>> steps) {
        return new Act(name, null, steps, idle);
    }

    private static Act act(String name, Setup setup, int idle, List<Function<Spot, List<Send>>> steps) {
        return new Act(name, setup, steps, idle);
    }

    private static Sample walk(int x, int y) {
        return t().u16(x).u16(y).h8(0).sample(HostedDecoder.WALK, 187);
    }

    private static Sample walkTo(int x, int y) {
        return t().u16(x).u16(y).h8(0).sample(HostedDecoder.WALK_TO_ENTITY, 16);
    }

    private static Two offer(Two t, int... idAmount) {
        t.u8(idAmount.length / 2);
        for (int i = 0; i < idAmount.length; i += 2) {
            t.u16(idAmount[i]).u32(idAmount[i + 1]).h8(0).c16(0);
        }
        return t;
    }

    private static List<Act> acts() {
        List<Act> a = new ArrayList<>();
        a.add(act("walk", 4, List.of(one(s -> walk(s.subX() + 2, s.subY())))));
        a.add(act("walk back", 4, List.of(one(s -> walk(s.subX() - 2, s.subY())))));
        a.add(act("idle", 3, List.of()));
        a.add(act("combat style", 1, List.of(one(s -> t().u8(2).sample(HostedDecoder.COMBAT_STYLE, 29)))));
        a.add(act("prayer", 2, List.of(one(s -> t().u8(0).sample(HostedDecoder.PRAYER_ON, 60)),
                one(s -> t().u8(0).sample(HostedDecoder.PRAYER_OFF, 254)))));
        a.add(act("settings", 1, List.of(one(s -> t().u8(0).u8(1).sample(HostedDecoder.GAME_SETTING, 111)),
                one(s -> t().u8(1).u8(0).u8(1).u8(0).sample(HostedDecoder.PRIVACY, 64)))));
        a.add(act("appearance", (w, sub, pal, shops) -> sub.changingAppearance = true, 2,
                List.of(one(s -> t().u8(2).u8(5).u8(1).u8(2).u8(8).u8(14).u8(0).u8(2).u8(0).u8(1).sample(HostedDecoder.APPEARANCE, 235)))));
        a.add(act("chat", 2, List.of(one(s -> t().cipher("Hello there Pal").sample(HostedDecoder.CHAT, 216)))));
        a.add(act("command", 2, List.of(one(s -> t().line("coords").sample(HostedDecoder.COMMAND, 38)))));
        a.add(act("friends", 2, List.of(one(s -> t().line(PAL).sample(HostedDecoder.FRIEND_ADD, 195)),
                one(s -> t().line(PAL).cipher("hi from Sub").sample(HostedDecoder.PRIVATE_MESSAGE, 218)),
                one(s -> t().nullLine(PAL).sample(HostedDecoder.FRIEND_REMOVE, 167)),
                one(s -> t().line(PAL).sample(HostedDecoder.IGNORE_ADD, 132)),
                one(s -> t().nullLine(PAL).sample(HostedDecoder.IGNORE_REMOVE, 241)),
                one(s -> t().line("Nobody").sample(HostedDecoder.IGNORE_ADD_DELAYED, 194)))));
        a.add(act("bury", 2, List.of(one(s -> held(t(), s.slot(BONES), 1).u8(0).sample(HostedDecoder.ITEM_COMMAND, 90)))));
        a.add(act("equip", 2, List.of(one(s -> t().u16(s.slot(BRONZE_DAGGER)).sample(HostedDecoder.EQUIP, 169)),
                one(s -> t().u16(s.slot(BRONZE_DAGGER)).sample(HostedDecoder.UNEQUIP, 170)),
                one(s -> worn(t(), BRONZE_DAGGER, 1).u8(0).sample(HostedDecoder.ITEM_COMMAND, 90)),
                one(s -> equipOr(s, BRONZE_HELMET)))));
        // The helmet as a worn item where the world has an equipment tab, else its inventory slot.
        a.add(act("worn command", 2, List.of(one(s -> wornOr(s, t(), BRONZE_HELMET).u8(0).sample(HostedDecoder.ITEM_COMMAND, 90)),
                one(s -> equipOr(s, BRONZE_HELMET)),
                one(s -> t().u8(s.helmetSlot()).sample(HostedDecoder.REMOVE_WORN, 168)))));
        a.add(act("item on item", 2, List.of(one(s -> t().u16(s.slot(TINDERBOX)).u16(s.slot(LOGS)).sample(HostedDecoder.ITEM_USE_ITEM, 91)))));
        a.add(act("drop and take", 2, List.of(one(s -> held(t(), s.slot(LOGS), 1).sample(HostedDecoder.ITEM_DROP, 246)),
                one(s -> t().u16(s.subX()).u16(s.subY()).u16(LOGS).sample(HostedDecoder.TAKE, 247)))));
        a.add(act("drop worn", 2, List.of(one(s -> equipOr(s, BRONZE_HELMET)),
                one(s -> wornOr(s, t(), BRONZE_HELMET).sample(HostedDecoder.ITEM_DROP, 246)))));
        a.add(act("light a fire", 10, List.of(one(s -> held(t(), s.slot(LOGS), 1).sample(HostedDecoder.ITEM_DROP, 246)),
                one(s -> t().u16(s.subX()).u16(s.subY()).u16(s.slot(TINDERBOX)).u16(LOGS).sample(HostedDecoder.GROUND_USE_ITEM, 53)))));
        a.add(act("spells", 3, List.of(one(s -> t().u16(7).sample(HostedDecoder.SELF_CAST, 137)),
                one(s -> t().u16(3).u16(s.slot(BONES)).sample(HostedDecoder.ITEM_CAST, 4)),
                one(s -> t().u16(16).u16(s.subX()).u16(s.subY()).sample(HostedDecoder.LAND_CAST, 158)),
                one(s -> t().u16(16).u16(s.subX()).u16(s.subY()).u16(LOGS).sample(HostedDecoder.GROUND_CAST, 249)),
                one(s -> t().u16(0).u16(s.scenery()[0]).u16(s.scenery()[1]).sample(HostedDecoder.OBJECT_CAST, 99)),
                one(s -> t().u16(0).u16(s.pal()).sample(HostedDecoder.PLAYER_CAST, 229)))));
        a.add(act("scenery", 6, List.of(one(s -> walk(s.scenery()[0], s.scenery()[1])), s -> List.of(),
                s -> List.of(), s -> List.of(), s -> List.of(),
                one(s -> t().u16(s.scenery()[0]).u16(s.scenery()[1]).sample(HostedDecoder.OBJECT_COMMAND, 136)),
                one(s -> t().u16(s.scenery()[0]).u16(s.scenery()[1]).sample(HostedDecoder.OBJECT_COMMAND2, 79)),
                one(s -> t().u16(s.scenery()[0]).u16(s.scenery()[1]).u16(s.slot(LOGS)).sample(HostedDecoder.OBJECT_USE_ITEM, 115)))));
        a.add(act("boundary", 6, List.of(one(s -> walk(s.boundary()[0], s.boundary()[1])), s -> List.of(),
                s -> List.of(), s -> List.of(), s -> List.of(),
                one(s -> t().u16(s.boundary()[0]).u16(s.boundary()[1]).u8(s.boundary()[2]).sample(HostedDecoder.BOUNDARY_COMMAND, 14)),
                one(s -> t().u16(s.boundary()[0]).u16(s.boundary()[1]).u8(s.boundary()[2]).sample(HostedDecoder.BOUNDARY_COMMAND2, 127)),
                one(s -> t().u16(s.boundary()[0]).u16(s.boundary()[1]).u8(s.boundary()[2]).u16(s.slot(LOGS)).h16(0)
                        .sample(HostedDecoder.BOUNDARY_USE_ITEM, 161)))));
        a.add(act("bank closed", 2, List.of(one(s -> t().u16(COINS).u32(10).sample(HostedDecoder.BANK_DEPOSIT, 23)),
                one(s -> t().u16(BREAD).u32(1).h8(0).notes8(0).sample(HostedDecoder.BANK_WITHDRAW, 22)))));
        a.add(act("bank", (w, sub, pal, shops) -> sub.accessingBank = true, 2, List.of(
                one(s -> t().u16(COINS).u32(100).sample(HostedDecoder.BANK_DEPOSIT, 23)),
                one(s -> t().u16(COINS).u32(50).h8(1).notes8(1).sample(HostedDecoder.BANK_WITHDRAW, 22)),
                one(s -> t().u16(BREAD).u32(1).h8(0).notes8(0).sample(HostedDecoder.BANK_WITHDRAW, 22)),
                one(s -> t().c8(0).u8(1).sample(HostedDecoder.BANK_CERT_MODE, 199)),
                one(s -> t().c8(1).u8(1).sample(HostedDecoder.BANK_NOTE_MODE, 199)),
                one(s -> t().c8(1).u8(0).sample(HostedDecoder.BANK_NOTE_MODE, 199)),
                one(s -> t().u8(2).u32(0).u32(1).sample(HostedDecoder.ITEM_MOVE, 199)),
                one(s -> t().u8(3).u32(1).u32(0).sample(HostedDecoder.ITEM_MOVE, 199)),
                one(s -> t().u8(4).u32(0).u32(1).sample(HostedDecoder.ITEM_MOVE, 199)),
                one(s -> t().u8(5).u32(1).u32(0).sample(HostedDecoder.ITEM_MOVE, 199)),
                one(s -> t().c8(6).sample(HostedDecoder.CANCEL_BATCH, 199)),
                one(s -> t().u16(0).sample(HostedDecoder.BANK_SAVE_PRESET, 27)),
                one(s -> t().u16(0).sample(HostedDecoder.BANK_LOAD_PRESET, 28)),
                one(s -> t().u8(s.helmetSlot()).sample(HostedDecoder.BANK_DEPOSIT_WORN_ITEM, 173)),
                one(s -> t().u16(0).sample(HostedDecoder.BANK_WEAR, 172)),
                one(s -> t().sample(HostedDecoder.BANK_DEPOSIT_WORN, 26)),
                one(s -> t().sample(HostedDecoder.BANK_DEPOSIT_INVENTORY, 24)),
                one(s -> t().u16(COINS).u32(400).h8(0).notes8(0).sample(HostedDecoder.BANK_WITHDRAW, 22)),
                one(s -> t().u16(COOKED_MEAT).u32(1).h8(0).notes8(0).sample(HostedDecoder.BANK_WITHDRAW, 22)),
                one(s -> t().u16(SLEEPING_BAG).u32(1).h8(0).notes8(0).sample(HostedDecoder.BANK_WITHDRAW, 22)),
                one(s -> t().u16(AIR_RUNE).u32(50).h8(0).notes8(0).sample(HostedDecoder.BANK_WITHDRAW, 22)),
                one(s -> t().u16(MIND_RUNE).u32(50).h8(0).notes8(0).sample(HostedDecoder.BANK_WITHDRAW, 22)),
                one(s -> t().c8(8).u8(1).line("cancel").sample(HostedDecoder.BANK_PIN, 199)),
                one(s -> t().c8(8).u8(0).line("1234").sample(HostedDecoder.BANK_PIN, 199)),
                one(s -> t().sample(HostedDecoder.BANK_CLOSE, 212)))));
        a.add(act("shop closed", 2, List.of(one(s -> t().u16(BREAD).u16(5).u16(1).sample(HostedDecoder.SHOP_BUY, 236)))));
        a.add(act("shop", (w, sub, pal, shops) -> shops.setAccessingShop(sub, new Shop(false, 1000, 100, 60, 2, new Shop.Stock(BREAD, 5))), 2,
                List.of(one(s -> t().u16(BREAD).u16(5).u16(1).sample(HostedDecoder.SHOP_BUY, 236)),
                        one(s -> t().u16(BREAD).u16(4).u16(1).sample(HostedDecoder.SHOP_SELL, 221)),
                        one(s -> t().sample(HostedDecoder.SHOP_CLOSE, 166)))));
        a.add(act("auction", 2, List.of(one(s -> t().c8(10).u8(3).h32(0).h32(0).h32(0).sample(HostedDecoder.AUCTION, 199)),
                one(s -> t().c8(10).u8(4).h32(0).h32(0).h32(0).sample(HostedDecoder.AUCTION, 199)))));
        a.add(act("trade", 4, List.of(one(s -> walk(s.palX() - 1, s.palY())), s -> List.of(), s -> List.of(), s -> List.of(),
                s -> List.of(), s -> List.of(), s -> List.of(), s -> List.of(), s -> List.of(),
                one(s -> t().u16(s.pal()).sample(HostedDecoder.TRADE_REQUEST, 142)),
                s -> List.of(pal(t().u16(s.sub()).sample(HostedDecoder.TRADE_REQUEST, 142))),
                one(s -> offer(t(), COINS, 100).sample(HostedDecoder.TRADE_OFFER, 46)),
                s -> List.of(pal(offer(t(), BREAD, 1).sample(HostedDecoder.TRADE_OFFER, 46))),
                one(s -> t().sample(HostedDecoder.TRADE_ACCEPT, 55)),
                s -> List.of(pal(t().sample(HostedDecoder.TRADE_ACCEPT, 55))),
                one(s -> t().sample(HostedDecoder.TRADE_CONFIRM, 104)),
                s -> List.of(pal(t().sample(HostedDecoder.TRADE_CONFIRM, 104))))));
        a.add(act("trade declined", 2, List.of(one(s -> t().u16(s.pal()).sample(HostedDecoder.TRADE_REQUEST, 142)),
                s -> List.of(pal(t().u16(s.sub()).sample(HostedDecoder.TRADE_REQUEST, 142))),
                one(s -> t().sample(HostedDecoder.TRADE_DECLINE, 230)))));
        a.add(act("no duel to decline", 2, List.of(one(s -> t().sample(HostedDecoder.DUEL_DECLINE, 197)))));
        a.add(act("duel declined", 2, List.of(one(s -> t().u16(s.pal()).sample(HostedDecoder.DUEL_REQUEST, 103)),
                s -> List.of(pal(t().u16(s.sub()).sample(HostedDecoder.DUEL_REQUEST, 103))),
                one(s -> t().u8(1).u8(0).u8(1).u8(0).sample(HostedDecoder.DUEL_RULES, 8)),
                one(s -> offer(t(), COINS, 10).sample(HostedDecoder.DUEL_OFFER, 33)),
                one(s -> t().sample(HostedDecoder.DUEL_ACCEPT, 176)),
                one(s -> t().sample(HostedDecoder.DUEL_DECLINE, 197)))));
        a.add(act("player", 3, List.of(one(s -> t().u16(s.pal()).sample(HostedDecoder.PLAYER_FOLLOW, 165)),
                s -> List.of(), s -> List.of(),
                one(s -> t().u16(s.pal()).u16(s.slot(COOKED_MEAT)).sample(HostedDecoder.PLAYER_USE_ITEM, 113)),
                one(s -> t().u16(s.pal()).sample(HostedDecoder.PLAYER_ATTACK, 171)))));
        a.add(act("places", 2, List.of(one(s -> t().sample(HostedDecoder.SKIP_TUTORIAL, 84)),
                one(s -> t().sample(HostedDecoder.LEAVE_BLACK_HOLE, 86)))));
        a.add(act("sleep", (w, sub, pal, shops) -> sub.fatigue = 7_000, 4,
                List.of(one(s -> held(t(), s.slot(SLEEPING_BAG), 1).u8(0).sample(HostedDecoder.ITEM_COMMAND, 90)),
                        s -> List.of(), s -> List.of(),
                        one(s -> t().c8(1).nullLine("sleep").sample(HostedDecoder.SLEEP_WORD, 45)))));
        a.add(act("talk", 3, List.of(s -> List.of(sub(walkTo(s.npcX(), s.npcY())), sub(t().u16(s.npc()).sample(HostedDecoder.NPC_TALK, 153))),
                s -> List.of(), s -> List.of(), s -> List.of(), s -> List.of(), s -> List.of(),
                one(s -> t().u8(0).sample(HostedDecoder.ANSWER, 116)))));
        a.add(act("npc", 4, List.of(s -> List.of(sub(walkTo(s.npcX(), s.npcY())), sub(t().u16(s.npc()).sample(HostedDecoder.NPC_COMMAND, 202))),
                s -> List.of(), s -> List.of(), s -> List.of(),
                s -> List.of(sub(walkTo(s.npcX(), s.npcY())), sub(t().u16(s.npc()).sample(HostedDecoder.NPC_COMMAND2, 203))),
                s -> List.of(), s -> List.of(),
                s -> List.of(sub(walkTo(s.npcX(), s.npcY())),
                        sub(t().u16(s.npc()).u16(s.slot(COOKED_MEAT)).sample(HostedDecoder.NPC_USE_ITEM, 135))))));
        a.add(act("fight", 12, List.of(s -> List.of(sub(walkTo(s.npcX(), s.npcY())), sub(t().u16(0).u16(s.npc()).sample(HostedDecoder.NPC_CAST, 50))),
                s -> List.of(), s -> List.of(), s -> List.of(),
                s -> List.of(sub(walkTo(s.npcX(), s.npcY())), sub(t().u16(s.npc()).sample(HostedDecoder.NPC_ATTACK, 190))))));
        a.add(act("duel", 30, List.of(one(s -> walk(s.subX(), s.subY())), s -> List.of(), s -> List.of(), s -> List.of(), s -> List.of(),
                s -> List.of(), s -> List.of(), s -> List.of(), s -> List.of(), s -> List.of(), s -> List.of(), s -> List.of(),
                one(s -> t().u16(s.pal()).sample(HostedDecoder.DUEL_REQUEST, 103)),
                s -> List.of(pal(t().u16(s.sub()).sample(HostedDecoder.DUEL_REQUEST, 103))),
                one(s -> t().sample(HostedDecoder.DUEL_ACCEPT, 176)),
                s -> List.of(pal(t().sample(HostedDecoder.DUEL_ACCEPT, 176))),
                one(s -> t().sample(HostedDecoder.DUEL_CONFIRM, 77)),
                s -> List.of(pal(t().sample(HostedDecoder.DUEL_CONFIRM, 77))))));
        a.add(act("logout", 4, List.of(one(s -> t().sample(HostedDecoder.HEARTBEAT, 67)),
                one(s -> t().sample(HostedDecoder.CONFIRM_LOGOUT, 31)),
                one(s -> t().sample(HostedDecoder.LOGOUT, 102)))));
        return a;
    }

    /** An item command's slot and amount, its worn id 0: an inventory item's. */
    private static Two held(Two t, int slot, int amount) {
        return t.u16(slot).u32(amount).h16(0);
    }

    /** A worn item's: the slot -1, the amount, then its id (play/encode.ts equipment_command). */
    private static Two worn(Two t, int id, int amount) {
        return t.u16(0xFFFF).u32(amount).h16(id).c16(id);
    }

    /** An item as an item command names it: by its slot while in the inventory, else worn, as on a world with an equipment tab. */
    private static Two wornOr(Spot s, Two t, int id) {
        return s.inv().contains(id) ? held(t, s.slot(id), 1) : worn(t, id, 1);
    }

    /** The helmet worn from the inventory, or taken off where the equipment tab holds it. */
    private static Sample equipOr(Spot s, int id) {
        return s.inv().contains(id) ? t().u16(s.slot(id)).sample(HostedDecoder.EQUIP, 169)
                : t().u8(s.helmetSlot()).sample(HostedDecoder.REMOVE_WORN, 168);
    }

    record Run(State world, List<SteppedWorld.Tick> ticks, List<String> palBytes, List<String> seen, List<Integer> marks, TreeSet<Integer> kinds,
            List<List<String>> subFacts) {}

    private static Run run(Path dir, Map<String, String> overrides, boolean seat) throws Exception {
        List<SteppedWorld.Character> chars = List.of(new SteppedWorld.Character(SUB, 126, 652), new SteppedWorld.Character(PAL, 127, 652));
        TreeSet<Integer> kinds = new TreeSet<>();
        List<String> seen = new ArrayList<>();
        List<Integer> marks = new ArrayList<>();
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, overrides, chars)) {
            w.login(SUB, seat);
            w.login(PAL, false);
            w.loginAll(20);
            fastrsc.server.player.Shops shops = shops(w.server);
            State parse = state(w);
            int[][] fixed = w.call(() -> {
                GameWorld world = w.server.world();
                Player sub = player(w, SUB);
                Player pal = player(w, PAL);
                for (int[] it : new int[][] {{COINS, 1000}, {BONES, 1}, {BRONZE_DAGGER, 1}, {BRONZE_HELMET, 1}, {LOGS, 1}, {LOGS, 1},
                        {LOGS, 1}, {LOGS, 1}, {TINDERBOX, 1}, {COOKED_MEAT, 1}, {AIR_RUNE, 100}, {MIND_RUNE, 100}, {SLEEPING_BAG, 1},
                        {BRONZE_AXE, 1}}) {
                    sub.inventory.add(new Item(it[0], it[1], false, false));
                }
                sub.bank.add(new Item(BREAD, 3, false, false));
                sub.bank.add(new Item(LOGS, 5, false, false));
                pal.inventory.add(new Item(COINS, 500, false, false));
                pal.inventory.add(new Item(BREAD, 2, false, false));
                return new int[][] {nearest(world, sub, false), nearest(world, sub, true), {nearestMan(world, sub)},
                        {world.image.definitions().item(BRONZE_HELMET).wornItemIndex()}};
            });
            marks.add(w.ticks.size());
            for (Act act : acts()) {
                if (act.setup() != null) {
                    w.call(() -> {
                        act.setup().on(w.server.world(), player(w, SUB), player(w, PAL), shops);
                        return null;
                    });
                }
                List<Function<Spot, List<Send>>> steps = new ArrayList<>(act.steps());
                for (int i = 0; i < act.idle(); i++) {
                    steps.add(s -> List.of());
                }
                for (Function<Spot, List<Send>> step : steps) {
                    Spot spot = w.call(() -> spot(w, fixed));
                    List<Send> sends = spot == null ? List.of() : step.apply(spot);
                    boolean subSent = false;
                    boolean palSent = false;
                    for (Send s : sends) {
                        Sample m = s.sample();
                        w.send(s.who(), m.kind(), m.fields(), m.opcode(), m.payload(parse));
                        if (s.who().equals(SUB)) {
                            kinds.add(m.kind());
                            subSent = true;
                        } else {
                            palSent = true;
                        }
                    }
                    Map<Integer, String> in = w.online();
                    if (!subSent && in.containsValue(SUB)) {
                        w.heartbeat(SUB);
                    }
                    if (!palSent) {
                        w.heartbeat(PAL);
                    }
                    w.step();
                }
                seen.add(act.name() + ": " + w.call(() -> observe(w)));
                marks.add(w.ticks.size());
            }
            List<String> palBytes = List.copyOf(w.sockets().stream().filter(c -> c.name.equals(PAL)).findFirst().orElseThrow().segments);
            var defs = w.call(() -> w.server.world().image.definitions());
            HostedFacts.Reading reading = new HostedFacts.Reading(id -> defs.item(id).isStackable(), parse.wantBankNotes());
            List<List<String>> subFacts = new ArrayList<>();
            // From the acts on: the ticks before hold the socket's login answer, which is not framed.
            for (int k = marks.getFirst(); k < w.ticks.size(); k++) {
                List<String> facts = new ArrayList<>();
                switch (w.client(SUB)) {
                    case SteppedWorld.SocketClient c -> HostedFacts.frames(c.raw.get(k)).forEach(f -> facts.addAll(HostedFacts.custom(f, reading)));
                    case SteppedWorld.Seat c -> HostedFacts.frames(c.records.get(k)).stream().filter(f -> !HostedFacts.SEAT_ONLY.contains(f.op()))
                            .forEach(f -> facts.add(HostedFacts.hosted(f)));
                }
                subFacts.add(facts);
            }
            return new Run(parse, List.copyOf(w.ticks), palBytes, seen, marks, kinds, subFacts);
        }
    }

    private static Player player(SteppedWorld w, String name) {
        return w.server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
    }

    /** The world's parse state of a logged-in player with no duel to decline. */
    private static State state(SteppedWorld w) throws Exception {
        return w.call(() -> {
            var c = w.server.world().config;
            return new State(true, false, c.bank().wantBankNotes(), c.custom().wantDropX(), c.custom().wantEquipmentTab());
        });
    }

    private static fastrsc.server.player.Shops shops(GameServer server) throws Exception {
        java.lang.reflect.Field f = GameServer.class.getDeclaredField("playerTick");
        f.setAccessible(true);
        return ((fastrsc.server.player.PlayerTick) f.get(server)).packets().shops();
    }

    /** The scenery or boundary nearest Sub, by a ring search from its tile; a boundary with its side. */
    private static int[] nearest(GameWorld world, Player p, boolean boundary) {
        for (int r = 1; r < 16; r++) {
            for (int dx = -r; dx <= r; dx++) {
                for (int dy = -r; dy <= r; dy++) {
                    if (Math.max(Math.abs(dx), Math.abs(dy)) != r) {
                        continue;
                    }
                    int x = p.x + dx;
                    int y = p.y + dy;
                    if (!boundary) {
                        if (world.sceneryChanges.sceneryAt(x, y) != null) {
                            return new int[] {x, y};
                        }
                        continue;
                    }
                    for (int dir = 0; dir < 2; dir++) {
                        WorldObject o = world.sceneryChanges.boundaryAt(x, y, dir);
                        if (o != null) {
                            return new int[] {x, y, dir};
                        }
                    }
                }
            }
        }
        throw new AssertionError("nothing near " + p.x + "," + p.y);
    }

    private static int nearestMan(GameWorld world, Player p) {
        int best = -1;
        int bestD = Integer.MAX_VALUE;
        for (Npc n : world.npcs) {
            if (n != null && n.id == MAN && !n.removed) {
                int d = Math.max(Math.abs(n.x - p.x), Math.abs(n.y - p.y));
                if (d < bestD) {
                    bestD = d;
                    best = n.index;
                }
            }
        }
        assertTrue(best >= 0 && bestD < 20, "a man near Sub");
        return best;
    }

    /** On the game thread: null once Sub is gone. */
    private static Spot spot(SteppedWorld w, int[][] fixed) {
        Player sub = player(w, SUB);
        Player pal = player(w, PAL);
        if (sub == null || pal == null) {
            return null;
        }
        Npc man = w.server.world().npcs[fixed[2][0]];
        List<Integer> inv = new ArrayList<>();
        for (int i = 0; i < sub.inventory.size(); i++) {
            inv.add(sub.inventory.get(i).id);
        }
        return new Spot(sub.index, pal.index, sub.x, sub.y, pal.x, pal.y, man.index, man.x, man.y, inv, fixed[0], fixed[1], fixed[3][0]);
    }

    /** On the game thread: what the acts change, to show they did. */
    private static String observe(SteppedWorld w) {
        Player sub = player(w, SUB);
        Player pal = player(w, PAL);
        StringBuilder b = new StringBuilder();
        if (sub == null) {
            b.append("Sub gone");
        } else {
            b.append("Sub ").append(sub.x).append(',').append(sub.y).append(" inv");
            for (int i = 0; i < sub.inventory.size(); i++) {
                Item it = sub.inventory.get(i);
                b.append(' ').append(it.id).append('x').append(it.amount).append(it.wielded ? "w" : "").append(it.noted ? "n" : "");
            }
            b.append(" bank");
            for (int i = 0; i < sub.bank.size(); i++) {
                b.append(' ').append(sub.bank.get(i).id).append('x').append(sub.bank.get(i).amount);
            }
            b.append(" worn");
            for (Item it : sub.equipment) {
                if (it != null) {
                    b.append(' ').append(it.id);
                }
            }
            b.append(" hits ").append(sub.level[3]).append(" fatigue ").append(sub.fatigue).append(sub.sleeping ? " asleep" : "");
        }
        if (pal != null) {
            b.append("; Pal ").append(pal.x).append(',').append(pal.y).append(" inv");
            for (int i = 0; i < pal.inventory.size(); i++) {
                b.append(' ').append(pal.inventory.get(i).id).append('x').append(pal.inventory.get(i).amount);
            }
        }
        return b.toString();
    }

    /** Sub's packets in a run's ticks, each as the record its reader made of it; a withheld one by its flags alone. */
    private static List<String> records(Run run) {
        State world = run.world();
        List<String> out = new ArrayList<>();
        for (SteppedWorld.Tick t : run.ticks()) {
            for (SteppedWorld.Handled h : t.handled()) {
                int flags = h.flags() & ~InboundLog.HOSTED;
                String line = t.tick() + " " + h.name() + " flags " + flags;
                if ((flags & InboundLog.WITHHELD) == 0) {
                    State c = new State(true, (flags & InboundLog.DUEL_DECLINABLE) != 0, world.wantBankNotes(), world.wantDropX(),
                            world.wantEquipmentTab());
                    byte[] p = h.payload();
                    Inbound in = (h.flags() & InboundLog.HOSTED) != 0
                            ? HostedDecoder.INSTANCE.decode(new Frame(h.opcode(), p, p.length + 1, true, p.length, null, false, true), c)
                            : Codecs.decoder(ClientProfile.Family.CUSTOM).decode(new Frame(h.opcode(), p, p.length + 3, true, p.length), c);
                    line += " " + HostedCommandSamples.show(in);
                }
                out.add(line);
            }
        }
        return out;
    }

    private static void same(Path dir, Map<String, String> overrides, boolean on) throws Exception {
        Run socket = run(dir.resolve("socket"), overrides, false);
        Run seat = run(dir.resolve("seat"), overrides, true);
        TreeSet<Integer> every = new TreeSet<>();
        for (int k = 1; k <= HostedDecoder.LAST; k++) {
            every.add(k);
        }
        assertEquals(every, seat.kinds(), "every command sent");
        assertEquals(on, seat.world().wantBankNotes() && seat.world().wantDropX() && seat.world().wantEquipmentTab(), "the options");
        assertEquals(socket.seen(), seat.seen(), "the same outcome of each act");
        List<String> a = records(socket);
        List<String> b = records(seat);
        for (int i = 0; i < Math.min(a.size(), b.size()); i++) {
            assertEquals(a.get(i), b.get(i), "packet " + i + " handled");
        }
        assertEquals(a.size(), b.size(), "as many packets handled");
        assertTrue(seat.ticks().stream().flatMap(t -> t.handled().stream()).anyMatch(h -> h.name().equals(SUB)
                && (h.flags() & InboundLog.HOSTED) != 0), "Sub's commands read as hosted");
        assertEquals(socket.ticks().size(), seat.ticks().size());
        for (int k = 0; k < socket.ticks().size(); k++) {
            SteppedWorld.Tick x = socket.ticks().get(k);
            SteppedWorld.Tick y = seat.ticks().get(k);
            assertEquals(SteppedWorld.digestOf(x.digest()), SteppedWorld.digestOf(y.digest()), "tick " + x.tick() + "'s digest");
        }
        for (int k = 0; k < socket.palBytes().size(); k++) {
            assertEquals(socket.palBytes().get(k), seat.palBytes().get(k), "Pal's bytes of tick " + (k + 1));
        }
        assertEquals(socket.palBytes(), seat.palBytes());
        TreeSet<String> recordKinds = new TreeSet<>();
        for (int k = 0; k < socket.subFacts().size(); k++) {
            assertEquals(socket.subFacts().get(k), seat.subFacts().get(k), "Sub's records of tick " + (socket.marks().getFirst() + k + 1)
                    + " against its socket's packets");
            seat.subFacts().get(k).forEach(f -> recordKinds.add(f.split(" ", 2)[0]));
        }
        System.out.println("HostedCommandsWorldTest " + overrides.keySet() + ": Sub's records " + recordKinds);
        for (String kind : List.of("MESSAGE", "INVENTORY_ITEM", "BANK_SLOT", "SHOP_OPEN", "DUEL_CONFIRM", "SLEEP", "SLEEP_FATIGUE", "FATIGUE")) {
            assertTrue(recordKinds.contains(kind), kind + " among Sub's records");
        }
        // The acts did things: those that change what the players hold, where they are, or their settings moved a part of
        // the state in the digest that standing idle leaves alone. The others are seen in what the players are sent
        // (chat, messages, refusals), or are content's (talk, an item's or a scenery's command), which this world has none of.
        List<java.util.Set<String>> moved = new ArrayList<>();
        for (int i = 0; i < seat.seen().size(); i++) {
            List<String> before = state(seat.ticks().get(seat.marks().get(i) - 1));
            List<String> after = state(seat.ticks().get(seat.marks().get(i + 1) - 1));
            java.util.Set<String> m = new java.util.TreeSet<>();
            for (int k = 0; k < before.size(); k++) {
                if (!before.get(k).equals(after.get(k))) {
                    m.add(before.get(k).substring(0, before.get(k).indexOf(' ')));
                }
            }
            moved.add(m);
        }
        java.util.Set<String> idle = moved.get(acts().stream().map(Act::name).toList().indexOf("idle"));
        List<String> still = new ArrayList<>();
        for (int i = 0; i < moved.size(); i++) {
            if (idle.containsAll(moved.get(i))) {
                still.add(seat.seen().get(i).substring(0, seat.seen().get(i).indexOf(':')));
            }
        }
        System.out.println("HostedCommandsWorldTest " + overrides.keySet() + ": " + a.size() + " packets, " + socket.ticks().size()
                + " ticks; idle moves " + idle + "; acts that move nothing else: " + still);
        assertTrue(!idle.contains("players.inv") && !idle.contains("players.pos"), "idle moves " + idle);
        for (String act : List.of("walk", "walk back", "combat style", "settings", "equip", "drop and take", "drop worn", "light a fire",
                "bank", "shop", "trade", "duel", "logout")) {
            assertTrue(!still.contains(act), act + " moved the state");
        }
    }

    /** A tick's digest of the players' and the world's state: no clock, streams, PID order or counts. */
    private static List<String> state(SteppedWorld.Tick t) {
        return SteppedWorld.digestOf(t.digest()).stream().filter(l -> l.startsWith("players.") || l.startsWith("npcs ")
                || l.startsWith("ground ") || l.startsWith("scenery ")).toList();
    }

    @Test
    void a_seats_commands_play_as_a_sockets_packets_on_a_stock_world(@TempDir Path dir) throws Exception {
        same(dir, STOCK, false);
    }

    @Test
    void a_seats_commands_play_as_a_sockets_packets_with_every_option_on(@TempDir Path dir) throws Exception {
        same(dir, ALL_ON, true);
    }
}
