package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.login.Logins;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import java.util.Comparator;
import java.util.List;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * Friends and ignores are written entry by entry, keyed by the other's hash (an ignore also by which of the list's entries
 * of that hash it is), so a rename another world makes of an account a lister names is never put back by the lister's
 * world, whether its memory still holds the old name or followed the rename (docs/account-changes.md §4.5), and a load
 * gives the ignores in the list's order.
 */
class SocialEntriesTest {

    private static final long REX = Logins.usernameToHash("Rex");
    private static final long ROY = Logins.usernameToHash("Roy");

    private String url;
    private Deployment deployment;
    private WorldNode one;
    private WorldNode two;
    private PgCharacterStore a;
    private PgCharacterStore b;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "social entries test", Endpoint.Mode.STEPPED);
        one = deployment.register(1, "One", Fixtures.AUTHENTIC, false);
        two = deployment.register(2, "Two", Fixtures.CABBAGE, false);
        a = new PgCharacterStore(one, Fixtures.defaults(), 2);
        b = new PgCharacterStore(two, Fixtures.defaults(), 2);
    }

    @AfterEach
    void down() {
        a.close();
        b.close();
        one.close();
        two.close();
        deployment.close();
    }

    /**
     * Rex is renamed Roy on world 2 while Lena, who befriends and ignores him, plays on world 1, whose memory of her lists
     * still names Rex. Her saves take entries off before his, so his place in her list moves up, and add others: the
     * renamed entries stay as the rename left them, never written by her saves, and her ignores load in her list's order.
     */
    @Test
    void a_listers_save_from_a_memory_holding_the_old_name_keeps_the_rename() {
        CharacterRow rex = b.create(Fixtures.registration("Rex", "pw")).join();
        CharacterRow held = a.claim(a.create(Fixtures.registration("Lena", "pw")).join()).join().orElseThrow();
        a.save(with(held, List.of(friend("Ann"), friend("Rex")), List.of(ignore("Ida"), ignore("Jo"), ignore("Rex"), ignore("Zed")))).join();

        b.rename(new CharacterStore.Rename(rex.id(), "Rex", "Roy", "Rex", REX, 1, 0, "staff", ""), CharacterStore.Renaming.offline(), null).join();
        long renamedIgnore = writer("account_ignores", ROY);
        long renamedFriend = writer("account_friends", ROY);
        long zed = writer("account_ignores", hash("Zed"));

        a.save(with(held, List.of(friend("Bo"), friend("Rex")), List.of(ignore("Jo"), ignore("Rex"), ignore("Zed"), ignore("Kim")))).join();
        CharacterRow loaded = a.load("Lena").join().orElseThrow();
        assertEquals(List.of(ignore("Jo"), new CharacterRow.Ignore(ROY, REX), ignore("Zed"), ignore("Kim")), loaded.ignores());
        assertEquals(byHash(List.of(friend("Bo"), new CharacterRow.Friend(ROY, "Roy", "Rex"))), byHash(loaded.friends()));
        assertEquals(renamedIgnore, writer("account_ignores", ROY), "the renamed ignore is not written");
        assertEquals(renamedFriend, writer("account_friends", ROY), "the renamed friend is not written");
        assertEquals(zed, writer("account_ignores", hash("Zed")), "an entry whose place moved up is not written");

        a.save(with(held, List.of(friend("Rex")), List.of(ignore("Rex"), ignore("Zed"), ignore("Kim")))).join();
        loaded = a.load("Lena").join().orElseThrow();
        assertEquals(List.of(new CharacterRow.Ignore(ROY, REX), ignore("Zed"), ignore("Kim")), loaded.ignores());
        assertEquals(List.of(new CharacterRow.Friend(ROY, "Roy", "Rex")), loaded.friends());
        assertEquals(0L, Pg.one(url, "SELECT (SELECT count(*) FROM account_ignores WHERE hash = " + REX + ")"
                + " + (SELECT count(*) FROM account_friends WHERE hash = " + REX + ")"), "the old name is nowhere");
    }

    /**
     * Lena's world follows the rename in memory as upstream's does: the friend under the new name, the ignore taken off
     * and added again at the list's end with the old name its former (UsernameChange.java:47-73). Her save moves the
     * stored entry, which already holds the new name, to the end, once; a later save that adds and takes off others
     * keeps it there.
     */
    @Test
    void a_listers_save_from_a_memory_that_followed_the_rename_keeps_it_once_at_the_end() {
        CharacterRow rex = b.create(Fixtures.registration("Rex", "pw")).join();
        CharacterRow held = a.claim(a.create(Fixtures.registration("Lena", "pw")).join()).join().orElseThrow();
        a.save(with(held, List.of(friend("Ann"), friend("Rex")), List.of(ignore("Ida"), ignore("Rex"), ignore("Zed")))).join();

        b.rename(new CharacterStore.Rename(rex.id(), "Rex", "Roy", "Rex", REX, 1, 0, "staff", ""), CharacterStore.Renaming.offline(), null).join();
        CharacterRow.Friend roy = new CharacterRow.Friend(ROY, "Roy", "Rex");
        CharacterRow.Ignore moved = new CharacterRow.Ignore(ROY, REX);

        a.save(with(held, List.of(friend("Ann"), roy), List.of(ignore("Ida"), ignore("Zed"), moved))).join();
        CharacterRow loaded = a.load("Lena").join().orElseThrow();
        assertEquals(List.of(ignore("Ida"), ignore("Zed"), moved), loaded.ignores());
        assertEquals(byHash(List.of(friend("Ann"), roy)), byHash(loaded.friends()));

        a.save(with(held, List.of(roy), List.of(ignore("Zed"), moved, ignore("Kim")))).join();
        loaded = a.load("Lena").join().orElseThrow();
        assertEquals(List.of(ignore("Zed"), moved, ignore("Kim")), loaded.ignores());
        assertEquals(List.of(roy), loaded.friends());
        assertEquals(3L, Pg.one(url, "SELECT count(*) FROM account_ignores"));
        assertEquals(0L, Pg.one(url, "SELECT count(*) FROM account_ignores WHERE hash = " + REX));
    }

    /**
     * A rename to a name an ignore list already names, a name with no account that a delayed ignore can add
     * (FriendHandler.java:203-209), keeps every entry where it stands, as upstream's update of the rows in place does
     * (MySqlQueries.java:167), the hash then listed three times; a later save from a load of that list, the first of
     * them taken off as {@code removeIgnore} takes the first (Social.java:50-52), keeps the rest in order.
     */
    @Test
    void a_rename_to_a_name_an_ignore_list_holds_keeps_every_entry_in_its_place() {
        CharacterRow rex = b.create(Fixtures.registration("Rex", "pw")).join();
        CharacterRow held = a.claim(a.create(Fixtures.registration("Lena", "pw")).join()).join().orElseThrow();
        CharacterRow.Ignore dead = new CharacterRow.Ignore(ROY, 0);
        a.saveAndRelease(with(held, List.of(), List.of(dead, ignore("Ida"), ignore("Rex"), ignore("Rex")))).join();

        b.rename(new CharacterStore.Rename(rex.id(), "Rex", "Roy", "Rex", REX, 1, 0, "staff", ""), CharacterStore.Renaming.offline(), null).join();
        CharacterRow.Ignore moved = new CharacterRow.Ignore(ROY, REX);
        assertEquals(List.of(dead, ignore("Ida"), moved, moved), a.load("Lena").join().orElseThrow().ignores());

        CharacterRow again = a.claim(a.load("Lena").join().orElseThrow()).join().orElseThrow();
        a.save(with(again, List.of(), List.of(ignore("Ida"), moved, moved))).join();
        assertEquals(List.of(ignore("Ida"), moved, moved), a.load("Lena").join().orElseThrow().ignores());
        a.save(with(again, List.of(), List.of(ignore("Ida"), moved, moved, moved))).join();
        assertEquals(List.of(ignore("Ida"), moved, moved, moved), a.load("Lena").join().orElseThrow().ignores());
    }

    /**
     * Lena's ignore list names Rex twice, and her world follows his rename in memory as upstream's does: the first Rex
     * taken off (Social.java:50-52) and Roy added at the end, so memory holds Ida, Rex and Roy (UsernameChange.java:64-70).
     * Upstream's save writes that back, the old name kept once. Here the rename moved both entries and her save writes
     * neither back, so her list loads Roy twice and Rex nowhere:
     * a deliberate deviation (design §2, D-ignores-by-entry).
     */
    @Test
    void a_list_naming_the_renamed_player_twice_loads_the_new_name_twice() {
        CharacterRow rex = b.create(Fixtures.registration("Rex", "pw")).join();
        CharacterRow held = a.claim(a.create(Fixtures.registration("Lena", "pw")).join()).join().orElseThrow();
        a.save(with(held, List.of(), List.of(ignore("Ida"), ignore("Rex"), ignore("Rex")))).join();

        b.rename(new CharacterStore.Rename(rex.id(), "Rex", "Roy", "Rex", REX, 1, 0, "staff", ""), CharacterStore.Renaming.offline(), null).join();
        CharacterRow.Ignore moved = new CharacterRow.Ignore(ROY, REX);
        a.save(with(held, List.of(), List.of(ignore("Ida"), ignore("Rex"), moved))).join();

        assertEquals(List.of(ignore("Ida"), moved, moved), a.load("Lena").join().orElseThrow().ignores());
        assertEquals(0L, Pg.one(url, "SELECT count(*) FROM account_ignores WHERE hash = " + REX), "the old name is nowhere");
    }

    private static long hash(String name) {
        return Logins.usernameToHash(name);
    }

    private static CharacterRow.Friend friend(String name) {
        return new CharacterRow.Friend(hash(name), name, "");
    }

    private static CharacterRow.Ignore ignore(String name) {
        return new CharacterRow.Ignore(hash(name), 0);
    }

    /** The friends in the engine's order, a map by hash (Social.java:20). */
    private static List<CharacterRow.Friend> byHash(List<CharacterRow.Friend> friends) {
        return friends.stream().sorted(Comparator.comparingLong(CharacterRow.Friend::hash)).toList();
    }

    /** The writing transaction of the one entry of {@code hash} in {@code table}. */
    private long writer(String table, long hash) {
        return Pg.one(url, "SELECT xmin::text::bigint FROM " + table + " WHERE hash = " + hash);
    }

    private static CharacterRow with(CharacterRow r, List<CharacterRow.Friend> friends, List<CharacterRow.Ignore> ignores) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), friends, ignores, r.presets(),
                r.expCaps(), r.accountVersion(), r.accountBanned());
    }
}
