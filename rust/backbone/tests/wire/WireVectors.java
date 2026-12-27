import fastrsc.backbone.bus.Message;
import fastrsc.backbone.social.Wire;
import fastrsc.server.market.AuctionNews;
import fastrsc.server.market.AuctionStore;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.player.WordFilter;
import fastrsc.server.social.ClanOp;
import fastrsc.server.social.MapSession;
import fastrsc.server.social.Notice;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.staff.StaffEdit;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.function.Function;

/**
 * The Java side of rust/backbone/tests/wire.rs: {@code fastrsc.backbone.social.Wire}'s bytes for a set of values of every
 * message kind, written once into {@code vectors.tsv} beside this file, which the Rust test reads. Run on the server's
 * jar: {@code java -cp fastrsc-server.jar WireVectors.java <out file>}.
 *
 * <p>Each line is tab-separated, its first field what it is:
 *
 * <ul>
 *   <li>{@code vector <kind> <name> <hex> <extra>}: the value the Rust test names {@code name}, as Java writes it; the
 *       Rust test writes the same bytes and reads them back as the value. {@code extra}: a notice's recipient and
 *       subject, a map message's destination and kind, else {@code -}.
 *   <li>{@code decode <kind> <name> <hex> <hex>}: bytes Java's reader takes (an older server's, with a field it did not
 *       write yet; a looser encoding), and what Java writes of what it read.
 *   <li>{@code nulls <kind> <name> <hex> <hex>}: as {@code decode}, of a value with a null string where the Rust
 *       engine's record holds text.
 *   <li>{@code refused <kind> <name> <hex> <exception>}: bytes Java's reader refuses, and what it throws: the class, a
 *       space, its message.
 *   <li>{@code unwritable <kind> <name> - <exception>}: a value the Rust test names, which Java refuses to write.
 * </ul>
 */
public final class WireVectors {

    static final String NON_ASCII = "Zoë Ångström ñ € ÿ";
    static final String NUL = "a\u0000b\u0000";
    static final String SUPPLEMENTARY = "😀 𝄞 \uD83C\uDF89";
    static final String MIXED = "x\u0000é€😀ÿ";
    /** Past {@code writeUTF}'s 65,535 bytes: a listing's buyers. */
    static final String LONG = "é".repeat(35_000) + "😀;Buyer";
    /** {@code writeUTF}'s most: 65,535 bytes. */
    static final String UTF_MOST = "a".repeat(65_533) + "é";
    /** One byte past it. */
    static final String UTF_PAST = "é".repeat(32_768);

    static final HexFormat HEX = HexFormat.of();
    static final List<String> out = new ArrayList<>();

    public static void main(String[] args) throws Exception {
        presences();
        notices();
        accounts();
        clans();
        staff();
        auctions();
        maps();
        socials();
        older();
        nulls();
        refused();
        unwritable();
        List<String> lines = new ArrayList<>();
        lines.add("# Wire's bytes as the Java server writes and reads them: written once by rust/backbone/tests/wire/WireVectors.java"
                + " (java -cp <the server's fat jar> WireVectors.java <this file>), then frozen; rust/backbone/tests/wire.rs reads it.");
        lines.addAll(out);
        Files.write(Path.of(args[0]), lines, StandardCharsets.UTF_8);
        System.out.println(out.size() + " lines");
    }

    static String hex(byte[] b) {
        return HEX.formatHex(b);
    }

    static byte[] unhex(String s) {
        return HEX.parseHex(s);
    }

    /** A value's bytes, checked to read back as bytes that write the same. */
    static <T> void vector(String kind, String name, byte[] bytes, Function<byte[], T> read, Function<T, byte[]> write, String extra) {
        byte[] again = write.apply(read.apply(bytes));
        if (!Arrays.equals(bytes, again)) {
            throw new IllegalStateException(name + " does not read back as itself");
        }
        out.add(String.join("\t", "vector", kind, name, hex(bytes), extra));
    }

    static <T> void decode(String kind, String name, byte[] bytes, Function<byte[], T> read, Function<T, byte[]> write) {
        out.add(String.join("\t", "decode", kind, name, hex(bytes), hex(write.apply(read.apply(bytes)))));
    }

    static void refused(String kind, String name, byte[] bytes, Function<byte[], ?> read) {
        try {
            read.apply(bytes);
        } catch (RuntimeException e) {
            out.add(String.join("\t", "refused", kind, name, hex(bytes), e.getClass().getName() + " " + e.getMessage()));
            return;
        }
        throw new IllegalStateException(name + " was read");
    }

    static void unwritable(String kind, String name, Runnable write) {
        try {
            write.run();
        } catch (RuntimeException e) {
            out.add(String.join("\t", "unwritable", kind, name, "-", e.getClass().getName() + " " + e.getMessage()));
            return;
        }
        throw new IllegalStateException(name + " was written");
    }

    /** {@code b} with {@code n} bytes off its end. */
    static byte[] cut(byte[] b, int n) {
        return Arrays.copyOf(b, b.length - n);
    }

    static byte[] join(byte[]... parts) {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        for (byte[] p : parts) {
            o.writeBytes(p);
        }
        return o.toByteArray();
    }

    // ---- presence ----

