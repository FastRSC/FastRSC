package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.player.Look;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicReference;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The look of a stored character ({@link Look.Rules#stored}), the staff pages' ghost of it, against the look a world
 * gives that character logged in, as its feed shows it ({@link Look#of}): on a world with the equipment tab, what the tab
 * holds; on one without, what the inventory wields. Needs {@code -Dfastrsc.dataRoot}.
 */
class StoredLookLiveTest {

    private static final int USER = 10;
    /** {@code ItemId.LARGE_IRON_HELMET}, wear slot 0, and {@code IRON_SHORT_SWORD}, wear slot 4. */
    private static final int LARGE_IRON_HELMET = 6;
    private static final int IRON_SHORT_SWORD = 1;
    /** Hair, top, trousers and skin colours and a head, none of them the new character's. */
    private static final CharacterRow.Appearance LOOKS = new CharacterRow.Appearance(5, 3, 9, 2, 4, 2, true);

    @Test
    void withoutTheTabTheInventorysWieldedItemsShow(@TempDir Path dir) throws Exception {
        Shown s = sameLookLoggedIn(dir, "uranium.conf",
                List.of(new CharacterRow.Slot(0, LARGE_IRON_HELMET, 1, false, true), new CharacterRow.Slot(1, IRON_SHORT_SWORD, 1, false, false)),
                List.of());
        assertArrayEquals(new int[] {s.appearance(LARGE_IRON_HELMET), 2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 3, 9, 2}, s.look(),
                "the wielded helmet over the head, the sword carried alone not shown, the stored colours");
    }

    @Test
    void withTheTabWhatItHoldsShows(@TempDir Path dir) throws Exception {
        Shown s = sameLookLoggedIn(dir, "rsccoleslaw.conf", List.of(new CharacterRow.Slot(0, LARGE_IRON_HELMET, 1, false, true)),
                List.of(new CharacterRow.Slot(4, IRON_SHORT_SWORD, 1, false, false)));
        assertArrayEquals(new int[] {4, 2, 3, 0, s.appearance(IRON_SHORT_SWORD), 0, 0, 0, 0, 0, 0, 0, 5, 3, 9, 2}, s.look(),
                "the sword in the tab shown, the helmet marked wielded in the inventory not, the stored colours");
    }

    /** A stored look, and the world's definitions it was made by. */
    private record Shown(int[] look, fastrsc.world.defs.Definitions defs) {

        /** The item's appearance, none of the base sprites'. */
        int appearance(int item) {
            int a = defs.item(item).appearanceId();
            org.junit.jupiter.api.Assertions.assertTrue(a > 4, item + "'s appearance " + a);
            return a;
        }
    }

    /**
     * The stored look of a character saved with {@code inventory}, {@code equipment} and {@link #LOOKS} on a world of
     * {@code conf}, asserted to be the look the world gives it logged in.
     */
    private static Shown sameLookLoggedIn(Path dir, String conf, List<CharacterRow.Slot> inventory, List<CharacterRow.Slot> equipment)
            throws Exception {
        AtomicReference<CharacterRow> saved = new AtomicReference<>();
        try (LiveWorld live = LiveWorld.boot(dir, conf, Map.of(), store -> saved.set(save(store, inventory, equipment)),
                new LiveWorld.Character("looks", USER, 120, 648))) {
            var world = live.server.world();
            Look.Rules rules = new Look.Rules(world.image.definitions(), world.config.custom().wantEquipmentTab(),
                    world.config.custom().wantCustomSprites());
            CharacterRow row = saved.get();
            int[] stored = rules.stored(row.appearance(), row.inventory(), row.equipment());
            try (LiveWorld.Client _ = live.logIn("looks")) {
                live.ticks(2);
                int[] shown = live.of("looks", p -> {
                    int[] l = new int[Look.LENGTH];
                    Look.of(p, l, 0);
                    return l;
                });
                assertArrayEquals(shown, stored, "the stored look is the one the world shows");
                assertEquals(Look.token(shown, 0, true), Look.token(stored, 0, true));
            }
            return new Shown(stored, world.image.definitions());
        }
    }

    /** The character's row saved again with these items and {@link #LOOKS}, as the store reads it back. */
    private static CharacterRow save(CharacterStore store, List<CharacterRow.Slot> inventory, List<CharacterRow.Slot> equipment) {
        CharacterRow r = store.claim(store.load("looks").join().orElseThrow()).join().orElseThrow();
        store.saveAndRelease(new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), inventory, equipment, r.bank(), r.cache(),
                r.quests(), r.kills(), LOOKS, r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), r.presets(), r.expCaps(),
                r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet())).join();
        return store.load("looks").join().orElseThrow();
    }
}
