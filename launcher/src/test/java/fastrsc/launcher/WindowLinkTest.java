package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.awt.Cursor;
import java.awt.event.ActionEvent;
import java.awt.event.KeyEvent;
import java.awt.font.TextAttribute;
import javax.swing.JButton;
import javax.swing.JComponent;
import javax.swing.KeyStroke;
import org.junit.jupiter.api.Test;

/** The code card's address: a link to the sign-in's page. */
class WindowLinkTest {

    @Test
    void the_link_opens_on_a_click_enter_or_space_in_the_link_colour_under_the_hand() {
        int[] opened = {0};
        JButton link = Window.link(new JButton("127.0.0.1:43620/link"), 15f, () -> opened[0]++);
        assertEquals(Theme.ACCENT_TEXT, link.getForeground());
        assertEquals(TextAttribute.UNDERLINE_ON, link.getFont().getAttributes().get(TextAttribute.UNDERLINE));
        assertEquals(15f, link.getFont().getSize2D());
        assertEquals(Cursor.HAND_CURSOR, link.getCursor().getType());
        assertTrue(link.isFocusable(), "the keyboard reaches it");
        assertFalse(link.isRequestFocusEnabled(), "a click leaves the focus where it was");

        link.doClick(0);
        assertEquals(1, opened[0], "a click");
        type(link, KeyEvent.VK_ENTER);
        assertEquals(2, opened[0], "Enter");
        type(link, KeyEvent.VK_SPACE);
        assertEquals(3, opened[0], "Space");
    }

    /** {@code key} pressed and released on {@code b} while it has the focus. */
    private static void type(JButton b, int key) {
        for (boolean released : new boolean[] {false, true}) {
            Object name = b.getInputMap(JComponent.WHEN_FOCUSED).get(KeyStroke.getKeyStroke(key, 0, released));
            b.getActionMap().get(name).actionPerformed(new ActionEvent(b, ActionEvent.ACTION_PERFORMED, String.valueOf(name)));
        }
    }
}
