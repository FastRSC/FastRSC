package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.Shop;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.MenuHandler;
import fastrsc.server.model.player.Party;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Items;
import fastrsc.server.player.Parties;
import fastrsc.server.player.Shops;
import fastrsc.server.player.Sleep;
import fastrsc.server.protocol.ChatCompression;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.JagWords;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.rev177.Chat115;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.Peer;
import fastrsc.server.view.ViewJson;
import fastrsc.server.view.ViewSeed;
import fastrsc.world.defs.ItemDef;
import fastrsc.world.spawn.SceneryLoc;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The owner streams' golden files (docs/2026-11-24-world-map.md §7.5), which the page's decoders are tested against
 * (web/frontend/src/world/own/golden.test.ts): per family, a character's seed and a few ticks of what its outbox handed
 * its connection, with its view after each tick and what the tick's updates said. The world is driven as the game
 * thread drives one: players and an NPC moving, speaking (a public line in 115's words past its first 165, the NPC to the
 * character, the character's own side of a dialogue) and hit, a player's projectile at the NPC and the NPC's at the
 * character, a teleport bubble, items dropped and taken, scenery and a door changed, a teleport out of view and back;
 * then the character's panels and screens ({@link Panels}), with the client state the server holds after the seed and
 * each tick ({@link ViewJson#client}) and the item definitions the page reads amounts by. The custom client goes twice,
 * the second time on a world with bank notes and the equipment tab. A file that differs from what the server writes now
 * is written afresh and the test fails: the page's test then reads the new one.
 * A deliberate deviation (design §2, D-map-link).
 */
class OwnStreamGoldenTest {

    static final Path GOLDEN = Path.of("..", "web", "frontend", "src", "world", "own", "golden");
    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    /** A family's file, the version its character's client is and the world's conf. */
    private record Family(String file, int version, String conf) {
        Family(String file, int version) {
            this(file, version, "uranium.conf");
        }
    }

    private static final List<Family> FAMILIES = List.of(new Family("custom", 10010), new Family("r38", 38),
            new Family("r69", 69), new Family("r115", 115), new Family("r140", 140), new Family("r177", 177),
            new Family("r196", 196), new Family("r198", 198), new Family("r199", 199), new Family("r201", 201),
            new Family("r202", 202), new Family("r203", 203), new Family("r235", 235));

    /** The custom client on a world with bank notes and the equipment tab. */
    private static final Family NOTES = new Family("custom-notes", 10010, "rsccoleslaw.conf");

    /** A public line of words in 115's list, before and past its first 165, a digit and marks. */
    static final String SAID = "Hello there, adventurer! I'll trade 2 lobsters?";

    private static final int MAN = 11;
    private static final int COINS = 10;

    @Test
    void everyFamilyHasAGoldenStream() {
        assertEquals(Arrays.asList(ClientProfile.Family.values()),
                FAMILIES.stream().map(f -> ClientProfile.Family.of(f.version())).toList());
    }

    @Test
    void theGoldenStreamsAreWhatTheServerWrites() throws Exception {
        List<String> stale = new ArrayList<>();
        List<Family> all = new ArrayList<>(FAMILIES);
        all.add(NOTES);
        for (Family f : all) {
            String json = MAPPER.writerWithDefaultPrettyPrinter().writeValueAsString(stream(f)) + "\n";
            Path file = GOLDEN.resolve(f.file() + ".json");
            String was = Files.exists(file) ? Files.readString(file) : null;
            if (!json.equals(was)) {
                Files.createDirectories(GOLDEN);
                Files.writeString(file, json, StandardCharsets.UTF_8);
                stale.add(f.file());
            }
        }
        assertTrue(stale.isEmpty(), "stale golden streams, written afresh: " + stale
                + "; fetch them (tools/checks/gh-check full --fetch web/frontend/src/world/own/golden :server:test --tests "
                + getClass().getName() + ")");
    }

    /** The scenario's stream for {@code f}'s client. */
    private static Map<String, Object> stream(Family f) throws IOException {
        TapWorld w = new TapWorld(f.conf());
        try {
            Player owner = w.join("Owner", 1, 120, 648, f.version());
            if (owner.profile.family() == ClientProfile.Family.CUSTOM) {
                // The limits a custom client's login sends, past which an item is shown as a placeholder.
                owner.profile = ClientProfile.of(f.version(), new ClientProfile.LoginLimits(5000, 5000, 5000, 5000, 5000, 100, false), false);
            }
            Player pal = w.join("Pal", 2, 122, 649, 10010);
            Player wren = w.join("Wren", 3, 118, 650, 203);
            Npc man = w.npc(5, MAN, 124, 648);
            w.world.sceneryChanges.register(new SceneryLoc(1, 123, 650, 0, 0));
            WorldObject rock = w.world.sceneryChanges.register(new SceneryLoc(3, 125, 645, 2, 0));
            WorldObject door = w.world.sceneryChanges.register(new SceneryLoc(2, 121, 652, 0, 1));
            w.world.sceneryChanges.register(new SceneryLoc(1, 117, 649, 1, 1));
            GroundItem coins = w.world.placeItem(COINS, 5, false, null, 121, 649);
            w.world.placeItem(20, 1, false, null, 119, 647);

            Panels panels = new Panels(w, owner, wren);
            panels.open();

            ByteArrayOutputStream tapped = new ByteArrayOutputStream();
            owner.out.tap = (b, n) -> tapped.write(b, 0, n);
            w.update();
            Map<String, Object> out = new LinkedHashMap<>();
            out.put("version", f.version());
            out.put("family", owner.profile.family().name());
            out.put("seed", Base64.getEncoder().encodeToString(ViewSeed.of(w.world, owner, w.state.apply(owner))));
            out.put("seedView", ViewJson.of(owner));
            out.put("seedClient", ViewJson.client(w, owner, panels.tracked));
            out.put("items", panels.items());
            w.cleanup();
            List<Object> ticks = new ArrayList<>();
            int bubbleOpcode = Codecs.streamLayout(owner.profile.family()).opcodes()[11];
            for (int t = 1; t <= 7 + Panels.TICKS; t++) {
                List<int[]> bubbles = new ArrayList<>();
                switch (t) {
                    case 1 -> {
                        w.step(pal, 123, 649, 2);
                        w.step(man, 125, 648, 2);
                        pal.actionBubble = 10;
                    }
                    case 2 -> {
                        pal.chat = Mob.ChatLine.typed(SAID, null, false);
                        man.chat = Mob.ChatLine.said("Hi friend", owner);
                        wren.damageUpdate = 3;
                        wren.setSprite(5);
                        pal.projectile = new Mob.Projectile(man, 1);
                        bubbles.add(new int[] {0, 122, 650});
                    }
                    case 3 -> {
                        w.join("Late", 4, 121, 647, 10010);
                        w.world.placeItem(30, 1, false, null, 120, 650);
                        w.world.sceneryChanges.register(new SceneryLoc(3, 119, 651, 0, 0));
                        w.step(owner, 121, 648, 2);
                        owner.chat = Mob.ChatLine.said("Lets go", man);
                        owner.pluginChat = true;
                        man.projectile = new Mob.Projectile(owner, 2);
                    }
                    case 4 -> {
                        w.world.unregisterItem(coins);
                        w.world.sceneryChanges.unregister(rock);
                        w.world.sceneryChanges.unregister(door);
                        w.world.sceneryChanges.register(new SceneryLoc(3, 121, 652, 0, 1));
                        man.chat = Mob.ChatLine.said("Watch out", null);
                        bubbles.add(new int[] {1, 119, 647});
                    }
                    case 5 -> {
                        w.leave(pal);
                        panels.friend("Pal");
                        man.damageUpdate = 2;
                        owner.damageUpdate = 1;
                    }
                    case 6 -> {
                        w.step(owner, 161, 648, 2);
                        owner.teleporting = true;
                    }
                    case 7 -> {
                        w.step(owner, 121, 648, 6);
                        owner.teleporting = true;
                    }
                    default -> panels.tick(t - 7);
                }
                tapped.reset();
                List<Object> events = events(w, owner);
                for (int[] b : bubbles) {
                    owner.send(new Outbound.TeleBubble(b[0] == 1, b[1] - owner.x, b[2] - owner.y));
                    if (bubbleOpcode != 255) {
                        events.add(List.of("teleport", b[0], b[1], b[2]));
                    }
                }
                w.update();
                Map<String, Object> tick = new LinkedHashMap<>();
                tick.put("bytes", Base64.getEncoder().encodeToString(tapped.toByteArray()));
                tick.put("view", ViewJson.of(owner));
                tick.put("client", ViewJson.client(w, owner, panels.tracked));
                tick.put("events", events);
                ticks.add(tick);
                w.cleanup();
            }
            out.put("ticks", ticks);
            // A viewer arriving now is seeded with the flags as last told: off the tutorial, on the black hole.
            List<Outbound> late = w.state.apply(owner);
            assertTrue(late.contains(new Outbound.OnTutorial(false)) && late.contains(new Outbound.OnBlackHole(true)),
                    "a late seed's tutorial and black hole flags: " + late);
            return out;
        } finally {
            w.taps.close();
        }
    }

    /**
     * What the tick's updates say of the mobs set to say it, before the update phase: chat (a player's public, or its side
     * of a dialogue as {@code quest}; an NPC's with whom it speaks to, -1 none), bubbles, damage, and projectiles (each
     * end's kind, 1 an NPC, its index as the client was sent it, and the sprite; an NPC's to the custom client alone).
     */
    private static List<Object> events(TapWorld w, Player owner) {
        List<Object> out = new ArrayList<>();
        for (Player p : w.players) {
            if (p.chat != null) {
                out.add(List.of("chat", p.index, shown(owner, true, p.chat.message()),
                        p.chat.recipient() == null ? "public" : "quest"));
            }
            if (p.projectile != null) {
                out.add(shot(owner, p));
            }
            if (p.actionBubble >= 0) {
                out.add(List.of("bubble", p.index, p.actionBubble));
            }
            if (p.damageUpdate != Mob.NO_DAMAGE) {
                out.add(List.of("damage", p.index, p.damageUpdate, p.level[3], p.maxLevel[3]));
            }
        }
        for (Npc n : w.npcs) {
            if (n.chat != null) {
                out.add(List.of("npcChat", owner.profile.npcIndex(n.index), shown(owner, false, n.chat.message()),
                        n.chat.recipient() == null ? -1 : n.chat.recipient().index()));
            }
            if (n.projectile != null && owner.profile.family() == ClientProfile.Family.CUSTOM) {
                out.add(shot(owner, n));
            }
            if (n.damageUpdate != Mob.NO_DAMAGE) {
                out.add(List.of("npcDamage", owner.profile.npcIndex(n.index), n.damageUpdate, n.level[Npc.HITS],
                        n.maxLevel[Npc.HITS]));
            }
        }
        return out;
    }

    /**
     * A line as the owner's client reads it: in 115's word code, the words the generator's list codes it by read back in
     * the client's (the data root's jag words); in the nibble code, lower-cased and its sentences capitalised
     * ({@link ChatCompression#decompress}); in any other, as said. The space a line in a code ends in (a last word's, an
     * odd count of nibbles' pad), which shows as nothing, is dropped, as the page drops it.
     */
    static String shown(Player owner, boolean player, String message) {
        Codecs.StreamLayout layout = Codecs.streamLayout(owner.profile.family());
        return switch (player ? layout.playerChat() : layout.npcChat()) {
            case Codecs.CHAT_WORDS -> Chat115.decode(Chat115.encode(message, Chat115.GENERATOR_WORDS),
                    JagWords.load(TestWorld.dataRoot())).stripTrailing();
            case Codecs.CHAT_NIBBLES -> ChatCompression.decompress(ChatCompression.compress(message)).stripTrailing();
            default -> message;
        };
    }

    private static List<Object> shot(Player owner, Mob caster) {
        Mob victim = caster.projectile.victim();
        return List.of("shot", caster.isNpc() ? 1 : 0, caster.isNpc() ? owner.profile.npcIndex(caster.index()) : caster.index(),
                victim.isNpc() ? 1 : 0, victim.index(), caster.projectile.type());
    }

    /**
     * The owner's panels and screens: at the seed every panel filled (two bank presets held, which only a world with them
     * sends) and every screen open (the bank, a shop, a trade at its confirm screen, a duel with its rules and one accept,
     * a six-option menu, the sleep screen, the tutorial flag, a party), then a tick at a time
     * each closed, changed and opened again, each change sent as the server sends it. {@link #tracked} is what the client
     * is told and the server does not hold: the messages, the last box, deaths, logout and the wrong sleep word.
     */
    private static final class Panels {

        static final int TICKS = 12;

        private static final int IRON_MACE = 0;
        private static final int WOODEN_SHIELD = 4;
        private static final int ARROWS = 11;
        private static final int IRON_AXE = 12;
        private static final int LOGS = 14;
        private static final int BONES = 20;
        private static final int LOBSTER = 373;
        /** The ids a client may be shown for these: a note's desert pass, the placeholders past a client's items. */
        private static final int[] SHOWN = {IRON_MACE, WOODEN_SHIELD, COINS, ARROWS, IRON_AXE, LOGS, BONES, LOBSTER, 1030, 1544, 1545};
        private static final int QUEST = 3;

        final Map<String, Object> tracked = new LinkedHashMap<>();
        private final TapWorld w;
        private final Player owner;
        private final Player wren;
        private final boolean tab;
        private final boolean notes;
        private final List<List<Object>> messages = new ArrayList<>();
        private final List<List<Object>> privates = new ArrayList<>();
        private Shop shop;

        Panels(TapWorld w, Player owner, Player wren) {
            this.w = w;
            this.owner = owner;
            this.wren = wren;
            this.tab = w.world.config.custom().wantEquipmentTab();
            this.notes = w.world.config.bank().wantBankNotes();
            tracked.put("messages", messages);
            tracked.put("private", privates);
            tracked.put("box", null);
            tracked.put("deaths", 0);
            tracked.put("loggedOut", false);
            tracked.put("cantLogout", 0);
            tracked.put("wrongWord", false);
        }

        /** Each id the client may be shown, whether it stacks and is worn, for the page's item definitions. */
        Map<String, List<Boolean>> items() {
            Map<String, List<Boolean>> out = new LinkedHashMap<>();
            for (int id : SHOWN) {
                ItemDef d = w.world.image.definitions().item(id);
                out.put(String.valueOf(id), List.of(d.isStackable(), d.isWearable()));
            }
            return out;
        }

        private boolean sent(int custom) {
            return ViewJson.sent(w.world, owner, custom);
        }

        private int slotOf(int id) {
            return w.world.image.definitions().item(id).wornItemIndex();
        }

        void open() {
            Player o = owner;
            o.inventory.add(new Item(COINS, 70_000, false, false));
            o.inventory.add(new Item(IRON_MACE, 1, false, !tab));
            o.inventory.add(new Item(ARROWS, 200, false, false));
            o.inventory.add(new Item(LOBSTER, 5, true, false));
            o.inventory.add(new Item(LOGS, 1, false, false));
            if (tab) {
                o.equipment[slotOf(IRON_MACE)] = new Item(IRON_MACE, 1, false, false);
            }
            o.level[0] = 45;
            o.maxLevel[0] = 50;
            o.xp[0] = 4L * 101_333;
            o.level[5] = 30;
            o.maxLevel[5] = 40;
            o.xp[5] = 4L * 37_224;
            o.questPoints = 3;
            o.setQuestStage(0, -1);
            o.setQuestStage(1, 2);
            o.prayers[2] = true;
            o.fatigue = 60_000;
            o.combatStyle = 2;
            o.gameSettings[1] = true;
            o.privacy[0] = 1;
            o.privacy[2] = 1;
            o.privacy[4] = 1;

            o.friends.put(Logins.usernameToHash("Pal"), "Pal");
            o.friends.put(Logins.usernameToHash("Faraway"), "Faraway");
            o.friends.put(Logins.usernameToHash("Gone Away"), "Gone Away");
            w.account("Faraway");
            w.account("Gone Away");
            w.elsewhere.put(Logins.usernameToHash("Faraway"), new Elsewhere("Faraway", new Backbone.World(2, "Second")));
            ignore("Pest");

            o.presetInventory[0][0] = new Item(COINS, 1_000, false, false);
            o.presetInventory[0][1] = new Item(IRON_MACE, 1, false, false);
            o.presetInventory[0][2] = new Item(LOBSTER, 4, true, false);
            o.presetInventory[0][4] = new Item(LOGS, 1, false, false);
            o.presetEquipment[0][slotOf(IRON_MACE)] = new Item(IRON_MACE, 1, false, false);
            o.presetEquipment[0][slotOf(WOODEN_SHIELD)] = new Item(WOODEN_SHIELD, 1, false, false);
            o.presetInventory[1][29] = new Item(BONES, 1, false, false);

            o.bank.add(new Item(COINS, 5_000, false, false));
            o.bank.add(new Item(LOGS, 20, false, false));
            o.bank.add(new Item(ARROWS, 40_000, false, false));
            o.accessingBank = true;
            shop = new Shop(true, 3000, 130, 40, 2, new Shop.Stock(LOGS, 10), new Shop.Stock(IRON_AXE, 2), new Shop.Stock(ARROWS, 300));
            o.shop = shop;

            between(o.trade, wren.trade);
            o.trade.offer.add(new Item(COINS, 100, false, false));
            wren.trade.offer.add(new Item(LOGS, 1, false, false));
            wren.trade.offer.add(new Item(ARROWS, 70_000, false, false));
            o.trade.accepted = true;
            wren.trade.accepted = true;
            between(o.duel, wren.duel);
            o.duel.options[1] = true;
            o.duel.offer.add(new Item(COINS, 50, false, false));
            wren.duel.offer.add(new Item(LOBSTER, 3, true, false));
            wren.duel.accepted = true;

            o.menuHandler = menu("Yes", "No", "Maybe", "Later", "Never", "Sixth");
            o.sleeping = true;
            o.sleepStateFatigue = o.fatigue;
            o.npcKills = 12;
            o.out.toldOnTutorial = true;
            party(o, wren);
        }

        /** A party of {@code leader} and {@code member}, as Parties makes one. */
        private static void party(Player leader, Player member) {
            Party party = new Party();
            for (Player p : List.of(leader, member)) {
                Party.Member m = new Party.Member(p.username);
                m.player = p;
                party.members.add(m);
                p.party = party;
            }
            party.leader = party.members.get(0);
            party.leader.rank = Party.LEADER;
        }

        /** The client phase's tick {@code t}, from 1. */
        void tick(int t) {
            Player o = owner;
            switch (t) {
                case 1 -> {
                    o.accessingBank = false;
                    o.send(new Outbound.Built(203, new byte[0]));
                    o.shop = null;
                    o.send(new Outbound.Built(137, new byte[0]));
                    o.trade.resetAll();
                    o.duel.resetAll();
                    o.menuHandler = null;
                    o.send(new Outbound.Built(252, new byte[0]));
                    o.sleeping = false;
                    o.send(new Outbound.StopSleep());
                    message(0, "Welcome to the map", null);
                    message(QUEST, "Your quest journal is updated", null);
                    message(0, "Hello there", "Wren");
                    box(true, "@yel@A big box% of text");
                    box(false, "A small box");
                    privateFrom("Wren", "Hello there");
                    privateTo("Wren", "See you soon");
                }
                case 2 -> {
                    o.inventory.get(0).setAmount(60_000);
                    slot(0);
                    o.inventory.add(new Item(BONES, 1, false, false));
                    slot(o.inventory.size() - 1);
                    o.inventory.remove(4);
                    if (o.profile.inventorySlotUpdates()) {
                        o.send(new Outbound.InventoryRemoveItem(4));
                    } else {
                        w.entry.sendInventory(o);
                    }
                    o.inventory.get(1).wielded = false;
                    slot(1);
                    o.send(w.entry.equipmentStats(o));
                    o.xp[2] += 4 * 500;
                    o.send(new Outbound.ExperienceChange(2, o.level[2], o.maxLevel[2], o.xp[2]));
                    o.level[0] = 47;
                    o.send(new Outbound.Stat(0, o.level[0], o.maxLevel[0], o.xp[0]));
                    o.xp[3] += 4 * 100;
                    o.send(new Outbound.Experience(3, o.xp[3]));
                    if (!sent(159)) {
                        o.send(w.entry.stats(o));
                    }
                    o.prayers[2] = false;
                    o.prayers[4] = true;
                    o.send(new Outbound.PrayersActive(o.prayers.clone()));
                    o.fatigue = 75_000;
                    o.send(new Outbound.Fatigue(o.fatigue));
                    o.combatStyle = 1;
                    o.send(new Outbound.CombatStyle(o.combatStyle));
                    o.gameSettings[0] = false;
                    o.gameSettings[2] = true;
                    o.send(w.entry.gameSettings(o));
                    o.privacy[1] = 1;
                    o.privacy[3] = 1;
                    o.send(w.entry.privacySettings(o));
                }
                case 3 -> {
                    o.npcKills++;
                    o.lastNpcKilledId = 3;
                    o.kills.put(3, 5);
                    o.send(new Outbound.NpcKills(o.npcKills, o.lastNpcKilledId, o.kills.get(3)));
                    o.friends.put(Logins.usernameToHash("Late"), "Late");
                    friend("Late");
                    ignore("Troll");
                    o.send(w.friends.ignoreList(o));
                    if (sent(237)) {
                        renamedIgnore("Pest", "Nuisance");
                    }
                    o.setQuestStage(1, 3);
                    w.entry.sendQuestInfo(o, 1, 3);
                    o.setQuestStage(2, -1);
                    w.entry.sendQuestInfo(o, 2, -1);
                    o.questPoints = 4;
                    o.send(w.entry.stats(o));
                    if (tab) {
                        o.equipment[slotOf(WOODEN_SHIELD)] = new Item(WOODEN_SHIELD, 1, false, false);
                        o.send(new Outbound.EquipmentUpdate(slotOf(WOODEN_SHIELD), WOODEN_SHIELD, 0));
                        o.equipment[slotOf(IRON_MACE)] = null;
                        o.send(new Outbound.EquipmentUpdate(slotOf(IRON_MACE), 0xFFFF, 0));
                        o.send(w.entry.equipmentStats(o));
                    }
                }
                case 4 -> {
                    o.accessingBank = true;
                    o.send(Items.bankOpen(w.world, o, o.bank));
                    o.bank.get(0).setAmount(4_000);
                    bank(0);
                    o.bank.add(new Item(BONES, 3, false, false));
                    bank(o.bank.size() - 1);
                    Item gone = o.bank.remove(1);
                    o.send(new Outbound.BankUpdate(1, WorldEntry.safeItemId(w.world, o, gone.id, gone.noted), 0));
                    o.shop = shop;
                    o.send(Shops.shopOpen(w.world, o, shop));
                }
                case 5 -> {
                    o.accessingBank = false;
                    o.send(new Outbound.Built(203, new byte[0]));
                    shop.getShopItem(0).amount = 7;
                    shop.getShopItem(2).amount = 600;
                    o.send(Shops.shopOpen(w.world, o, shop));
                }
                case 6 -> {
                    o.shop = null;
                    o.send(new Outbound.Built(137, new byte[0]));
                    between(o.trade, wren.trade);
                    o.send(new Outbound.TradeWindow(wren.index));
                    wren.trade.offer.add(new Item(LOGS, 1, false, false));
                    wren.trade.offer.add(new Item(LOBSTER, 4, true, false));
                    o.trade.offer.add(new Item(COINS, 100, false, false));
                    o.send(new Outbound.TradeItems(offered(wren.trade.offer), shown(o.trade.offer), notes));
                    wren.trade.accepted = true;
                    o.send(new Outbound.TradeAccept(true, true));
                }
                case 7 -> {
                    o.trade.accepted = true;
                    o.send(new Outbound.TradeAccept(false, true));
                    o.send(new Outbound.TradeConfirm(wren.username, shown(wren.trade.offer), notes, shown(o.trade.offer), notes));
                }
                case 8 -> {
                    o.trade.resetAll();
                    between(o.duel, wren.duel);
                    o.send(new Outbound.DuelWindow(wren.index));
                    wren.duel.offer.add(new Item(LOBSTER, 2, true, false));
                    wren.duel.offer.add(new Item(ARROWS, 40_000, false, false));
                    o.send(new Outbound.DuelOpponentItems(offered(wren.duel.offer), notes));
                    o.duel.options[0] = true;
                    o.duel.options[3] = true;
                    o.send(new Outbound.DuelSettings(o.duel.options.clone()));
                    wren.duel.accepted = true;
                    o.send(new Outbound.DuelAccept(true, true));
                }
                case 9 -> {
                    o.duel.offer.add(new Item(COINS, 25, false, false));
                    o.duel.accepted = true;
                    o.send(new Outbound.DuelAccept(false, true));
                    o.send(new Outbound.DuelConfirm(wren.username, shown(wren.duel.offer), shown(o.duel.offer), notes,
                            o.duel.options.clone()));
                    o.menuHandler = menu("Talk", "Trade", "Leave");
                    o.send(new Outbound.Menu(List.of(o.menuHandler.getOptions())));
                }
                case 10 -> {
                    o.duel.resetAll();
                    o.menuHandler = null;
                    o.send(new Outbound.Built(252, new byte[0]));
                    o.sleeping = true;
                    o.sleepStateFatigue = o.fatigue;
                    o.send(new Outbound.Built(117, new byte[] {1, 2, 3}));
                    tracked.put("wrongWord", false);
                    o.sleepStateFatigue = 70_000;
                    o.send(new Outbound.SleepFatigue(o.sleepStateFatigue, Sleep.fatigueBytes(o.sleepStateFatigue)));
                    o.send(new Outbound.Built(194, new byte[0]));
                    tracked.put("wrongWord", sent(194));
                }
                case 11 -> {
                    o.sleeping = false;
                    o.send(new Outbound.StopSleep());
                    tracked.put("wrongWord", false);
                    o.send(new Outbound.Built(203, new byte[0]));
                    o.send(new Outbound.Built(83, new byte[0]));
                    tracked.put("deaths", (int) tracked.get("deaths") + (sent(83) ? 1 : 0));
                    o.send(new Outbound.CantLogout());
                    tracked.put("cantLogout", (int) tracked.get("cantLogout") + (sent(183) ? 1 : 0));
                    o.sendOnTutorial(false);
                    o.sendOnBlackHole(true);
                    Parties.sendParty(w.world, o);
                    o.send(new Outbound.PartyInvitation("Wren", "Pals"));
                    o.party = null;
                    o.send(new Outbound.PartyLeave());
                }
                case 12 -> {
                    o.send(new Outbound.LogoutConfirm());
                    tracked.put("loggedOut", Codecs.generator(o.profile.family(), w.world).opcode(new Outbound.LogoutConfirm()) >= 0);
                }
                default -> throw new IllegalStateException("tick " + t);
            }
        }

        /** {@code name}'s friend update, as the friend list has it now. */
        void friend(String name) {
            for (Outbound.FriendUpdate u : w.friends.friendList(owner).friends()) {
                if (u.name().equalsIgnoreCase(name)) {
                    owner.send(u);
                }
            }
        }

        /** An ignored player renamed, as Friends.renamed tells the lister whose client is sent 237. */
        private void renamedIgnore(String former, String name) {
            long oldHash = Logins.usernameToHash(former);
            long newHash = Logins.usernameToHash(name);
            owner.ignores.remove(Long.valueOf(oldHash));
            owner.ignores.add(newHash);
            owner.ignoreFormerHashes.put(newHash, oldHash);
            owner.send(new Outbound.IgnoreRenamed(name, former, true));
        }

        private void ignore(String name) {
            long hash = Logins.usernameToHash(name);
            owner.ignores.add(hash);
            owner.ignoreFormerHashes.put(hash, hash);
        }

        /** Inventory slot {@code i} as {@code sendInventoryUpdateItem} sends it. */
        private void slot(int i) {
            if (owner.profile.inventorySlotUpdates()) {
                owner.send(new Outbound.InventoryUpdateItem(i, w.entry.shown(owner, owner.inventory.get(i))));
            } else {
                w.entry.sendInventory(owner);
            }
        }

        private void bank(int i) {
            Item b = owner.bank.get(i);
            owner.send(new Outbound.BankUpdate(i, WorldEntry.safeItemId(w.world, owner, b.id, b.noted), b.amount));
        }

        private void message(int type, String text, String sender) {
            owner.send(sender == null ? new Outbound.ServerMessage(0, type, text) : new Outbound.ServerMessageFrom(0, type, text, sender));
            if (sent(131)) {
                ClientProfile.Family f = owner.profile.family();
                boolean typed = f == ClientProfile.Family.CUSTOM || f == ClientProfile.Family.R235;
                messages.add(Arrays.asList(typed ? type : null, typed || type != QUEST ? text : "@que@" + text, typed ? sender : null));
            }
        }

        /** A private message from {@code name}, as its client is sent one: type 1, the line, the sender. */
        private void privateFrom(String name, String text) {
            owner.send(new Outbound.PrivateMessage(name, name, 0, 0, text, 1, 0));
            if (sent(120)) {
                privates.add(Arrays.asList(1, text, name));
            }
        }

        /** The owner's own private message to {@code name}, as its client is told it went: type 2, the line, the recipient. */
        private void privateTo(String name, String text) {
            owner.send(new Outbound.PrivateMessageSent(name, text));
            if (sent(87)) {
                privates.add(Arrays.asList(2, text, name));
            }
        }

        private void box(boolean big, String text) {
            owner.send(new Outbound.Box(big, text));
            if (sent(big ? 222 : 89)) {
                tracked.put("box", List.of(text, big ? 1 : 0));
            }
        }

        private void between(fastrsc.server.model.player.Trade mine, fastrsc.server.model.player.Trade theirs) {
            mine.recipient = wren;
            mine.active = true;
            theirs.recipient = owner;
            theirs.active = true;
        }

        private void between(fastrsc.server.model.player.Duel mine, fastrsc.server.model.player.Duel theirs) {
            mine.recipient = wren;
            mine.active = true;
            theirs.recipient = owner;
            theirs.active = true;
        }

        /** The other side's offer as the owner is shown it. */
        private List<Outbound.Offered> offered(List<Item> offer) {
            List<Outbound.Offered> out = new ArrayList<>();
            for (Item i : offer) {
                out.add(new Outbound.Offered(WorldEntry.safeItemId(w.world, owner, i.id, i.noted), i.amount, i.noted));
            }
            return out;
        }

        private static List<Outbound.Offered> shown(List<Item> offer) {
            List<Outbound.Offered> out = new ArrayList<>();
            for (Item i : offer) {
                out.add(new Outbound.Offered(i.id, i.amount, i.noted));
            }
            return out;
        }

        private static MenuHandler menu(String... options) {
            return new MenuHandler() {
                @Override
                public String[] getOptions() {
                    return options.clone();
                }

                @Override
                public String getOption(int index) {
                    return options[index];
                }

                @Override
                public void handleReply(int option, String reply) {}
            };
        }
    }

    /** A friend online on another world of the deployment. */
    private record Elsewhere(String username, Backbone.World world) implements Peer {
        @Override
        public long usernameHash() {
            return Logins.usernameToHash(username);
        }

        @Override
        public String formerName() {
            return "";
        }

        @Override
        public int blockPrivate() {
            return 0;
        }

        @Override
        public boolean friendsWith(long usernameHash) {
            return true;
        }

        @Override
        public boolean ignoring(long usernameHash) {
            return false;
        }

        @Override
        public boolean isMod() {
            return false;
        }

        @Override
        public boolean hasElevatedPrivileges() {
            return false;
        }

        @Override
        public int icon() {
            return 0;
        }

        @Override
        public int index() {
            return -1;
        }
    }
}
