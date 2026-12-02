package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.TestWorld;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The stat restoration's packets (StatRestorationEvent.java:56, :119-121, :130-141): each restored level as a single stat
 * update to a client that takes one; to one that does not, from 110 down (ClientLimitations.java:181-183), no packet per
 * level and every stat once after a pass that restored any. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class StatRestoreTest {

    private static final int ATTACK = 0;
    private static final int HITS = 3;
    /** 69's SEND_STATS and SEND_SERVER_MESSAGE on the wire (rev69 Revision.Out). */
    private static final int SEND_STATS = 243;
    private static final int SEND_SERVER_MESSAGE = 8;

    @Test
    void a69ClientIsSentEveryStatOnceForAPassThatRestoresHitsAndAttack() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        SkillTable skills = SkillTable.of(world.config);
        Player p = new Player("restorer", fastrsc.server.login.Logins.usernameToHash("restorer"), skills.count(), 14);
        System.arraycopy(skills.minLevels(), 0, p.level, 0, p.level.length);
        System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
        p.profile = ClientProfile.of(69, ClientProfile.LoginLimits.NONE, false);
        p.out.plain(Codecs.framing(ClientProfile.Family.R69), Codecs.generator(ClientProfile.Family.R69, world));
        for (int skill : new int[] {ATTACK, HITS}) {
            p.maxLevel[skill] = 20;
            p.level[skill] = 18;
        }
        PlayerStatRestore restore = new PlayerStatRestore(world, p, skills);
        p.statRestore = restore;
        List<Integer> sent = new ArrayList<>();
        for (int pass = 0; pass < 202; pass++) {
            world.advanceTick();
            restore.run();
            sent.addAll(opcodes(p.out.take()));
        }
        // The second pass brings attack back to normal and says so in its loop, before the stats (StatRestorationEvent.java:103-110).
        assertEquals(List.of(SEND_STATS, SEND_SERVER_MESSAGE, SEND_STATS), sent, "one SEND_STATS for each of the two restoring passes");
        assertEquals(20, p.level[ATTACK]);
        assertEquals(20, p.level[HITS]);
    }

    /**
     * The hits cycle comes round every 101 ticks from the event's start whether or not hits are restoring, so a hit after
     * a stretch at full is given its point back at the cycle's next turn, as in Jagex's recordings, a
     * deliberate deviation (design §2, U201). Upstream's cycle moves only when a point is restored
     * (StatRestorationEvent.java:68, :113-115), so that hit's point comes back on the next tick.
     */
    @Test
    void aHitAfterAStretchAtFullIsRestoredOnTheCyclesPhase() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        SkillTable skills = SkillTable.of(world.config);
        Player p = new Player("regen", fastrsc.server.login.Logins.usernameToHash("regen"), skills.count(), 14);
        System.arraycopy(skills.minLevels(), 0, p.level, 0, p.level.length);
        System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
        p.maxLevel[HITS] = 30;
        p.level[HITS] = 30;
        PlayerStatRestore restore = new PlayerStatRestore(world, p, skills);
        p.statRestore = restore;
        List<Integer> restored = new ArrayList<>();
        for (int pass = 1; pass <= 420; pass++) {
            world.advanceTick();
            if (pass == 250) {
                p.level[HITS] = 27;
            }
            int before = p.level[HITS];
            restore.run();
            if (p.level[HITS] > before) {
                restored.add(pass);
            }
        }
        assertEquals(List.of(303, 404), restored, "the cycle's turns at 101, 202, 303 and 404 passes, the first two at full");
        assertEquals(29, p.level[HITS]);
    }

    /** The opcodes of 38 and 69's frames: a u16 length of the opcode and the payload, then the opcode. */
    private static List<Integer> opcodes(byte[] b) {
        List<Integer> out = new ArrayList<>();
        for (int i = 0; i + 2 < b.length; ) {
            int length = (b[i] & 0xFF) << 8 | b[i + 1] & 0xFF;
            out.add(b[i + 2] & 0xFF);
            i += 2 + length;
        }
        return out;
    }
}
