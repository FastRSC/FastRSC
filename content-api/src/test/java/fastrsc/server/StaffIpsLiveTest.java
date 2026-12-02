package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A player's IP address in a staff command's answer is shown to the staff rules' IP rank alone, an administrator by
 * default, the rest of the answer kept, a deliberate deviation (design §2, D-staff-ips): upstream shows it to a moderator
 * in {@code ::info} (Moderator.java:836-838) and to a super moderator in {@code ::ipcount}, {@code ::ipmute},
 * {@code ::viewipmutes} and {@code ::ipban} (SuperModerator.java:486-494, :592, :675, :682-694, :720). An address the
 * staff member typed is echoed. Runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class StaffIpsLiveTest {

    private static final String IP = "127.0.0.7";

    @Test
    void aModeratorAndASuperModeratorAreShownNoAddressAndAnAdministratorIs(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("boss", 1, 120, 648), new ContentLiveWorld.Character("smod", 2, 120, 649),
                new ContentLiveWorld.Character("mod", 3, 120, 650), new ContentLiveWorld.Character("pleb", 10, 121, 648));
                ContentLiveWorld.Client boss = live.logIn("boss");
                ContentLiveWorld.Client smod = live.logIn("smod");
                ContentLiveWorld.Client mod = live.logIn("mod");
                ContentLiveWorld.Client pleb = live.logInFrom("pleb", IP)) {
            live.ticks(3);
            mod.command("info pleb");
            smod.command("info pleb");
            boss.command("info pleb");
            ContentLiveWorld.waitFor(() -> mod.text().contains("Coordinates:") && boss.text().contains("Coordinates:")
                    && smod.text().contains("Coordinates:"), "::info answered");
            assertFalse(mod.text().contains(IP), "no IP in a moderator's ::info");
            assertFalse(mod.text().contains("@gre@IP:"), "nor its field");
            assertTrue(mod.text().contains("@gre@Login Count:@whi@"), "the rest of the box kept");
            assertFalse(smod.text().contains(IP), "nor in a super moderator's");
            assertTrue(boss.text().contains("@gre@IP:@whi@ " + IP), "an administrator's ::info names it");

            smod.command("ipcount pleb");
            boss.command("ipcount pleb");
            ContentLiveWorld.waitFor(() -> smod.text().contains("pleb has 1 connections")
                    && boss.text().contains("pleb IP address: " + IP + " has 1 connections"), "::ipcount answered");

            smod.command("ipmute pleb 10");
            ContentLiveWorld.waitFor(() -> smod.text().contains("IP has been muted  for 10 minutes"), "::ipmute by name answered");
            smod.command("ipmute 127.0.0.9 10");
            ContentLiveWorld.waitFor(() -> smod.text().contains("IP 127.0.0.9 has been muted  for 10 minutes"), "a typed address echoed");
            smod.command("viewipmutes");
            boss.command("viewipmutes");
            ContentLiveWorld.waitFor(() -> smod.text().contains("Muted IPs (2)") && boss.text().contains("Muted IPs (2)"), "::viewipmutes");
            ContentLiveWorld.waitFor(() -> boss.text().contains("IP: " + IP + " - Unmute Date: "), "an administrator's list names it");
            String list = smod.text().substring(smod.text().indexOf("Muted IPs (2)"));
            assertFalse(list.contains(IP), "a super moderator's list names none");
            assertFalse(list.contains("127.0.0.9"), "the list's addresses are none of them typed in it");
            assertTrue(list.contains("Unmute Date: "), "the rest of each line kept");

            smod.command("ipban pleb 10");
            ContentLiveWorld.waitFor(() -> smod.text().contains("IP has been banned  for 10 minutes"), "::ipban by name answered");
            assertFalse(smod.text().contains(IP), "no answer named the address");
        }
    }
}
