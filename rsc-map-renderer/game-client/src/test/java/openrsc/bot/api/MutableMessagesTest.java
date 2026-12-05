package openrsc.bot.api;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;

class MutableMessagesTest {

    private static final ServerMessage GLOBAL =
            new ServerMessage(0, 3, "@cya@Global$@ora@[@gre@Someone@ora@]: @cya@hello all", null, null);

    private static final ServerMessage MOD_GLOBAL =
            new ServerMessage(0, 3, "@cya@Global$@ora@[@yel@Mod@ora@][@gre@Someone@ora@]: @cya@hello all", null, null);

    private static final ServerMessage CLERK =
            ServerMessage.plain("Would you like to be teleport to Varrock centre for 1000 gold?");

    @Test
    void globalChatIsAPlayersLine() {
        assertTrue(Messages.globalChat(GLOBAL));
        assertTrue(Messages.globalChat(MOD_GLOBAL));
        assertTrue(Messages.fromAPlayer(GLOBAL));
        assertFalse(Messages.globalChat(CLERK));
        assertFalse(Messages.globalChat(ServerMessage.plain("@whi@Add @gre@Global$@whi@ as a friend")));
    }

    @Test
    void globalChatLeavesTheLastLinesAndTheirTickAlone() {
        MutableMessages m = new MutableMessages();
        m.messageReceived(CLERK, 10);
        m.bundlePublished();
        m.messageReceived(GLOBAL, 11);
        m.bundlePublished();
        m.messageReceived(MOD_GLOBAL, 12);
        m.bundlePublished();

        Messages s = m.snapshot();
        assertEquals(10, s.lastTick());
        assertEquals(10, s.lastServerLineTick());
        assertEquals(List.of(CLERK.text()), s.lastText());
        assertEquals(List.of(MOD_GLOBAL.text()), s.thisTickText());
        assertEquals(List.of(), s.thisTickServerText());
        assertEquals(Integer.MAX_VALUE, new MutableMessages().snapshot().ticksSince(20));
        assertEquals(10, s.ticksSince(20));
    }

    @Test
    void aBundleKeepsOnlyItsOwnLinesAsTheLast() {
        MutableMessages m = new MutableMessages();
        m.messageReceived(GLOBAL, 5);
        m.messageReceived(CLERK, 5);
        m.bundlePublished();

        Messages s = m.snapshot();
        assertEquals(List.of(CLERK.text()), s.lastText());
        assertEquals(List.of(GLOBAL.text(), CLERK.text()), s.thisTickText());
        assertEquals(5, s.lastTick());
    }
}
