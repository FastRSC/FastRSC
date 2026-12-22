package fastrsc.server.protocol;

import fastrsc.server.protocol.Inbound.Op;
import fastrsc.server.protocol.Inbound.Point;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/**
 * A custom client's packet, as the custom parser read it, into the hosted command that {@link HostedDecoder} reads into
 * the same record in the same parse state (docs/hosted-engine.md §4): what a replay that plays a recorded custom
 * connection as a seat sends in its place. A deliberate deviation (design §2, D-hosted-engine).
 */
public final class HostedEncoder {

    private HostedEncoder() {}

    /**
     * The command, its kind then its fields, that reads into {@code in} under {@code c}; null where none does: an op no
     * command makes, or a field no command carries (a line that is not UTF-8, a sleep word's other delay).
     */
    public static byte[] command(Inbound in, ParseContext c) {
        Out o = new Out();
        boolean made = switch (in) {
            case Inbound.NoPayload n -> switch (n.op()) {
                case HEARTBEAT -> o.kind(HostedDecoder.HEARTBEAT);
                case LOGOUT -> o.kind(HostedDecoder.LOGOUT);
                case CONFIRM_LOGOUT -> o.kind(HostedDecoder.CONFIRM_LOGOUT);
                case SKIP_TUTORIAL -> o.kind(HostedDecoder.SKIP_TUTORIAL);
                case ON_BLACK_HOLE -> o.kind(HostedDecoder.LEAVE_BLACK_HOLE);
                default -> false;
            };
            case Inbound.Walk w -> walk(o, w);
            case Inbound.TargetPosition t -> t.op() == Op.GROUND_ITEM_TAKE && o.kind(HostedDecoder.TAKE) && o.point(t.coordinate())
                    && o.u16(t.itemId());
            case Inbound.MenuOption m -> o.kind(HostedDecoder.ANSWER) && o.u8(m.option());
            case Inbound.CombatStyle s -> o.kind(HostedDecoder.COMBAT_STYLE) && o.u8(s.style());
            case Inbound.Sleep s -> sleepWord(o, s);
            case Inbound.TargetMob t -> switch (t.op()) {
                case NPC_TALK_TO -> o.kind(HostedDecoder.NPC_TALK);
                case NPC_COMMAND -> o.kind(HostedDecoder.NPC_COMMAND);
                case NPC_COMMAND2 -> o.kind(HostedDecoder.NPC_COMMAND2);
                case NPC_ATTACK -> o.kind(HostedDecoder.NPC_ATTACK);
                case PLAYER_ATTACK -> o.kind(HostedDecoder.PLAYER_ATTACK);
                case PLAYER_FOLLOW -> o.kind(HostedDecoder.PLAYER_FOLLOW);
                default -> false;
            } && o.u16(t.serverIndex());
            case Inbound.ItemOnMob m -> switch (m.op()) {
                case NPC_USE_ITEM -> o.kind(HostedDecoder.NPC_USE_ITEM);
                case PLAYER_USE_ITEM -> o.kind(HostedDecoder.PLAYER_USE_ITEM);
                default -> false;
            } && o.u16(m.serverIndex()) && o.u16(m.slotIndex());
            case Inbound.Spell s -> spell(o, s, c);
            case Inbound.TargetObject t -> switch (t.op()) {
                case OBJECT_COMMAND -> o.kind(HostedDecoder.OBJECT_COMMAND) && o.point(t.coordObject());
                case OBJECT_COMMAND2 -> o.kind(HostedDecoder.OBJECT_COMMAND2) && o.point(t.coordObject());
                case INTERACT_WITH_BOUNDARY -> o.kind(HostedDecoder.BOUNDARY_COMMAND) && o.point(t.coordObject()) && o.u8(t.direction());
                case INTERACT_WITH_BOUNDARY2 -> o.kind(HostedDecoder.BOUNDARY_COMMAND2) && o.point(t.coordObject()) && o.u8(t.direction());
                default -> false;
            };
            case Inbound.ItemOnObject i -> switch (i.op()) {
                case USE_ITEM_ON_SCENERY -> o.kind(HostedDecoder.OBJECT_USE_ITEM) && o.point(i.coordObject()) && o.u16(i.slotID());
                case USE_WITH_BOUNDARY -> o.kind(HostedDecoder.BOUNDARY_USE_ITEM) && o.point(i.coordObject()) && o.u8(i.direction())
                        && o.u16(i.slotID()) && o.u16(i.itemID());
                default -> false;
            };
            case Inbound.ItemOnGroundItem g -> o.kind(HostedDecoder.GROUND_USE_ITEM) && o.point(g.groundItemCoord()) && o.u16(g.slotIndex())
                    && o.u16(g.groundItemId());
            case Inbound.ItemOnItem i -> o.kind(HostedDecoder.ITEM_USE_ITEM) && o.u16(i.slotIndex1()) && o.u16(i.slotIndex2());
            case Inbound.ItemCommand i -> switch (i.op()) {
                case ITEM_COMMAND -> o.kind(HostedDecoder.ITEM_COMMAND) && o.u16(i.index()) && o.u32(i.amount()) && o.u16(i.realIndex())
                        && o.u8(i.commandIndex());
                // Without drop amounts the record's worn item's id is the amount's high half.
                case ITEM_DROP -> o.kind(HostedDecoder.ITEM_DROP) && o.u16(i.index())
                        && (c.wantDropX() ? o.u32(i.amount()) && o.u16(i.realIndex()) : o.u32(i.realIndex() << 16 | 1) && o.u16(0));
                default -> false;
            };
            case Inbound.Equip e -> switch (e.op()) {
                case ITEM_EQUIP_FROM_INVENTORY -> o.kind(HostedDecoder.EQUIP) && o.u16(e.slotIndex());
                case ITEM_UNEQUIP_FROM_INVENTORY -> o.kind(HostedDecoder.UNEQUIP) && o.u16(e.slotIndex());
                case ITEM_UNEQUIP_FROM_EQUIPMENT -> o.kind(HostedDecoder.REMOVE_WORN) && o.u8(e.slotIndex());
                case ITEM_EQUIP_FROM_BANK -> o.kind(HostedDecoder.BANK_WEAR) && o.u16(e.slotIndex());
                case ITEM_REMOVE_TO_BANK -> o.kind(HostedDecoder.BANK_DEPOSIT_WORN_ITEM) && o.u8(e.slotIndex());
                default -> false;
            };
            case Inbound.Prayer p -> switch (p.op()) {
                case PRAYER_ACTIVATED -> o.kind(HostedDecoder.PRAYER_ON);
                case PRAYER_DEACTIVATED -> o.kind(HostedDecoder.PRAYER_OFF);
                default -> false;
            } && o.u8(p.prayerID());
            case Inbound.Bank b -> switch (b.op()) {
                case BANK_CLOSE -> o.kind(HostedDecoder.BANK_CLOSE);
                case BANK_WITHDRAW -> o.kind(HostedDecoder.BANK_WITHDRAW) && o.u16(b.catalogID()) && o.u32(b.amount()) && o.u8(b.noted() ? 1 : 0);
                case BANK_DEPOSIT -> o.kind(HostedDecoder.BANK_DEPOSIT) && o.u16(b.catalogID()) && o.u32(b.amount());
                case BANK_DEPOSIT_ALL_FROM_INVENTORY -> o.kind(HostedDecoder.BANK_DEPOSIT_INVENTORY);
                case BANK_DEPOSIT_ALL_FROM_EQUIPMENT -> o.kind(HostedDecoder.BANK_DEPOSIT_WORN);
                case BANK_SAVE_PRESET -> o.kind(HostedDecoder.BANK_SAVE_PRESET) && o.u16(b.presetSlot());
                case BANK_LOAD_PRESET -> o.kind(HostedDecoder.BANK_LOAD_PRESET) && o.u16(b.presetSlot());
                default -> false;
            };
            case Inbound.Options x -> options(o, x);
            case Inbound.Shop s -> switch (s.op()) {
                case SHOP_CLOSE -> o.kind(HostedDecoder.SHOP_CLOSE);
                case SHOP_BUY -> o.kind(HostedDecoder.SHOP_BUY) && o.u16(s.catalogID()) && o.u16(s.stockAmount()) && o.u16(s.amount());
                case SHOP_SELL -> o.kind(HostedDecoder.SHOP_SELL) && o.u16(s.catalogID()) && o.u16(s.stockAmount()) && o.u16(s.amount());
                default -> false;
            };
            case Inbound.PlayerTrade t -> switch (t.op()) {
                case PLAYER_INIT_TRADE_REQUEST -> o.kind(HostedDecoder.TRADE_REQUEST) && o.u16(t.targetPlayerID());
                case PLAYER_ACCEPTED_INIT_TRADE_REQUEST -> o.kind(HostedDecoder.TRADE_ACCEPT);
                case PLAYER_ACCEPTED_TRADE -> o.kind(HostedDecoder.TRADE_CONFIRM);
                case PLAYER_DECLINED_TRADE -> o.kind(HostedDecoder.TRADE_DECLINE);
                case PLAYER_ADDED_ITEMS_TO_TRADE_OFFER -> o.kind(HostedDecoder.TRADE_OFFER)
                        && o.offer(t.tradeCount(), t.tradeCatalogIDs(), t.tradeAmounts(), t.tradeNoted());
                default -> false;
            };
            case Inbound.PlayerDuel d -> switch (d.op()) {
                case PLAYER_DUEL -> o.kind(HostedDecoder.DUEL_REQUEST) && o.u16(d.targetPlayerID());
                case DUEL_FIRST_SETTINGS_CHANGED -> o.kind(HostedDecoder.DUEL_RULES) && o.u8(d.disallowRetreat()) && o.u8(d.disallowMagic())
                        && o.u8(d.disallowPrayer()) && o.u8(d.disallowWeapons());
                case DUEL_OFFER_ITEM -> o.kind(HostedDecoder.DUEL_OFFER)
                        && o.offer(d.duelCount(), d.duelCatalogIDs(), d.duelAmounts(), d.duelNoted());
                case DUEL_FIRST_ACCEPTED -> o.kind(HostedDecoder.DUEL_ACCEPT);
                case DUEL_SECOND_ACCEPTED -> o.kind(HostedDecoder.DUEL_CONFIRM);
                case DUEL_DECLINED -> o.kind(HostedDecoder.DUEL_DECLINE);
                default -> false;
            };
            // Opcode 197 with no duel to decline.
            case Inbound.SecuritySettings s -> s.op() == Op.CHANGE_RECOVERY_REQUEST && !c.duelDeclinable()
                    && o.kind(HostedDecoder.DUEL_DECLINE);
            case Inbound.Chat m -> o.kind(HostedDecoder.CHAT) && o.str(m.message());
            case Inbound.Command m -> o.kind(HostedDecoder.COMMAND) && o.line(m.command());
            case Inbound.Friend f -> switch (f.op()) {
                case SOCIAL_SEND_PRIVATE_MESSAGE -> o.kind(HostedDecoder.PRIVATE_MESSAGE) && o.line(f.player()) && o.str(f.message());
                case SOCIAL_ADD_FRIEND -> o.kind(HostedDecoder.FRIEND_ADD) && o.line(f.player());
                case SOCIAL_REMOVE_FRIEND -> o.kind(HostedDecoder.FRIEND_REMOVE) && o.nullLine(f.player(), "");
                case SOCIAL_ADD_IGNORE -> o.kind(HostedDecoder.IGNORE_ADD) && o.line(f.player());
                case SOCIAL_REMOVE_IGNORE -> o.kind(HostedDecoder.IGNORE_REMOVE) && o.nullLine(f.player(), "");
                case SOCIAL_ADD_DELAYED_IGNORE -> o.kind(HostedDecoder.IGNORE_ADD_DELAYED) && o.line(f.player());
                default -> false;
            };
            case Inbound.PrivacySettings p -> o.kind(HostedDecoder.PRIVACY) && o.u8(p.blockChat()) && o.u8(p.blockPrivate())
                    && o.u8(p.blockTrade()) && o.u8(p.blockDuel());
            case Inbound.GameSetting g -> o.kind(HostedDecoder.GAME_SETTING) && o.u8(g.index()) && o.u8(g.value());
            case Inbound.PlayerAppearance a -> o.kind(HostedDecoder.APPEARANCE) && o.u8(a.headRestrictions()) && o.u8(a.headType())
                    && o.u8(a.bodyType()) && o.u8(a.mustEqual2()) && o.u8(a.hairColour()) && o.u8(a.topColour()) && o.u8(a.trouserColour())
                    && o.u8(a.skinColour()) && o.u8(a.ironmanMode()) && o.u8(a.isOneXp());
            default -> false;
        };
        if (!made) {
            return null;
        }
        byte[] out = o.b.toByteArray();
        // A record a field cannot carry (out of a field's range, a text the client never writes) is no command's.
        byte[] fields = Arrays.copyOfRange(out, 1, out.length);
        try {
            Inbound back = HostedDecoder.INSTANCE.decode(new fastrsc.server.net.Frame(out[0] & 0xFF, fields, out.length, true, fields.length,
                    null, false, true), c);
            return same(in, back) ? out : null;
        } catch (MalformedPacket e) {
            return null;
        }
    }

