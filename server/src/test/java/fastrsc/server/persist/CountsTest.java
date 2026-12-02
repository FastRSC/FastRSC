package fastrsc.server.persist;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import org.junit.jupiter.api.Test;

/** The players killed, the deaths to one and the NPCs killed survive a save and a load. */
class CountsTest {

    private static CharacterRow withCounts(CharacterRow r, CharacterRow.Counts c) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(),
                r.lastIp(), r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(),
                r.equipment(), r.bank(), r.cache(), r.quests(), r.kills(), r.appearance(), c, r.settings(), r.ironMan(), r.friends(),
                r.ignores(), r.presets());
    }

    @Test
    void a_new_character_starts_at_zero_and_a_save_keeps_the_counts() {
        try (OneWorld.Offline world = OneWorld.offline(TestPostgres.scratch("counts"))) {
            CharacterStore store = world.store();
            int[] levels = new int[18];
            CharacterRow made = store.create(new NewCharacter("pker", "pw", "1.2.3.4", "1.2.3.4", 4, 120, 648, 0, 0, levels,
                    new int[18])).join();
            assertEquals(new CharacterRow.Counts(0, 0, 0), made.counts());
            CharacterRow held = store.claim(made).join().orElseThrow();
            store.save(withCounts(held, new CharacterRow.Counts(3, 1, 250))).join();
            assertEquals(new CharacterRow.Counts(3, 1, 250), store.load("pker").join().orElseThrow().counts());
        }
    }
}
