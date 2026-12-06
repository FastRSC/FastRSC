package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.awt.CardLayout;
import java.awt.datatransfer.Clipboard;
import java.awt.datatransfer.DataFlavor;
import java.awt.event.InputEvent;
import java.awt.event.MouseEvent;
import javax.swing.JButton;
import javax.swing.JPanel;
import javax.swing.SwingUtilities;
import javax.swing.TransferHandler;
import org.junit.jupiter.api.Test;

/** The signed-out window: the sign-in screen alone, Sign in in the code's place, the code selectable and copied. */
class SignInScreenTest {

    final Clipboard clipboard = new Clipboard("test");
    int started;
    int opened;

    @Test
    void signed_out_the_sign_in_screen_alone_signed_in_the_characters_and_the_rest() {
        JPanel list = new JPanel();
        SignInScreen screen = new SignInScreen(() -> started++, () -> opened++, () -> clipboard);
        JPanel center = new JPanel(new CardLayout());
        center.add(list, Window.LIST);
        center.add(screen.panel, Window.SIGN_IN);
        JButton account = new JButton("Wren ▾");
        JPanel actions = new JPanel();

        Window.showScreen(false, center, account, actions);
        assertTrue(screen.panel.isVisible());
        assertFalse(list.isVisible(), "no characters");
        assertFalse(account.isVisible(), "no account button: Sign in is on the screen");
        assertFalse(actions.isVisible(), "no Client, Folder or Play");

        Window.showScreen(true, center, account, actions);
        assertTrue(list.isVisible());
        assertFalse(screen.panel.isVisible());
        assertTrue(account.isVisible());
        assertTrue(actions.isVisible());

        Window.showScreen(false, center, account, actions);
        assertTrue(screen.panel.isVisible(), "signed out again: the sign-in screen");
        assertFalse(account.isVisible());
        assertFalse(actions.isVisible());
    }

    @Test
    void sign_in_gives_way_to_the_code_in_its_place_and_comes_back_when_the_sign_in_ends() {
        SignInScreen screen = new SignInScreen(() -> started++, () -> opened++, () -> clipboard);
        assertEquals(SignInScreen.BUTTON, screen.showing());
        assertEquals("Sign in", screen.signIn.getText());
        assertTrue(screen.signIn.isEnabled());
        assertFalse(screen.where.isVisible(), "no line above Sign in");

        screen.signIn.doClick(0);
        assertEquals(1, started);
        assertFalse(screen.signIn.isEnabled(), "one sign-in at a time, until its code shows");
        screen.signIn.doClick(0);
        assertEquals(1, started);

        screen.showCode("127.0.0.1:43620/link", "WDJB-MJHT");
        assertEquals(SignInScreen.CODE, screen.showing());
        assertTrue(screen.where.isVisible());
        assertEquals("Enter this code at ", screen.where.getText());
        assertEquals("127.0.0.1:43620/link", screen.link.getText());
        assertEquals("WDJB-MJHT", screen.code.getText());
        screen.link.doClick(0);
        assertEquals(1, opened);

        screen.showButton();
        assertEquals(SignInScreen.BUTTON, screen.showing(), "refused, lapsed or failed: Sign in again");
        assertTrue(screen.signIn.isEnabled(), "at once, not after the code's ten minutes");
        assertFalse(screen.where.isVisible());
        screen.signIn.doClick(0);
        assertEquals(2, started, "a new sign-in");
    }

    @Test
    void the_code_is_selected_whole_by_a_double_click_and_copied_by_copy_or_ctrl_c_and_neither_signs_in() throws Exception {
        SignInScreen screen = new SignInScreen(() -> started++, () -> opened++, () -> clipboard);
        screen.showCode("127.0.0.1:43620/link", "WDJB-MJHT");
        assertFalse(screen.code.isEditable());

        SwingUtilities.invokeAndWait(() -> {
            MouseEvent press = new MouseEvent(screen.code, MouseEvent.MOUSE_CLICKED, 0, InputEvent.BUTTON1_DOWN_MASK, 5, 5, 2,
                    false, MouseEvent.BUTTON1);
            screen.code.dispatchEvent(press);
        });
        SwingUtilities.invokeAndWait(() -> {});
        assertEquals("WDJB-MJHT", screen.code.getSelectedText(), "the whole code, across its dash");
        screen.code.getTransferHandler().exportToClipboard(screen.code, clipboard, TransferHandler.COPY);
        assertEquals("WDJB-MJHT", text(), "ctrl-C");

        clipboard.setContents(new java.awt.datatransfer.StringSelection(""), null);
        assertEquals("Copy", screen.copy.getText());
        int width = screen.copy.getPreferredSize().width;
        screen.copy.doClick(0);
        assertEquals("WDJB-MJHT", text(), "Copy, the code as shown");
        assertEquals("Copied", screen.copy.getText());
        assertEquals(width, screen.copy.getPreferredSize().width, "nothing moves");

        assertEquals(0, started, "neither starts a sign-in");
        assertEquals("WDJB-MJHT", screen.code.getText(), "nor changes the code");
        assertEquals(SignInScreen.CODE, screen.showing());
    }

    private String text() throws Exception {
        return (String) clipboard.getData(DataFlavor.stringFlavor);
    }
}
