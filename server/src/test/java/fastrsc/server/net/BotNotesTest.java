package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.List;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.json.JsonMapper;

class BotNotesTest {

    /** A status of one line, template 1: the number 12,345, an NPC's def (kind 1, id 4) and a text, {@code a*"b"*}. */
    private static final byte[] STATUS = {
        1, 1, 0, 0, 0, 1, 3,
        4, 0x40, (byte) 0xc8, 0x1c, (byte) 0x80, 0, 0, 0, 0,
        6, 1, 0, 0, 0, 4,
        5, 0, 6, 'a', '*', '"', 'b', '"', '*'};

    @Test
    void a_status_reads_as_the_page_reads_it_each_def_named_by_the_world() {
        BotNotes.Names names = (kind, id) -> kind == 1 && id == 4 ? "Goblin" : null;
        String json = BotNotes.status(STATUS, names);
        assertEquals("{\"md\":true,\"lines\":[{\"t\":1,\"v\":[12345,{\"def\":\"npc\",\"id\":4,\"name\":\"Goblin\"},\"a*\\\"b\\\"*\"]}]}", json);
        assertEquals("a*\"b\"*", JsonMapper.builder().build().readTree(json).at("/lines/0/v/2").asString(), "JSON that reads");
        assertEquals("{\"def\":\"npc\",\"id\":4}", JsonMapper.builder().build().readTree(BotNotes.status(STATUS, BotNotes.Names.NONE))
                .at("/lines/0/v/1").toString(), "a def the world does not name");
        assertEquals("null", BotNotes.status(new byte[0], names), "no status");
    }

    @Test
    void a_log_entry_reads_with_its_tick_and_a_text_whole() {
        byte[] entry = {0, 0, 1, 0, 1, -1, -1, -1, -1, 1, 5, 0, 2, 'h', 'i'};
        assertEquals("{\"tick\":256,\"md\":true,\"line\":{\"text\":\"hi\"}}", BotNotes.entry(entry, BotNotes.Names.NONE));
        byte[] half = {0, 0, 0, 1, 0, -1, -1, -1, -1, 1, 4, 0x3f, (byte) 0xf8, 0, 0, 0, 0, 0, 0};
        assertEquals("{\"tick\":1,\"md\":false,\"line\":{\"text\":1.5}}", BotNotes.entry(half, BotNotes.Names.NONE));
    }

    @Test
    void bytes_past_a_note_or_an_unknown_value_are_malformed() {
        byte[] longer = java.util.Arrays.copyOf(STATUS, STATUS.length + 1);
        assertThrows(EngineFrames.Malformed.class, () -> BotNotes.status(longer, BotNotes.Names.NONE));
        byte[] unknown = {1, 1, 0, 0, 0, 0, 1, 9};
        assertThrows(EngineFrames.Malformed.class, () -> BotNotes.status(unknown, BotNotes.Names.NONE));
    }

    @Test
    void a_status_kept_gets_its_templates_parts_and_needs_no_program() {
        String ir = "{\"version\":1,\"body\":[{\"k\":\"x\",\"s\":\"]}\\\"\"}],\"templates\":[[\"a \",\"\"],[\"Killed \\\"\",\" \",\", \",\"!\"]],\"end\":2}";
        String templates = BotNotes.templates(ir);
        assertEquals("[[\"a \",\"\"],[\"Killed \\\"\",\" \",\", \",\"!\"]]", templates);
        List<List<String>> parts = BotNotes.parts(templates);
        assertEquals(List.of(List.of("a ", ""), List.of("Killed \"", " ", ", ", "!")), parts);
        assertEquals("{\"md\":true,\"lines\":[{\"parts\":[\"Killed \\\"\",\" \",\", \",\"!\"],\"v\":[12345,{\"def\":\"npc\",\"id\":4},\"a*\\\"b\\\"*\"]}]}",
                BotNotes.status(STATUS, BotNotes.Names.NONE, parts));
        assertEquals("{\"md\":true,\"lines\":[{\"parts\":[\"\",\"\",\"\",\"\"],\"v\":[12345,{\"def\":\"npc\",\"id\":4},\"a*\\\"b\\\"*\"]}]}",
                BotNotes.status(STATUS, BotNotes.Names.NONE, List.of()), "a template not found: its values alone");
        assertEquals("[]", BotNotes.templates("{\"version\":1}"));
        assertEquals("[]", BotNotes.templates("not json"));
        assertEquals(List.of(), BotNotes.parts("[[1]]"));
    }
}
