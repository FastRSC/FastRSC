package fastrsc.server.digest;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.util.Map;

/** The per-player categories 0 to 8 of digest v2 (record/replay §10.6), field by field. */
final class PlayerFields {

    private static final int CACHE_INT = 0;
    private static final int CACHE_STRING = 1;
    private static final int CACHE_BOOLEAN = 2;
    private static final int CACHE_LONG = 3;
    private static final int CACHE_OTHER = 4;

    private PlayerFields() {}

    static void write(int category, Player p, GameWorld world, Fields o) {
        o.str("key", p.username);
        switch (category) {
            case Digest.PLAYERS_POS -> {
                o.num("index", p.index);
                o.num("x", p.x);
                o.num("y", p.y);
                o.num("direction", p.sprite);
            }
            case Digest.PLAYERS_STATS -> {
                o.list("skills", p.level.length);
                for (int i = 0; i < p.level.length; i++) {
                    o.item();
                    o.num("current", p.level[i]);
                    o.num("max", p.maxLevel[i]);
                    o.num("xp", p.xp[i]);
                    o.close();
                }
                o.close();
            }
            case Digest.PLAYERS_VITALS -> {
                o.num("fatigue", p.fatigue);
                o.num("combatStyle", p.combatStyle);
                long bits = 0;
                for (int i = 0; i < p.prayers.length; i++) {
                    if (p.prayers[i]) {
                        bits |= 1L << i;
                    }
                }
                o.num("prayers", bits);
                o.num("skullMs", (p.skulled() ? Math.max(0, p.skullEvent.ticksBeforeRun()) : 0) * (long) world.gameTick);
                o.num("poison", fastrsc.server.combat.Poison.currentPower(p));
            }
            case Digest.PLAYERS_INV -> {
                o.list("slots", p.inventory.size());
                for (Item item : p.inventory) {
                    o.item();
                    o.num("id", item.id);
                    o.num("amount", item.amount);
                    o.bool("noted", item.noted);
                    o.bool("wielded", item.wielded);
                    o.close();
                }
                o.close();
            }
            case Digest.PLAYERS_WORN -> {
                o.list("slots", Player.EQUIPMENT_SLOTS);
                for (Item item : p.equipment) {
                    o.item();
                    o.num("id", item == null ? -1 : item.id);
                    o.num("amount", item == null ? 0 : item.amount);
                    o.close();
                }
                o.close();
            }
            case Digest.PLAYERS_BANK -> {
                o.list("slots", p.bank.size());
                for (Item item : p.bank) {
                    o.item();
                    o.num("id", item.id);
                    o.num("amount", item.amount);
                    o.close();
                }
                o.close();
                if (world.config.custom().wantBankPresets()) {
                    o.list("presets", 2);
                    for (int k = 0; k < Player.BANK_PRESETS; k++) {
                        o.item();
                        preset("inventory", p.presetInventory[k], o);
                        preset("equipment", p.presetEquipment[k], o);
                        o.close();
                    }
                    o.close();
                }
            }
            case Digest.PLAYERS_PROGRESS -> {
                pairs("quests", "stage", p.quests, o);
                o.num("questPoints", p.questPoints);
                pairs("kills", "count", p.kills, o);
            }
            case Digest.PLAYERS_CACHE -> {
                Map<String, Object> cache = upstreams(p);
                int live = 0;
                for (Object v : cache.values()) {
                    if (v != null) {
                        live++;
                    }
                }
                o.list("cache", live);
                for (Map.Entry<String, Object> e : cache.entrySet()) {
                    Object v = e.getValue();
                    if (v == null) {
                        continue;
                    }
                    o.item();
                    o.str("key", e.getKey());
                    switch (v) {
                        case Integer i -> {
                            o.num("type", CACHE_INT);
                            o.num("value", i);
                        }
                        case String s -> {
                            o.num("type", CACHE_STRING);
                            o.str("value", s);
                        }
                        case Boolean b -> {
                            o.num("type", CACHE_BOOLEAN);
                            o.bool("value", b);
                        }
                        case Long l -> {
                            o.num("type", CACHE_LONG);
                            o.num("value", l);
                        }
                        default -> {
                            o.num("type", CACHE_OTHER);
                            o.str("value", v.toString());
                        }
                    }
                    o.close();
                }
                o.close();
            }
            case Digest.PLAYERS_INTERACTION -> {
                o.bool("busy", p.busy);
                o.bool("inCombat", p.inCombat());
                mob("opponentKind", "opponentIndex", p.opponent, o);
                o.bool("bank", p.accessingBank);
                o.bool("shop", p.shop != null);
                o.bool("trade", p.trade.active);
                o.num("tradePartner", p.trade.recipient == null ? -1 : p.trade.recipient.index);
                o.bool("duel", p.duel.active);
                o.num("duelPartner", p.duel.recipient == null ? -1 : p.duel.recipient.index);
                // Reference Digest.java:605-623: the open menu's options. The older menu kind is never open (TaskPlugin's, dead upstream).
                String[] options = p.menuHandler == null ? null : p.menuHandler.getOptions();
                o.list("menu", options == null ? 0 : options.length);
                if (options != null) {
                    for (String option : options) {
                        o.optStr(null, option);
                    }
                }
                o.close();
                o.bool("sleeping", p.sleeping);
                mob("followingKind", "followingIndex", p.isFollowing() ? p.following : null, o);
            }
            default -> throw new IllegalArgumentException("not a player category: " + category);
        }
    }