    private static boolean walk(Out o, Inbound.Walk w) {
        int kind = switch (w.op()) {
            case WALK_TO_POINT -> HostedDecoder.WALK;
            case WALK_TO_ENTITY -> HostedDecoder.WALK_TO_ENTITY;
            default -> 0;
        };
        if (kind == 0 || w.steps().size() > 255) {
            return false;
        }
        o.kind(kind);
        o.point(w.firstStep());
        o.u8(w.steps().size());
        for (Point p : w.steps()) {
            o.u8(p.x());
            o.u8(p.y());
        }
        return true;
    }

    private static boolean spell(Out o, Inbound.Spell s, ParseContext c) {
        return switch (s.op()) {
            case CAST_ON_NPC -> o.kind(HostedDecoder.NPC_CAST) && o.u16(s.spell()) && o.u16(s.targetIndex());
            case PLAYER_CAST_PVP -> o.kind(HostedDecoder.PLAYER_CAST) && o.u16(s.spell()) && o.u16(s.targetIndex());
            case CAST_ON_SCENERY -> o.kind(HostedDecoder.OBJECT_CAST) && o.u16(s.spell()) && o.point(s.targetCoord());
            case CAST_ON_LAND -> o.kind(HostedDecoder.LAND_CAST) && o.u16(s.spell()) && o.point(s.targetCoord());
            case CAST_ON_GROUND_ITEM -> o.kind(HostedDecoder.GROUND_CAST) && o.u16(s.spell()) && o.point(s.targetCoord())
                    && o.u16(s.targetIndex());
            case CAST_ON_SELF -> o.kind(HostedDecoder.SELF_CAST) && o.u16(s.spell());
            case CAST_ON_INVENTORY_ITEM -> c.loggedIn() && o.kind(HostedDecoder.ITEM_CAST) && o.u16(s.spell()) && o.u16(s.targetIndex());
            default -> false;
        };
    }

