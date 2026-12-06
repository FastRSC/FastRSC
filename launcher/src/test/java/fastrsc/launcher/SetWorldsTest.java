package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Set all and Set selected: one world written to several characters' files, each as one row's choice is, every one tried;
 * Set all's characters the ones the search shows.
 */
class SetWorldsTest {

    static final List<String> NAMES = List.of("Wren", "Robin", "Ash", "Yarrow");

    @TempDir
    Path dir;

    Characters characters;

    @BeforeEach
    void files() throws Exception {
        characters = new Characters(dir);
        characters.ensure("kimchi", NAMES);
        characters.ensure("radium", NAMES);
    }

    @Test
    void set_all_writes_every_character_of_the_realm_and_no_other_realm() throws Exception {
        assertEquals(Map.of(), characters.writeEach(Window.shown(NAMES, ""), "kimchi", "2"));
        for (String n : NAMES) {
            assertEquals("2", characters.world(n, "kimchi"), n);
            assertEquals(Characters.DEFAULT, characters.world(n, "radium"), n + " in the other realm");
        }
    }

    @Test
    void set_all_under_a_search_writes_only_the_characters_shown() throws Exception {
        List<String> shown = Window.shown(NAMES, "rO");
        assertEquals(List.of("Robin", "Yarrow"), shown, "a name holding the search, any case, in the table's order");
        assertEquals(Map.of(), characters.writeEach(shown, "kimchi", "3"));
        assertEquals("3", characters.world("Robin", "kimchi"));
        assertEquals("3", characters.world("Yarrow", "kimchi"));
        assertEquals(Characters.DEFAULT, characters.world("Wren", "kimchi"));
        assertEquals(Characters.DEFAULT, characters.world("Ash", "kimchi"));
    }

    @Test
    void set_all_asks_first_and_writes_only_once_confirmed() throws Exception {
        Window.Choice two = new Window.Choice("2", "2    30");
        List<String> asked = new java.util.ArrayList<>();
        assertFalse(Window.setAllIfConfirmed(NAMES.size(), two, q -> asked.add(q) && false,
                () -> characters.writeEach(NAMES, "kimchi", "2")));
        assertEquals(List.of("Set the world of all 4 characters shown to World 2?"), asked);
        for (String n : NAMES) {
            assertEquals(Characters.DEFAULT, characters.world(n, "kimchi"), n + ": cancelled, nothing written");
        }
        assertTrue(Window.setAllIfConfirmed(NAMES.size(), two, q -> true, () -> characters.writeEach(NAMES, "kimchi", "2")));
        for (String n : NAMES) {
            assertEquals("2", characters.world(n, "kimchi"), n + ": confirmed, written");
        }
        assertEquals("Set the world of the 1 character shown to Default (3)?",
                Window.setAllQuestion(1, new Window.Choice(Characters.DEFAULT, "Default (3)")));
        assertEquals("Set the world of all 1,200 characters shown to World 12?",
                Window.setAllQuestion(1200, new Window.Choice("12", "12    Full")));
    }

    @Test
    void a_blank_search_shows_everyone_and_one_matching_nobody_shows_none() {
        assertEquals(NAMES, Window.shown(NAMES, "  "));
        assertEquals(List.of(), Window.shown(NAMES, "zz"));
    }

    @Test
    void set_selected_writes_only_the_selected() throws Exception {
        assertEquals(Map.of(), characters.writeEach(List.of("Wren", "Ash"), "kimchi", "1"));
        assertEquals("1", characters.world("Wren", "kimchi"));
        assertEquals("1", characters.world("Ash", "kimchi"));
        assertEquals(Characters.DEFAULT, characters.world("Robin", "kimchi"));
        assertEquals(Characters.DEFAULT, characters.world("Yarrow", "kimchi"));
    }

    @Test
    void default_is_written_back_as_default() throws Exception {
        characters.writeEach(NAMES, "kimchi", "2");
        assertEquals(Map.of(), characters.writeEach(List.of("Robin", "Ash"), "kimchi", Characters.DEFAULT));
        assertEquals(Characters.DEFAULT, characters.world("Robin", "kimchi"));
        assertEquals(Characters.DEFAULT, characters.world("Ash", "kimchi"));
        assertEquals("2", characters.world("Wren", "kimchi"));
        assertEquals(List.of("world=default"), Files.readAllLines(characters.file("Robin", "kimchi")));
    }

    @Test
    void a_failing_write_in_the_middle_is_said_and_the_rest_are_written() throws Exception {
        Path robin = characters.file("Robin", "kimchi");
        Files.delete(robin);
        Files.createDirectories(robin.resolve("in-the-way"));

        Map<String, String> failed = characters.writeEach(List.of("Wren", "Robin", "Ash"), "kimchi", "2");

        assertEquals(List.of("Robin"), List.copyOf(failed.keySet()));
        assertEquals("2", characters.world("Wren", "kimchi"), "the one before the failure");
        assertEquals("2", characters.world("Ash", "kimchi"), "the one after the failure");
        assertTrue(Window.notWritten(failed).startsWith("Robin's world could not be written: "),
                "one failure said as one row's is: " + Window.notWritten(failed));
    }

    @Test
    void every_failure_is_named() throws Exception {
        Path robin = characters.file("Robin", "kimchi");
        Files.delete(robin);
        Files.createDirectories(robin.resolve("in-the-way"));

        Map<String, String> failed = characters.writeEach(List.of("Wren", "Robin", "not/a name", "Ash"), "kimchi", "2");

        assertEquals(List.of("Robin", "not/a name"), List.copyOf(failed.keySet()), "in the order tried");
        assertEquals("2", characters.world("Wren", "kimchi"));
        assertEquals("2", characters.world("Ash", "kimchi"));
        String said = Window.notWritten(failed);
        assertTrue(said.startsWith("Robin's world could not be written: "), said);
        assertTrue(said.contains("; not/a name's world could not be written: not a character's name: not/a name"), said);
    }
}