    static void presence(String name, Wire.Presence p) {
        vector("presence", name, Wire.presence(p), Wire::presence, Wire::presence, "-");
    }

    static void presences() {
        presence("plain", new Wire.Presence(123_456_789_012_345L, 7, 1, 42, "One", "Alice", "", 0, false, false, 0, 5, new long[0],
                new long[0], true, 1));
        presence("every_field", new Wire.Presence(-1, Long.MAX_VALUE, 2, Long.MIN_VALUE, NON_ASCII, "Zoë", "Old😀", 1, true, true, -1,
                2047, new long[] {1, -2, Long.MAX_VALUE}, new long[] {Long.MIN_VALUE}, false, 2));
        presence("negative_byte_and_realm", new Wire.Presence(5, 0, -3, 0, NUL, SUPPLEMENTARY, MIXED, -1, false, true, Integer.MIN_VALUE,
                Integer.MAX_VALUE, new long[] {0}, new long[] {3, 2, 1}, true, -2));
        presence("empty_strings", new Wire.Presence(0, 0, 0, 0, "", "", "", 2, false, false, 0, 0, new long[0], new long[0], false, 0));
    }

    // ---- notices ----

    static void notice(String name, long to, Notice n) {
        vector("notice", name, Wire.notice(to, n), Wire::notice, x -> Wire.notice(to, x), "to=" + to + " subject=" + Wire.subject(n));
    }

    static void notices() {
        notice("logged_in", 0, new Notice.LoggedIn(99));
        notice("logged_in_negative", -5, new Notice.LoggedIn(Long.MIN_VALUE));
        notice("logged_out", 0, new Notice.LoggedOut(99, "Alice", "Al"));
        notice("logged_out_non_ascii", 12, new Notice.LoggedOut(-7, SUPPLEMENTARY, ""));
        notice("private_block_changed", 0, new Notice.PrivateBlockChanged(99, "Bob", "", 0));
        notice("private_block_changed_nul", 3, new Notice.PrivateBlockChanged(1, NUL, NON_ASCII, -1));
        notice("friend_update", 77, new Notice.FriendUpdate(12, "Ann", "Anne"));
        notice("friend_update_nulls", 77, new Notice.FriendUpdate(12, null, null));
        notice("friend_update_null_name", 78, new Notice.FriendUpdate(-12, null, "Former é"));
        notice("friend_update_null_former", 79, new Notice.FriendUpdate(13, "Ann😀", null));
        notice("private_message", 55, new Notice.PrivateMessage(1, "Alice", 2, MIXED, 3, 4));
        notice("private_message_empty", 56, new Notice.PrivateMessage(-1, "", -1, "", 0, 0));
        notice("global_message", 0, new Notice.GlobalMessage(Notice.Channel.GLOBAL, 5, "Mod Zoë", 2, 7, "hi 😀", false));
        notice("global_message_no_icon", 0, new Notice.GlobalMessage(Notice.Channel.GLOBAL, -5, "", 0, -1, NUL, false));
        notice("global_message_icon_max", 0,
                new Notice.GlobalMessage(Notice.Channel.GLOBAL, 6, NON_ASCII, Integer.MIN_VALUE, Integer.MAX_VALUE, "", false));
        notice("socials_friend_added", 9,
                new Notice.Socials(9, new Notice.SocialChange.FriendAdded(10, "Friend é", "Old 😀")));
        notice("socials_friend_removed", 9, new Notice.Socials(9, new Notice.SocialChange.FriendRemoved(-10)));
        notice("socials_ignore_added", 9, new Notice.Socials(9, new Notice.SocialChange.IgnoreAdded(11, 12)));
        notice("socials_delayed_ignore_added", 9,
                new Notice.Socials(9, new Notice.SocialChange.DelayedIgnoreAdded(11, 1_767_225_600_000L)));
        notice("socials_ignore_removed", 9, new Notice.Socials(9, new Notice.SocialChange.IgnoreRemoved(Long.MAX_VALUE)));
        notice("socials_privacy_changed", 9, new Notice.Socials(9, new Notice.SocialChange.PrivacyChanged(1, 1)));
        notice("socials_privacy_changed_negative", 0, new Notice.Socials(-9, new Notice.SocialChange.PrivacyChanged(3, -1)));
    }

    // ---- accounts, clans ----

    static void account(String name, Wire.Account a) {
        vector("account", name, Wire.account(a), Wire::account, Wire::account, "-");
    }

    static void accounts() {
        account("plain", new Wire.Account("radium", "Alice", "", 0));
        account("non_ascii", new Wire.Account("", NON_ASCII, "Ånd😀", 10));
        account("nul", new Wire.Account(NUL, "b", MIXED, -1));
        account("utf_most", new Wire.Account("radium", UTF_MOST, "", 3));
    }

    static void clan(String name, ClanOp op, boolean accepted, int clan, int version) {
        vector("clan", name, Wire.clan(new Wire.ClanMessage(op, accepted, clan, version)), Wire::clan, Wire::clan, "-");
    }