    /** A mob as the digest names it: kind 0 none, 1 player, 2 NPC, and its server index. */
    static void mob(String kind, String index, fastrsc.server.model.Mob m, Fields o) {
        o.num(kind, m == null ? 0 : m.isPlayer() ? 1 : 2);
        o.num(index, m == null ? -1 : m instanceof fastrsc.server.model.player.Player p ? p.index : ((fastrsc.server.model.Npc) m).index);
    }

    /** A preset's slots; an empty one, null here, is written as (-1, 0, false). */
    private static void preset(String name, Item[] slots, Fields o) {
        o.list(name, slots.length);
        for (Item item : slots) {
            o.item();
            o.num("id", item == null ? -1 : item.id);
            o.num("amount", item == null ? 0 : item.amount);
            o.bool("noted", item != null && item.noted);
            o.close();
        }
        o.close();
    }

    private static void pairs(String name, String value, Map<Integer, Integer> map, Fields o) {
        o.list(name, map.size());
        for (Map.Entry<Integer, Integer> e : map.entrySet()) {
            o.item();
            o.num("id", e.getKey());
            o.num(value, e.getValue());
            o.close();
        }
        o.close();
    }

    /**
     * The player's cache as upstream's holds it: with the user's mutes, without the crossing record
     * ({@code PlayerCache.RESUMABLE_CROSSING}).
     */
    private static Map<String, Object> upstreams(Player p) {
        Map<String, Object> cache = withMutes(p);
        if (!cache.containsKey(fastrsc.server.model.player.PlayerCache.RESUMABLE_CROSSING)) {
            return cache;
        }
        Map<String, Object> out = new java.util.TreeMap<>(cache);
        out.remove(fastrsc.server.model.player.PlayerCache.RESUMABLE_CROSSING);
        return out;
    }

    /**
     * The player's cache as the reference's holds it: with the user's mutes under their keys, which upstream's cache
     * keeps (Player.java:1346-1376), sorted as the cache's keys are.
     */
    private static Map<String, Object> withMutes(Player p) {
        fastrsc.server.persist.CharacterStore.UserFlags f = p.flags;
        if (f.muteExpires() == null && f.globalMute() == null && f.shadowMute() == null) {
            return p.cache;
        }
        Map<String, Object> out = new java.util.TreeMap<>(p.cache);
        for (fastrsc.server.persist.CharacterStore.Flag k : java.util.List.of(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES,
                fastrsc.server.persist.CharacterStore.Flag.GLOBAL_MUTE, fastrsc.server.persist.CharacterStore.Flag.SHADOW_MUTE)) {
            Object v = f.get(k);
            if (v != null) {
                out.put(k.key, v);
            }
        }
        return out;
    }
}