    private static boolean options(Out o, Inbound.Options x) {
        return switch (x.index()) {
            case 0 -> o.kind(HostedDecoder.BANK_CERT_MODE) && o.u8(x.value());
            case 1 -> o.kind(HostedDecoder.BANK_NOTE_MODE) && o.u8(x.value());
            case 2, 3, 4, 5 -> o.kind(HostedDecoder.ITEM_MOVE) && o.u8(x.index()) && o.u32(x.slot()) && o.u32(x.to());
            case 6 -> o.kind(HostedDecoder.CANCEL_BATCH);
            case 8 -> o.kind(HostedDecoder.BANK_PIN) && o.u8(x.value()) && o.line(x.pin() == null ? "" : x.pin());
            case 10 -> o.kind(HostedDecoder.AUCTION) && o.u8(x.value()) && o.u32(x.id()) && o.u32(x.amount()) && o.u32(x.price());
            default -> false;
        };
    }

    /** The word, its delay byte the client's. */
    private static boolean sleepWord(Out o, Inbound.Sleep s) {
        return s.op() == Op.SLEEPWORD_ENTERED && s.sleepWord().length() >= 2 && s.sleepWord().charAt(0) == 1 && o.kind(HostedDecoder.SLEEP_WORD)
                && o.nullLine(s.sleepWord().substring(1), "");
    }

