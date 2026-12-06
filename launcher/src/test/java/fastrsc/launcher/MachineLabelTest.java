package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * The machine's label: its system and {@code launcher}, {@code (headless)} for the headless commands, then {@code on} and
 * its host name, cleaned and cut to the website's 64 characters; without a host name to read, the label without it. A
 * session signed in under another label takes this one at its first read of a start.
 */
class MachineLabelTest {

    /** The website's check of a label (Launchers.label): stripped, 1 to 64 characters, none hidden. */
    private static void kept(String label) {
        assertEquals(label.strip(), label, label);
        assertTrue(!label.isEmpty() && label.length() <= MachineLabel.MAX, label);
        assertTrue(label.codePoints().noneMatch(cp -> Character.isISOControl(cp) || Character.getType(cp) == Character.FORMAT
                || Character.getType(cp) == Character.LINE_SEPARATOR || Character.getType(cp) == Character.PARAGRAPH_SEPARATOR),
                label);
    }

    @Test
    void the_host_name_follows_the_label() {
        assertEquals("Linux launcher on desk-pc", MachineLabel.of("Linux", "desk-pc\n", false));
        assertEquals("Linux launcher (headless) on nas", MachineLabel.of("Linux", "nas", true));
        assertEquals("Windows launcher on DESKTOP-4F2K", MachineLabel.of("Windows 11", "DESKTOP-4F2K", false));
        assertEquals("macOS launcher on Wren’s MacBook Pro", MachineLabel.of("Mac OS X", "Wren’s MacBook Pro\n", false));
        assertEquals("FreeBSD launcher on box", MachineLabel.of("FreeBSD", "box", false));
    }

    @Test
    void without_a_host_name_the_label_is_the_systems_alone() {
        for (String none : new String[] {null, "", "  \n", "localhost", "LOCALHOST\n", "localhost.localdomain", "(none)",
                "\u0007​‮"}) {
            assertEquals("Linux launcher", MachineLabel.of("Linux", none, false), String.valueOf(none));
            assertEquals("Windows launcher (headless)", MachineLabel.of("Windows 10", none, true), String.valueOf(none));
        }
        assertEquals("Java launcher", MachineLabel.of("", null, false));
    }

    @Test
    void odd_characters_are_dropped_and_spaces_kept_single() {
        assertEquals("Linux launcher on box", MachineLabel.of("Linux", "\tbo\u0000x‮​\n", false));
        assertEquals("Linux launcher on the box", MachineLabel.of("Linux", "  the\t  box  ", false));
        assertEquals("Linux launcher on first", MachineLabel.of("Linux", "first\nsecond\r\nthird", false), "the first line");
        assertEquals("Linux launcher on a😀b", MachineLabel.of("Linux", "a😀b\uD800", false),
                "a pair of surrogates kept, a lone one and a private use dropped");
        for (String odd : List.of("box‮exe.cmd", "a⁦b⁩", "a b c", "x\u0085y", "﻿z")) {
            kept(MachineLabel.of("Linux", odd, true));
        }
    }

    @Test
    void a_long_name_is_cut_to_the_websites_length() {
        String label = MachineLabel.of("Linux", "h".repeat(300), true);
        assertEquals(MachineLabel.MAX, label.length());
        assertTrue(label.startsWith("Linux launcher (headless) on hhh"), label);
        kept(label);

        String spaced = MachineLabel.of("Linux", "a".repeat(30) + " " + "b".repeat(30), false);
        kept(spaced);

        String system = "Some Long System Name That Goes On And On";
        kept(MachineLabel.of(system, "x".repeat(100), true));

        for (int pad = 0; pad < 4; pad++) {
            String emoji = MachineLabel.of("Linux", "e".repeat(pad) + "😀".repeat(40), false);
            kept(emoji);
            assertTrue(!Character.isHighSurrogate(emoji.charAt(emoji.length() - 1)), "no pair split: " + emoji);
        }
    }

    @Test
    void the_host_name_is_the_systems_own() throws IOException {
        assertEquals("WIN-BOX", MachineLabel.hostName("Windows 11", Map.of("COMPUTERNAME", "WIN-BOX", "HOSTNAME", "other")));
        assertNull(MachineLabel.hostName("Windows 11", Map.of()));
        Path kernel = Path.of("/proc/sys/kernel/hostname");
        if (Files.isRegularFile(kernel)) {
            assertEquals(Files.readString(kernel, StandardCharsets.UTF_8), MachineLabel.hostName("Linux", Map.of("HOSTNAME", "other")),
                    "the kernel's name before the environment's");
        }
    }

    private static final String ME = """
            {"user":{"label":"u","name":"Wren"},"session":{"id":1,"kind":"launcher","label":"Linux launcher"},
             "characters":[],"worlds":[]}""";

    @Test
    void a_session_under_another_label_takes_this_machines_once() throws Exception {
        SiteApiRetryTest.FakeSite site = new SiteApiRetryTest.FakeSite().then(ME).then("""
                {"label":"Linux launcher on nas"}""").then(ME);
        SiteApi api = new SiteApi(SiteApiRetryTest.SITE, SiteApiRetryTest.SITE, "Linux launcher on nas", site,
                new SiteApiRetryTest.FakeClock());

        assertEquals("Linux launcher on nas", api.me("token").sessionLabel());
        assertEquals(List.of("GET /api/launcher/me", "POST /api/launcher/label"),
                site.sent.stream().map(r -> r.method() + " " + r.uri().getPath()).toList());
        assertEquals("Bearer token", site.sent.get(1).headers().firstValue("Authorization").orElse(""));

        api.me("token");
        assertEquals(3, site.sent.size(), "once a start");
    }

    @Test
    void a_session_with_this_label_or_a_refused_rename_keeps_its_label() throws Exception {
        SiteApiRetryTest.FakeSite same = new SiteApiRetryTest.FakeSite().then(ME);
        new SiteApi(SiteApiRetryTest.SITE, SiteApiRetryTest.SITE, "Linux launcher", same, new SiteApiRetryTest.FakeClock()).me("t");
        assertEquals(1, same.sent.size());

        SiteApiRetryTest.FakeSite refused = new SiteApiRetryTest.FakeSite().then(ME).then(404).then(ME);
        SiteApi api = new SiteApi(SiteApiRetryTest.SITE, SiteApiRetryTest.SITE, "Linux launcher on nas", refused,
                new SiteApiRetryTest.FakeClock());
        assertEquals("Linux launcher", api.me("t").sessionLabel(), "a website without the route");
        assertEquals(2, refused.sent.size());
        api.me("t");
        assertEquals(3, refused.sent.size(), "not asked again this start");
    }
}