    static void clans() {
        clan("create", new ClanOp.Create(3, "Clan é", "TG", "Leader"), true, 3, 1);
        clan("create_refused", new ClanOp.Create(-1, "", NUL, SUPPLEMENTARY), false, 0, 0);
        clan("join", new ClanOp.Join(3, "Joiner", 1, 5), true, 3, 2);
        clan("join_no_icon", new ClanOp.Join(3, "Jöiner", 0, -1), false, 3, 2);
        clan("leave", new ClanOp.Leave(3, "Joiner 😀"), true, 3, Integer.MAX_VALUE);
        clan("rank", new ClanOp.Rank(3, "Leader", "Joiner", 2), true, 3, 4);
        clan("settings", new ClanOp.Settings(3, "Leader", 1, 2), false, 3, 5);
        clan("chat", new ClanOp.Chat(3, "Joiner", 4, 9, "hello 😀\u0000"), true, 3, 6);
        clan("chat_no_icon", new ClanOp.Chat(Integer.MIN_VALUE, "", -1, -1, NON_ASCII), true, -3, -6);
        vector("invite", "plain", Wire.clanInvite(new Wire.ClanInvite("Inviter", 1, "Invited")), Wire::clanInvite, Wire::clanInvite, "-");
        vector("invite", "non_ascii", Wire.clanInvite(new Wire.ClanInvite("é😀", -5, "")), Wire::clanInvite, Wire::clanInvite, "-");
        vector("note", "plain", Wire.clanNote(new Wire.ClanNote("To", 3, "text")), Wire::clanNote, Wire::clanNote, "-");
        vector("note", "negative_kind", Wire.clanNote(new Wire.ClanNote("ö", -1, SUPPLEMENTARY)), Wire::clanNote, Wire::clanNote, "-");
        vector("note", "nul", Wire.clanNote(new Wire.ClanNote(NUL, 127, MIXED)), Wire::clanNote, Wire::clanNote, "-");
    }

    // ---- staff orders ----

    static void staff(String name, String realm, StaffOrder o) {
        vector("staff", name, Wire.staff(new Wire.Staff(realm, o)), Wire::staff, Wire::staff, "-");
    }

    static final CharacterStore.UserFlags ALL_FLAGS = new CharacterStore.UserFlags(1_000L, -1L, true, true);

    static StaffOrder edit(StaffEdit e) {
        return new StaffOrder.CharacterEdit("req-1 é", 2, 3, 44, 55, "Alice", "Mod Zoë", 2, false, e);
    }