    /** Whether two records are equal, an offer's arrays by content: no reflection, for the browser world. */
    private static boolean same(Inbound a, Inbound b) {
        return switch (a) {
            case Inbound.PlayerTrade x when b instanceof Inbound.PlayerTrade y -> x.op() == y.op() && x.targetPlayerID() == y.targetPlayerID()
                    && x.tradeCount() == y.tradeCount() && Arrays.equals(x.tradeCatalogIDs(), y.tradeCatalogIDs())
                    && Arrays.equals(x.tradeAmounts(), y.tradeAmounts()) && Arrays.equals(x.tradeNoted(), y.tradeNoted())
                    && x.tradeAccepted() == y.tradeAccepted();
            case Inbound.PlayerDuel x when b instanceof Inbound.PlayerDuel y -> x.op() == y.op() && x.targetPlayerID() == y.targetPlayerID()
                    && x.duelCount() == y.duelCount() && Arrays.equals(x.duelCatalogIDs(), y.duelCatalogIDs())
                    && Arrays.equals(x.duelAmounts(), y.duelAmounts()) && Arrays.equals(x.duelNoted(), y.duelNoted())
                    && x.disallowRetreat() == y.disallowRetreat() && x.disallowMagic() == y.disallowMagic()
                    && x.disallowPrayer() == y.disallowPrayer() && x.disallowWeapons() == y.disallowWeapons();
            // Opcode 197's record carries no fields.
            case Inbound.SecuritySettings x when b instanceof Inbound.SecuritySettings y -> x.op() == y.op() && x.passwords() == null
                    && y.passwords() == null && x.questions() == null && y.questions() == null && x.answers() == null && y.answers() == null
                    && x.details() == null && y.details() == null;
            default -> a.equals(b);
        };
    }

