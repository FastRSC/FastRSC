package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.staff.StaffRules;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A {@code staff_rules} row moves the in-game sanction commands with the website's buttons: {@code ::ban} given to Player
 * Moderators runs for one, with the limits and the reach of a rank below Moderator, and {@code ::mute} kept to Moderators
 * no longer runs for one, a deliberate deviation (design §2, D-staff-rules-in-game). A ban's reach is read in the store, so
 * one this world's staff index has not taken yet holds, a deliberate deviation (design §2, D-sanction-reach). A mute's cache
 * keys ask the mute capability too. Runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class StaffRulesInGameLiveTest {

    private static final ContentLiveWorld.Character[] CAST = {
        new ContentLiveWorld.Character("boss", 1, 120, 648), new ContentLiveWorld.Character("pmod", 8, 120, 650),
        new ContentLiveWorld.Character("mod", 3, 120, 649), new ContentLiveWorld.Character("pleb", 10, 120, 644, "10.5.5.5"),
        new ContentLiveWorld.Character("quiet", 10, 120, 645, "10.5.5.6"), new ContentLiveWorld.Character("stale", 10, 120, 646, "10.5.5.7"),
    };

    @Test
    void aStaffRulesRowMovesTheCommandsInGame(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.bootAfter(dir, "uranium.conf", Map.of(),
                List.of("INSERT INTO staff_rules (capability, min_group) VALUES ('ban', 8), ('mute', 3)"), CAST);
                ContentLiveWorld.Client boss = live.logIn("boss");
                ContentLiveWorld.Client pmod = live.logIn("pmod");
                ContentLiveWorld.Client mod = live.logIn("mod")) {
            live.ticks(3);
            assertEquals(StaffRules.PLAYER_MOD, (int) live.call(w -> w.staffRules.minGroup(StaffRules.Capability.BAN)), "the row read at boot");
            pmod.command("ban pleb 60");
            ContentLiveWorld.waitFor(() -> pmod.text().contains("Pleb has been banned for 60 minutes"), "::ban run by a Player Moderator");
            live.ticks(2);
            pmod.command("ban pleb -1");
            ContentLiveWorld.waitFor(() -> pmod.text().contains("You are not allowed to permanently ban users."),
                    "with the limits below Moderator");
            live.ticks(2);

            pmod.command("mute quiet 5");
            live.ticks(4);
            assertFalse(pmod.text().contains("quiet"), pmod.text());
            assertNull(live.call(w -> w.staffIndex.lowerEquals("quiet").muteExpires), "::mute no longer runs for them");
            mod.command("mute quiet 5");
            ContentLiveWorld.waitFor(() -> mod.text().contains("You have given quiet a 5 minute mute."), "a Moderator's ::mute runs");

            boss.command("ban stale -1");
            ContentLiveWorld.waitFor(() -> boss.text().contains("Stale has been banned permanently"), "an Admin's ban for good");
            live.ticks(5);
            live.call(w -> {
                w.staffIndex.lowerEquals("stale").banned = 0;
                return null;
            });
            pmod.command("ban stale 60");
            ContentLiveWorld.waitFor(() -> pmod.text().contains("stale has a longer ban in force."), "refused on the store's ban");
        }
    }

    /** {@code ::setcache} and {@code ::deletecache} change a mute's key only for the groups the rules give {@code mute}. */
    @Test
    void aMutesCacheKeysAskTheMuteCapability(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.bootAfter(dir, "uranium.conf", Map.of(),
                List.of("INSERT INTO staff_rules (capability, min_group) VALUES ('mute', 1)"),
                new ContentLiveWorld.Character("boss", 1, 120, 648), new ContentLiveWorld.Character("smod", 2, 120, 649),
                new ContentLiveWorld.Character("pleb", 10, 120, 644, "10.5.5.5"));
                ContentLiveWorld.Client boss = live.logIn("boss");
                ContentLiveWorld.Client smod = live.logIn("smod");
                ContentLiveWorld.Client pleb = live.logIn("pleb")) {
            live.ticks(3);
            String refused = "Can not change that cache value. Use ::mute instead.";
            smod.command("setcache pleb mute_expires -1");
            ContentLiveWorld.waitFor(() -> smod.text().contains(refused), "::setcache of a mute's key refused");
            live.ticks(2);
            smod.command("setcache pleb fishing_trawler 1");
            ContentLiveWorld.waitFor(() -> smod.text().contains("Added fishing_trawler with value 1 to pleb's cache"), "another key changed");
            live.ticks(2);
            boss.command("setcache pleb global_mute -1");
            ContentLiveWorld.waitFor(() -> boss.text().contains("Added global_mute with value -1 to pleb's cache"), "an Admin holds mute");
            live.ticks(2);
            smod.command("deletecache pleb global_mute");
            ContentLiveWorld.waitFor(() -> count(smod.text(), refused) == 2, "::deletecache of a mute's key refused");
            assertEquals(true, (boolean) live.of("pleb", p -> p.cache.containsKey("global_mute")));
        }
    }

    private static int count(String text, String line) {
        int n = 0;
        for (int i = text.indexOf(line); i >= 0; i = text.indexOf(line, i + 1)) {
            n++;
        }
        return n;
    }
}
