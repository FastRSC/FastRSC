package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.StringReader;
import java.io.StringWriter;
import java.util.List;
import java.util.Properties;
import org.junit.jupiter.api.Test;

/**
 * The realm, the character and each realm's client kept across restarts in the launcher's settings, and what the window
 * opens on when a kept choice is no longer offered.
 */
class RememberedTest {

    static final List<String> NAMES = List.of("Wren", "Robin", "Ash", "Yarrow");

    @Test
    void the_choices_survive_a_restart() throws Exception {
        Properties settings = new Properties();
        settings.setProperty("port.kimchi", "47311");
        Remembered r = new Remembered(settings);
        assertTrue(r.realm("radium"));
        assertTrue(r.character("Ash"));
        assertTrue(r.client("radium", "apos"));
        assertTrue(r.client("kimchi", "idlersc"));

        StringWriter file = new StringWriter();
        settings.store(file, "fastrsc launcher: the last choices and the realms' ports");
        Properties read = new Properties();
        read.load(new StringReader(file.toString()));
        Remembered again = new Remembered(read);

        assertEquals("radium", again.realm());
        assertEquals("Ash", again.character());
        assertEquals("apos", again.client("radium"));
        assertEquals("idlersc", again.client("kimchi"), "a client a realm");
        assertEquals("47311", read.getProperty("port.kimchi"), "the other settings as they were");
    }

    @Test
    void nothing_kept_opens_on_the_defaults() {
        Remembered r = new Remembered(new Properties());
        assertNull(r.realm());
        assertNull(r.character());
        assertNull(r.client("kimchi"));
        assertEquals("kimchi", Remembered.pick(List.of("kimchi", "radium"), r.realm()), "the first realm");
        assertEquals(-1, Remembered.index(NAMES, r.character()), "no character: the window selects the first row");
        assertEquals("java", Remembered.pick(List.of("java", "idlersc", "custom"), r.client("kimchi")), "the first client");
    }

    @Test
    void a_kept_choice_no_longer_offered_gives_way_to_the_default_and_stays_kept() {
        Properties settings = new Properties();
        Remembered r = new Remembered(settings);
        r.realm("cabbage");
        r.character("Gone");
        r.client("kimchi", "apos");

        assertEquals("kimchi", Remembered.pick(List.of("kimchi", "radium"), r.realm()), "a realm no longer offered");
        assertEquals(-1, Remembered.index(NAMES, r.character()), "a character no longer the user's");
        assertEquals("java", Remembered.pick(List.of("java", "idlersc", "custom"), r.client("kimchi")),
                "a client that does not play the realm, or is gone from the release");
        assertNull(Remembered.pick(List.of(), r.realm()), "nothing offered yet");

        assertEquals("cabbage", r.realm());
        assertEquals("Gone", r.character());
        assertEquals("apos", r.client("kimchi"));
    }

    @Test
    void a_kept_choice_offered_is_the_one_opened_on() {
        Remembered r = new Remembered(new Properties());
        r.realm("radium");
        r.character("ash");
        r.client("radium", "apos");
        assertEquals("radium", Remembered.pick(List.of("kimchi", "radium"), r.realm()));
        assertEquals(2, Remembered.index(NAMES, r.character()), "a name in any case");
        assertEquals("apos", Remembered.pick(List.of("java", "rsc-c", "apos", "custom"), r.client("radium")));
        assertEquals("java", Remembered.pick(List.of("java", "idlersc", "custom"), r.client("kimchi")),
                "another realm's client is its own");
    }

    @Test
    void a_character_the_search_hides_is_found_again_once_it_clears() {
        Remembered r = new Remembered(new Properties());
        r.character("Ash");
        assertEquals(-1, Remembered.index(Window.shown(NAMES, "ro"), r.character()));
        assertEquals("Ash", r.character(), "the first row standing in is not kept");
        assertEquals(2, Remembered.index(Window.shown(NAMES, ""), r.character()));
    }

    @Test
    void only_a_change_is_written() {
        Remembered r = new Remembered(new Properties());
        assertTrue(r.character("Wren"));
        assertFalse(r.character("Wren"));
        assertTrue(r.character("Robin"));
        assertTrue(r.client("kimchi", "java"));
        assertFalse(r.client("kimchi", "java"));
    }
}