    /** The command's bytes; each write answers true, so a record's fields chain with {@code &&}. */
    private static final class Out {
        final ByteArrayOutputStream b = new ByteArrayOutputStream();

        boolean kind(int k) {
            return u8(k);
        }

        boolean u8(int v) {
            b.write(v);
            return true;
        }

        boolean u16(int v) {
            b.write(v >> 8);
            b.write(v);
            return true;
        }

        boolean u32(int v) {
            return u16(v >>> 16) && u16(v);
        }

        boolean point(Point p) {
            return p != null && u16(p.x()) && u16(p.y());
        }

        boolean str(String s) {
            byte[] x = s.getBytes(StandardCharsets.UTF_8);
            if (x.length > 0xFFFF) {
                return false;
            }
            u16(x.length);
            b.writeBytes(x);
            return true;
        }

        /** A line as the parser read it, each byte a char: its bytes, which the client wrote as UTF-8. */
        boolean line(String s) {
            byte[] x = new byte[s.length()];
            for (int i = 0; i < x.length; i++) {
                x[i] = (byte) s.charAt(i);
            }
            return str(new String(x, StandardCharsets.UTF_8));
        }

        /** A name the client wrote between zeros, each char as its byte, read back after {@code before}. */
        boolean nullLine(String s, String before) {
            if (!s.startsWith(before + '\0') || !s.endsWith("\0") || s.length() < before.length() + 2) {
                return false;
            }
            String inner = s.substring(before.length() + 1, s.length() - 1);
            StringBuilder t = new StringBuilder(inner.length());
            for (int i = 0; i < inner.length(); i++) {
                t.append(ChatCipher.clientChar(inner.charAt(i) & 0xFF));
            }
            return str(t.toString());
        }

        boolean offer(int n, int[] ids, int[] amounts, boolean[] noted) {
            if (n < 0 || n > Byte.MAX_VALUE || ids == null || ids.length != n) {
                return false;
            }
            u8(n);
            for (int i = 0; i < n; i++) {
                u16(ids[i]);
                u32(amounts[i]);
                u8(noted[i] ? 1 : 0);
            }
            return true;
        }
    }
}