    static void staff() {
        staff("character_made", "radium", new StaffOrder.CharacterMade(7, "Alice", 0, "1.2.3.4", "5.6.7.8", 1_700_000_000_000L, 3,
                "radium"));
        staff("character_made_non_ascii", "kimchi", new StaffOrder.CharacterMade(-1, NON_ASCII, 10, "", "::1", 0, 1_000, "kimchi"));
        staff("ip_sanctioned", "", new StaffOrder.IpSanctioned(true, "1.2.3.4", -1, StaffOrder.Listed.ADDED, 5, 1));
        staff("ip_sanctioned_lifted", "", new StaffOrder.IpSanctioned(false, "::1", 0, StaffOrder.Listed.UNTOUCHED, 0, 0));
        staff("ip_sanctioned_removed", "radium",
                new StaffOrder.IpSanctioned(true, "10.0.0.1", 1_767_225_600_000L, StaffOrder.Listed.REMOVED, Long.MAX_VALUE, -2));
        staff("ip_sanctions_cleared", "", new StaffOrder.IpSanctionsCleared(true, 9));
        staff("ip_sanctions_reloaded", "", new StaffOrder.IpSanctionsReloaded(false, 3));
        staff("account_changed_kick", "radium", new StaffOrder.AccountChanged(
                new CharacterStore.AccountState(7, "Alice", "Al", 1, 3, 0, CharacterStore.UserFlags.NONE), null, 1, 9, true,
                List.of("You have been kicked"), 2, true, false, List.of(new StaffOrder.Held(3, 10), new StaffOrder.Held(4, 11))));
        staff("account_changed_flags", "", new StaffOrder.AccountChanged(
                new CharacterStore.AccountState(-8, NON_ASCII, "", 4, Long.MAX_VALUE, -1, ALL_FLAGS), "Old 😀", 0, 0, false,
                List.of(), 0, false, false, List.of()));
        staff("account_changed_log_out", "kimchi", new StaffOrder.AccountChanged(
                new CharacterStore.AccountState(9, "Bob", "", 0, 1, 1_767_225_600L, new CharacterStore.UserFlags(null, 5L, null, false)),
                "", 6, 77, true, List.of(MIXED, ""), 6, false, true, List.of()));
        staff("account_changed_held_no_kick", "radium", new StaffOrder.AccountChanged(
                new CharacterStore.AccountState(10, "Carl", "Karl", 2, 2, 0, new CharacterStore.UserFlags(3L, null, false, false)),
                null, 4, 8, false, List.of("line"), 1, false, false, List.of(new StaffOrder.Held(5, -1))));
        staff("rename_parked", "", new StaffOrder.RenameParked(new CharacterStore.Rename(5, "Old", "New", "Older", -123_456_789L, 2,
                1_700_000_000L, "Mod", "reason é"), 1, 5, List.of("You are renamed 😀"), "Issuer"));
        staff("rename_parked_no_issuer", "", new StaffOrder.RenameParked(new CharacterStore.Rename(0, NUL, SUPPLEMENTARY, "", 0, 0, 0,
                "", ""), 0, 0, List.of(), ""));
        staff("told", "radium", new StaffOrder.Told("Alice", List.of("a", "b 😀", NUL)));
        staff("told_nothing", "", new StaffOrder.Told("", List.of()));
        staff("filter_words_bad", "", new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of("x"), List.of("y", "zé"), 4, 1));
        staff("filter_words_good", "", new StaffOrder.FilterWordsChanged(WordFilter.Kind.GOOD, List.of(), List.of(), 0, 0));
        staff("filter_words_alert", "radium",
                new StaffOrder.FilterWordsChanged(WordFilter.Kind.ALERT, List.of(SUPPLEMENTARY, "a"), List.of("b"), -1, Integer.MAX_VALUE));
        staff("edit_remove", "radium", edit(new StaffEdit.Remove(StaffEdit.Box.INVENTORY, 3, 995, false, 100, 50)));
        staff("edit_remove_bank", "radium", edit(new StaffEdit.Remove(StaffEdit.Box.BANK, 0, 4151, true, 1, 1)));
        staff("edit_spawn", "radium", edit(new StaffEdit.Spawn(StaffEdit.Box.BANK, 4151, false, 1)));
        staff("edit_spawn_noted", "radium", edit(new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, 0, true, Integer.MAX_VALUE)));
        staff("edit_move", "radium", edit(new StaffEdit.Move(StaffEdit.Box.INVENTORY, 2, 10, false, 5, 5, StaffEdit.Box.BANK)));
        staff("edit_drop", "radium", edit(new StaffEdit.Drop(1, 20, true, 3, 2)));
        staff("edit_equip", "radium", edit(new StaffEdit.Equip(4, 1277, false, 1, true)));
        staff("edit_equip_unforced", "radium", edit(new StaffEdit.Equip(0, 1, false, 1, false)));
        staff("edit_unequip", "radium", edit(new StaffEdit.Unequip(StaffEdit.Box.EQUIPMENT, 5, 1277, false, 1)));
        staff("edit_unequip_inventory", "radium", edit(new StaffEdit.Unequip(StaffEdit.Box.INVENTORY, 6, 1278, false, 1)));
        staff("edit_stat", "radium", edit(new StaffEdit.Stat(3, 99, 99)));
        staff("edit_experience", "radium", edit(new StaffEdit.Experience(17, Long.MAX_VALUE / 4)));
        staff("edit_location", "radium", edit(new StaffEdit.Location(-1, 944 * 3 + 5)));
        staff("edit_quest", "radium", edit(new StaffEdit.Quest(12, -1)));
        staff("edit_cache", "radium", edit(new StaffEdit.Cache("key é", "string", MIXED)));
        staff("edit_cache_long", "radium", edit(new StaffEdit.Cache("k", "long", "-9223372036854775808")));
        staff("edit_cache_removed", "radium", edit(new StaffEdit.Cache("gone", null, null)));
        staff("edit_fatigue", "radium", edit(new StaffEdit.Fatigue(100)));
        staff("edit_batch", "kimchi", new StaffOrder.CharacterEdit("", 0, -1, Long.MIN_VALUE, -1, NON_ASCII, "", -1, true,
                new StaffEdit.Batch(List.of(new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, 995, false, 10), new StaffEdit.Stat(0, 1, 1),
                        new StaffEdit.Cache("flag", "boolean", "true")))));
        staff("auction_delete", "radium", new StaffOrder.AuctionDelete("req-2", 2, "Mod é", 3, 77, 4));
        staff("auction_delete_empty", "", new StaffOrder.AuctionDelete("", 0, "", 0, 0, 0));
    }

    // ---- auctions, map ----

    static void auction(String name, AuctionNews n) {
        vector("auction", name, Wire.auction(n), Wire::auction, Wire::auction, "-");
    }

    static void auctions() {
        auction("rows", new AuctionNews.Rows("radium",
                List.of(new AuctionStore.Auction(1, 995, 10, 5, 100, 7, "Seller é", "Buyer1,Buyer2", false, false, 1_700_000_000L, 1),
                        new AuctionStore.Auction(2, 4151, 1, 0, Integer.MAX_VALUE, -1, "", "", true, true, -1, 0)),
                List.of(new AuctionStore.Claim(1, 7, 995, 5, 1_700_000_000L, 1_700_000_500L, true, "expl 😀", 2),
                        new AuctionStore.Claim(-1, 0, 0, 0, 0, 0, false, "", 0))));
        auction("rows_empty", new AuctionNews.Rows("", List.of(), List.of()));
        auction("rows_long_texts", new AuctionNews.Rows("kimchi",
                List.of(new AuctionStore.Auction(3, 1, 1, 1, 1, 1, "Seller", LONG + NUL, false, true, 5, 6)),
                List.of(new AuctionStore.Claim(4, 1, 1, 1, 1, 1, false, "expl " + MIXED, 7))));
        auction("sold", new AuctionNews.Sold("radium", 7, List.of("You sold 😀", "line2", "")));
        auction("sold_nothing", new AuctionNews.Sold(NON_ASCII, -7, List.of()));
    }

    static void maps() {
        for (Object[] s : new Object[][] {{"session_ended", new MapSession("key é", true, 123)},
                {"session_changed", new MapSession(MapSession.key("website session 1"), false, 1_767_225_600_000L)},
                {"session_empty", new MapSession("", false, -1)}}) {
            Message m = Wire.mapSession((MapSession) s[1]);
            vector("mapsession", (String) s[0], m.body(), Wire::mapSession, x -> Wire.mapSession(x).body(),
                    "to=" + m.to() + " kind=" + m.kind());
        }
        for (Object[] y : new Object[][] {{"yield", 3, "Alice 😀"}, {"yield_empty", -1, ""}, {"yield_nul", 0, NUL}}) {
            Message m = Wire.mapYield((Integer) y[1], (String) y[2]);
            vector("mapyield", (String) y[0], m.body(), Wire::mapYield, x -> Wire.mapYield((Integer) y[1], x).body(),
                    "to=" + m.to() + " kind=" + m.kind());
        }
    }

    static void socials() {
        for (Object[] c : new Object[][] {
                {"friend_added", 9L, 3L, new Notice.SocialChange.FriendAdded(10, "Friend é", "Old 😀")},
                {"privacy_changed_negative", -9L, -1L, new Notice.SocialChange.PrivacyChanged(3, -1)}}) {
            Message m = Wire.socials((Long) c[1], (Long) c[2], (Notice.SocialChange) c[3]);
            vector("socials", (String) c[0], m.body(), Wire::socials, x -> Wire.socials(x.hash(), x.session(), x.change()).body(),
                    "to=" + m.to() + " kind=" + m.kind());
        }
    }

    // ---- older servers' bodies, and looser encodings ----

    static byte[] staffBytes(String realm, StaffOrder o) {
        return Wire.staff(new Wire.Staff(realm, o));
    }

    static void older() {
        byte[] join = Wire.clan(new Wire.ClanMessage(new ClanOp.Join(3, "Joiner", 1, 5), true, 3, 2));
        decode("clan", "join_before_icons", cut(join, 4), Wire::clan, Wire::clan);
        byte[] chat = Wire.clan(new Wire.ClanMessage(new ClanOp.Chat(3, "Joiner", 4, 9, "hello"), true, 3, 6));
        decode("clan", "chat_before_icons", cut(chat, 4), Wire::clan, Wire::clan);
        byte[] create = Wire.clan(new Wire.ClanMessage(new ClanOp.Create(3, "Clan", "TG", "Leader"), true, 3, 1));
        decode("clan", "create_with_a_newer_int", join(create, new byte[] {0, 0, 0, 9}), Wire::clan, Wire::clan);
        decode("clan", "rank_with_a_newer_int", join(Wire.clan(new Wire.ClanMessage(new ClanOp.Rank(3, "A", "B", 1), false, 3, 1)),
                new byte[] {-1, -1, -1, -1}), Wire::clan, Wire::clan);
        decode("clan", "join_with_more_after_its_icon", join(join, new byte[] {1, 2, 3}), Wire::clan, Wire::clan);

        byte[] global = Wire.notice(0, new Notice.GlobalMessage(Notice.Channel.GLOBAL, 5, "Mod", 2, 7, "hi", false));
        decode("notice", "global_message_before_icons", cut(global, 4), Wire::notice, n -> Wire.notice(Wire.noticeTo(cut(global, 4)), n));
        byte[] privacy = Wire.notice(4, new Notice.Socials(9, new Notice.SocialChange.PrivacyChanged(1, 1)));
        decode("notice", "privacy_with_more", join(privacy, new byte[] {7, 7}), Wire::notice, n -> Wire.notice(4, n));

        byte[] ip = staffBytes("", new StaffOrder.IpSanctioned(true, "1.2.3.4", -1, StaffOrder.Listed.ADDED, 5, 1));
        decode("staff", "ip_sanctioned_before_versions", cut(ip, 12), Wire::staff, Wire::staff);
        decode("staff", "ip_sanctioned_before_worlds", cut(ip, 4), Wire::staff, Wire::staff);
        decode("staff", "ip_sanctions_cleared_before_versions", cut(staffBytes("", new StaffOrder.IpSanctionsCleared(true, 9)), 8),
                Wire::staff, Wire::staff);
        decode("staff", "ip_sanctions_reloaded_before_versions", cut(staffBytes("x", new StaffOrder.IpSanctionsReloaded(false, 3)), 8),
                Wire::staff, Wire::staff);

        byte[] kick = staffBytes("radium", new StaffOrder.AccountChanged(
                new CharacterStore.AccountState(7, "Alice", "Al", 1, 3, 0, ALL_FLAGS), "Older", 1, 9, true,
                List.of("You have been kicked"), 2, true, true, List.of(new StaffOrder.Held(3, 10))));
        // world 4, epoch 8, the lines (2 + 2 + 20), later, log out, one also kicked (2 + 12).
        int tail = 4 + 8 + 4 + 2 + 2 + 20 + 1 + 1 + 2 + 12;
        decode("staff", "account_changed_before_sessions", cut(kick, tail), Wire::staff, Wire::staff);
        decode("staff", "account_changed_before_later", cut(kick, 1 + 1 + 2 + 12), Wire::staff, Wire::staff);
        decode("staff", "account_changed_before_log_out", cut(kick, 1 + 2 + 12), Wire::staff, Wire::staff);
        decode("staff", "account_changed_before_also_kicked", cut(kick, 2 + 12), Wire::staff, Wire::staff);
        byte[] noKick = staffBytes("", new StaffOrder.AccountChanged(
                new CharacterStore.AccountState(8, "Bob", "", 0, 1, 0, CharacterStore.UserFlags.NONE), null, 0, 0, false, List.of(), 0,
                false));
        decode("staff", "account_changed_no_kick_before_sessions", cut(noKick, 4 + 8 + 4 + 2 + 1 + 1 + 2), Wire::staff, Wire::staff);
        byte[] fewKicked = cut(kick, 2 + 12);
        decode("staff", "account_changed_negative_also_kicked", join(fewKicked, new byte[] {-1, -1}), Wire::staff, Wire::staff);
        byte[] renamed = staffBytes("", new StaffOrder.RenameParked(new CharacterStore.Rename(5, "Old", "New", "Older", 1, 2, 3, null,
                null), 1, 5, List.of("line"), "Issuer"));
        decode("staff", "rename_parked_before_issuers", cut(staffBytes("", new StaffOrder.RenameParked(new CharacterStore.Rename(5, "Old",
                "New", "Older", 1, 2, 3, "Mod", "why"), 1, 5, List.of("line"), "Issuer")), 2 + 6), Wire::staff, Wire::staff);
        // Told with its line count written as -1: no lines.
        byte[] told = staffBytes("", new StaffOrder.Told("Alice", List.of()));
        told[told.length - 2] = -1;
        told[told.length - 1] = -1;
        decode("staff", "told_negative_lines", told, Wire::staff, Wire::staff);

        // Modified UTF-8 as Java's reader takes it: a NUL and ASCII written long, a supplementary character's halves.
        byte[] loose = join(new byte[] {0, 2, 'a', 'b'}, new byte[] {0, 9, (byte) 0xC1, (byte) 0x81, (byte) 0xC0, (byte) 0x80, (byte) 0xE0,
                (byte) 0x81, (byte) 0x82, 'z', 'z'}, new byte[] {0, 6, (byte) 0xED, (byte) 0xA0, (byte) 0xBD, (byte) 0xED, (byte) 0xB8,
                (byte) 0x80}, new byte[] {0, 0, 0, 1});
        decode("account", "loose_modified_utf8", loose, Wire::account, Wire::account);
        decode("account", "trailing_bytes", join(Wire.account(new Wire.Account("r", "u", "f", 1)), new byte[] {1, 2, 3}), Wire::account,
                Wire::account);

        // A listing's texts are plain UTF-8: what does not decode is replaced.
        byte[] bad = new byte[] {(byte) 0xFF, (byte) 0xFE, 'A', (byte) 0xC3, (byte) 0xE2, (byte) 0x82, 'B', (byte) 0xF0, (byte) 0x9F,
                (byte) 0x98, (byte) 0xED, (byte) 0xA0, (byte) 0x80, (byte) 0xC0, (byte) 0xAF, (byte) 0xF4, (byte) 0x90, (byte) 0x80,
                (byte) 0x80, (byte) 0xE0, (byte) 0x80, (byte) 0xAF};
        byte[] rows = Wire.auction(new AuctionNews.Rows("r", List.of(new AuctionStore.Auction(1, 2, 3, 4, 5, 6, "S", "B", false, false, 7,
                8)), List.of()));
        // The seller's name: after realm (2 + 1), the kind, the count and six ints.
        int at = 3 + 1 + 4 + 24;
        byte[] replaced = join(Arrays.copyOf(rows, at), new byte[] {0, 0, 0, (byte) bad.length}, bad,
                Arrays.copyOfRange(rows, at + 5, rows.length));
        decode("auction", "malformed_utf8_seller", replaced, Wire::auction, Wire::auction);
        // Sequences cut at the string's end, or by a byte that cannot follow, and the edges of what decodes.
        int[][] ends = {{0xC3}, {0xE2, 0x82}, {0xE0, 0x80}, {0xE0, 0xA0}, {0xF0}, {0xF0, 0x9F}, {0xF0, 0x9F, 0x98},
                {0xF0, 0x8F}, {0xF4, 0x90}, {0xF5, 0x80, 0x80}, {0xF8, 0x88, 0x80, 0x80, 0x80}, {0xF0, 0x9F, 'A'},
                {0xF0, 0x9F, 0x98, 'A'}, {0xF0, 'A'}, {0xE2, 'A', 0x82}, {0xED, 0xBF, 0xBF}, {0xF0, 0x80, 0x80, 0x80},
                {0xEF, 0xBF, 0xBF}, {0xF4, 0x8F, 0xBF, 0xBF}, {0xC1, 0xBF}, {0x80, 0xBF}, {0xF7, 0xBF, 0xBF, 0xBF}};
        for (int i = 0; i < ends.length; i++) {
            byte[] end = new byte[ends[i].length + 1];
            end[0] = 'x';
            for (int j = 0; j < ends[i].length; j++) {
                end[j + 1] = (byte) ends[i][j];
            }
            decode("auction", "malformed_utf8_seller_end_" + i, join(Arrays.copyOf(rows, at), new byte[] {0, 0, 0, (byte) end.length}, end,
                    Arrays.copyOfRange(rows, at + 5, rows.length)), Wire::auction, Wire::auction);
        }
        byte[] presence = Wire.presence(new Wire.Presence(1, 2, 3, 4, "w", "u", "f", 0, false, false, 0, 0, new long[0], new long[0], true,
                1));
        decode("presence", "realm_unsigned_past_a_short", join(cut(presence, 2), new byte[] {(byte) 0x9C, 0x40}), Wire::presence,
                Wire::presence);
    }

    /**
     * Strings Java writes as null ({@code Wire.string}) in fields the Rust engine's records hold as text: what Java writes
     * again of what it read keeps the null.
     */
    static void nulls() {
        nulls("notice", "logged_out", Wire.notice(0, new Notice.LoggedOut(1, null, null)), Wire::notice, n -> Wire.notice(0, n));
        nulls("notice", "private_block_changed", Wire.notice(0, new Notice.PrivateBlockChanged(1, null, null, 2)), Wire::notice,
                n -> Wire.notice(0, n));
        nulls("notice", "private_message", Wire.notice(3, new Notice.PrivateMessage(1, null, 2, null, 3, 4)), Wire::notice,
                n -> Wire.notice(3, n));
        nulls("notice", "friend_added", Wire.notice(3, new Notice.Socials(1, new Notice.SocialChange.FriendAdded(2, null, null))),
                Wire::notice, n -> Wire.notice(3, n));
        nulls("staff", "character_made_ips", staffBytes("radium", new StaffOrder.CharacterMade(7, "Alice", 0, null, null, 1, 2,
                "radium")), Wire::staff, Wire::staff);
        nulls("staff", "rename_parked_who_and_reason", staffBytes("", new StaffOrder.RenameParked(new CharacterStore.Rename(5, "Old",
                "New", "Older", 1, 2, 3, null, null), 1, 5, List.of("line"), "Issuer")), Wire::staff, Wire::staff);
    }

    static <T> void nulls(String kind, String name, byte[] bytes, Function<byte[], T> read, Function<T, byte[]> write) {
        byte[] again = write.apply(read.apply(bytes));
        if (!Arrays.equals(bytes, again)) {
            throw new IllegalStateException(name + " does not read back as itself");
        }
        out.add(String.join("\t", "nulls", kind, name, hex(bytes), hex(again)));
    }

    // ---- refusals ----

    static void refused() {
        refused("clan", "unknown_op", new byte[] {9}, Wire::clan);
        refused("clan", "negative_op", new byte[] {-1, 0, 0, 0, 1}, Wire::clan);
        refused("clan", "empty", new byte[0], Wire::clan);
        byte[] create = Wire.clan(new Wire.ClanMessage(new ClanOp.Create(3, "Clan", "TG", "Leader"), true, 3, 1));
        refused("clan", "create_with_a_short_tail", join(create, new byte[] {0, 0}), Wire::clan);
        refused("clan", "cut_in_a_string", cut(create, 12), Wire::clan);
        refused("staff", "unknown_order", new byte[] {0, 0, 1}, Wire::staff);
        refused("staff", "gap_order", new byte[] {0, 1, 'r', 3}, Wire::staff);
        refused("staff", "newer_order", new byte[] {0, 0, 13, 0, 0}, Wire::staff);
        refused("staff", "no_order", new byte[] {0, 0}, Wire::staff);
        byte[] ip = staffBytes("", new StaffOrder.IpSanctioned(true, "h", -1, StaffOrder.Listed.ADDED, 5, 1));
        byte[] badList = ip.clone();
        badList[2 + 1 + 1 + 3 + 8] = 3;
        refused("staff", "ip_sanctioned_list_past_the_end", badList, Wire::staff);
        badList[2 + 1 + 1 + 3 + 8] = -1;
        refused("staff", "ip_sanctioned_negative_list", badList, Wire::staff);
        refused("staff", "ip_sanctioned_cut_in_its_version", cut(ip, 4 + 3), Wire::staff);
        byte[] words = staffBytes("", new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of(), List.of(), 1, 1));
        words[3] = 3;
        refused("staff", "filter_words_unknown_list", words, Wire::staff);
        words[3] = -1;
        refused("staff", "filter_words_negative_list", words, Wire::staff);
        refused("staff", "filter_words_cut", cut(staffBytes("", new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of(),
                List.of(), 1, 1)), 4), Wire::staff);
        byte[] edit = staffBytes("", edit(new StaffEdit.Fatigue(50)));
        byte[] unknownEdit = edit.clone();
        unknownEdit[unknownEdit.length - 5] = 0;
        refused("staff", "edit_unknown_kind", unknownEdit, Wire::staff);
        byte[] badFatigue = edit.clone();
        badFatigue[badFatigue.length - 1] = 101;
        refused("staff", "edit_fatigue_past_100", badFatigue, Wire::staff);
        byte[] spawn = staffBytes("", edit(new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, 995, false, 10)));
        byte[] spawnWorn = spawn.clone();
        spawnWorn[spawnWorn.length - 10] = 2;
        refused("staff", "edit_spawn_into_equipment", spawnWorn, Wire::staff);
        spawnWorn[spawnWorn.length - 10] = 7;
        refused("staff", "edit_spawn_into_no_container", spawnWorn, Wire::staff);
        byte[] batch = staffBytes("", edit(new StaffEdit.Batch(List.of(new StaffEdit.Fatigue(1)))));
        byte[] empty = join(cut(batch, 4 + 1 + 4), new byte[] {0, 0, 0, 0});
        refused("staff", "edit_empty_batch", empty, Wire::staff);
        byte[] nested = join(cut(batch, 4 + 1 + 4), new byte[] {0, 0, 0, 1, 13, 0, 0, 0, 1, 9, 0, 0, 0, 1});
        refused("staff", "edit_nested_batch", nested, Wire::staff);
        byte[] cache = staffBytes("", edit(new StaffEdit.Cache("k", "int", "1")));
        byte[] badInt = cache.clone();
        badInt[badInt.length - 1] = 'x';
        refused("staff", "edit_cache_not_an_int", badInt, Wire::staff);
        refused("staff", "edit_cut", cut(cache, 1), Wire::staff);
        refused("notice", "unknown_notice", new byte[] {0, 0, 0, 0, 0, 0, 0, 0, 7}, Wire::notice);
        refused("notice", "unknown_social_change", new byte[] {0, 0, 0, 0, 0, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0, 1, 6}, Wire::notice);
        byte[] global = Wire.notice(0, new Notice.GlobalMessage(Notice.Channel.GLOBAL, 5, "Mod", 2, 7, "hi", false));
        global[9] = 1;
        refused("notice", "global_message_unknown_channel", global, Wire::notice);
        refused("notice", "no_recipient", new byte[] {0, 0, 0}, Wire::notice);
        refused("notice", "logged_out_cut", cut(Wire.notice(0, new Notice.LoggedOut(1, "Alice", "Al")), 1), Wire::notice);
        refused("auction", "unknown_kind", new byte[] {0, 1, 'r', 3}, Wire::auction);
        refused("auction", "negative_text", new byte[] {0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 5,
                0, 0, 0, 6, -1, -1, -1, -1}, Wire::auction);
        refused("auction", "text_past_the_end", new byte[] {0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0,
                5, 0, 0, 0, 6, 0, 0, 0, 9, 'a'}, Wire::auction);
        refused("auction", "lines_cut", new byte[] {0, 0, 2, 0, 0, 0, 1, 0, 2, 0, 1, 'a'}, Wire::auction);
        byte[] presence = Wire.presence(new Wire.Presence(1, 2, 3, 4, "w", "u", "f", 0, false, false, 0, 0, new long[0], new long[0], true,
                1));
        byte[] negative = presence.clone();
        // The friends' count: after hash, epoch, world, instance (28), three strings (9), a byte, two booleans, two ints.
        Arrays.fill(negative, 28 + 9 + 3 + 8, 28 + 9 + 3 + 8 + 4, (byte) -1);
        refused("presence", "negative_friends", negative, Wire::presence);
        refused("presence", "cut", cut(presence, 1), Wire::presence);
        refused("account", "malformed_lead_byte", new byte[] {0, 1, (byte) 0x80}, Wire::account);
        refused("account", "four_byte_utf8", new byte[] {0, 4, (byte) 0xF0, (byte) 0x9F, (byte) 0x98, (byte) 0x80}, Wire::account);
        refused("account", "partial_two_bytes", new byte[] {0, 1, (byte) 0xC3}, Wire::account);
        refused("account", "partial_three_bytes", new byte[] {0, 2, 'a', (byte) 0xE2}, Wire::account);
        refused("account", "bad_second_byte", new byte[] {0, 3, 'a', (byte) 0xC3, 'b'}, Wire::account);
        refused("account", "bad_third_byte", new byte[] {0, 4, 'a', (byte) 0xE2, (byte) 0x82, 'c'}, Wire::account);
        refused("account", "length_past_the_end", new byte[] {0, 5, 'a'}, Wire::account);
        refused("invite", "cut", cut(Wire.clanInvite(new Wire.ClanInvite("a", 1, "b")), 1), Wire::clanInvite);
        refused("note", "cut", new byte[] {0, 1, 'a'}, Wire::clanNote);
        refused("mapsession", "cut", cut(Wire.mapSession(new MapSession("k", true, 1)).body(), 1), Wire::mapSession);
        refused("mapyield", "empty", new byte[0], Wire::mapYield);
    }

    static void unwritable() {
        unwritable("account", "username_past_writeutf", () -> Wire.account(new Wire.Account("radium", UTF_PAST, "", 0)));
        unwritable("auction", "sold_line_past_writeutf",
                () -> Wire.auction(new AuctionNews.Sold("radium", 1, List.of("ok", UTF_PAST))));
        unwritable("note", "text_past_writeutf", () -> Wire.clanNote(new Wire.ClanNote("to", 0, UTF_PAST + "x")));
    }
}
