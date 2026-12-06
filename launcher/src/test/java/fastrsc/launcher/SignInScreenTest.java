package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.awt.CardLayout;
import java.awt.Component;
import java.awt.Rectangle;
import java.awt.datatransfer.Clipboard;
import java.awt.datatransfer.DataFlavor;
import java.awt.datatransfer.StringSelection;
import java.awt.event.InputEvent;
import java.awt.event.MouseEvent;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import javax.swing.JButton;
import javax.swing.JLabel;
import javax.swing.JPanel;
import javax.swing.SwingUtilities;
import javax.swing.TransferHandler;
import org.junit.jupiter.api.Test;

/** The signed-out window: the sign-in screen alone, its code waiting, selectable and copied; the sign-ins behind it. */
class SignInScreenTest {

    final Clipboard clipboard = new Clipboard("test");
    int opened;

    SignInScreen screen() {
        SignInScreen s = new SignInScreen("127.0.0.1:43620/link", () -> opened++, () -> clipboard);
        s.panel.setSize(728, 400);
        s.panel.doLayout();
        return s;
    }

    @Test
    void signed_out_the_sign_in_screen_alone_signed_in_the_characters_and_the_rest() {
        JPanel list = new JPanel();
        SignInScreen screen = screen();
        JPanel center = new JPanel(new CardLayout());
        center.add(list, Window.LIST);
        center.add(screen.panel, Window.SIGN_IN);
        JButton account = new JButton("Wren ▾");
        JPanel actions = new JPanel();

        Window.showScreen(false, center, account, actions);
        assertTrue(screen.panel.isVisible());
        assertFalse(list.isVisible(), "no characters");
        assertFalse(account.isVisible(), "no account button");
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
    void the_users_words_the_code_centred_copy_on_its_line_and_nothing_moves_from_waiting_to_a_code_to_the_next() {
        SignInScreen screen = screen();
        assertEquals("Welcome to FastRSC", screen.heading.getText());
        assertEquals("Enter this code at 127.0.0.1:43620/link to log in.", hint(screen));
        screen.link.doClick(0);
        assertEquals(1, opened, "the link opens the page");

        assertNull(screen.shownCode(), "waiting for the first code");
        assertEquals(SignInScreen.PLACEHOLDER, screen.code.getText());
        assertFalse(screen.code.isEnabled());
        assertFalse(screen.copy.isEnabled(), "nothing to copy");
        List<Rectangle> waiting = bounds(screen);

        Rectangle code = screen.code.getBounds();
        Rectangle copy = screen.copy.getBounds();
        assertEquals(728 / 2, code.x + code.width / 2, 1, "the code on the window's width");
        assertTrue(code.y < 200 && code.y + code.height > 200, "the code across the middle");
        assertTrue(Math.abs((copy.y + copy.height / 2) - 200) <= 1, "Copy centred on the code's capitals, the middle");
        assertTrue(screen.heading.getY() + screen.heading.getHeight() < code.y, "the heading above");
        assertTrue(screen.hint.getY() > code.y + code.height, "the hint below");
        assertEquals(728 / 2, screen.heading.getX() + screen.heading.getWidth() / 2, 1);
        assertEquals(728 / 2, screen.hint.getX() + screen.hint.getWidth() / 2, 1);

        screen.showCode("WDJB-MJHT");
        screen.panel.doLayout();
        assertEquals("WDJB-MJHT", screen.shownCode());
        assertTrue(screen.code.isEnabled());
        assertTrue(screen.copy.isEnabled());
        assertEquals(waiting, bounds(screen), "the code in the placeholder's place");

        screen.showCode("KQRT-BCDF");
        screen.panel.doLayout();
        assertEquals("KQRT-BCDF", screen.shownCode(), "a lapsed code's successor in its place");
        assertEquals(waiting, bounds(screen));

        screen.showWaiting();
        screen.panel.doLayout();
        assertNull(screen.shownCode());
        assertEquals(waiting, bounds(screen));
    }

    @Test
    void the_code_is_selected_whole_by_a_double_click_and_copied_by_copy_or_ctrl_c_and_left_as_it_is() throws Exception {
        SignInScreen screen = screen();
        screen.showCode("WDJB-MJHT");
        assertFalse(screen.code.isEditable());

        SwingUtilities.invokeAndWait(() -> screen.code.dispatchEvent(new MouseEvent(screen.code, MouseEvent.MOUSE_CLICKED, 0,
                InputEvent.BUTTON1_DOWN_MASK, 5, 5, 2, false, MouseEvent.BUTTON1)));
        SwingUtilities.invokeAndWait(() -> {});
        assertEquals("WDJB-MJHT", screen.code.getSelectedText(), "the whole code, across its dash");
        screen.code.getTransferHandler().exportToClipboard(screen.code, clipboard, TransferHandler.COPY);
        assertEquals("WDJB-MJHT", text(), "ctrl-C");

        clipboard.setContents(new StringSelection(""), null);
        assertEquals("Copy", screen.copy.getText());
        int width = screen.copy.getPreferredSize().width;
        screen.copy.doClick(0);
        assertEquals("WDJB-MJHT", text(), "Copy, the code as shown");
        assertEquals("Copied", screen.copy.getText());
        assertEquals(width, screen.copy.getPreferredSize().width, "nothing moves");
        assertEquals("WDJB-MJHT", screen.shownCode(), "the code left as it is");
    }

    @Test
    void a_lapsed_or_refused_code_is_followed_at_once_and_other_failures_back_off_until_one_is_approved() throws Exception {
        List<String> events = new ArrayList<>();
        MachineStore.Machine approved = new MachineStore.Machine("http://site", "tok", "box");
        List<SignIn.Attempt> script = new ArrayList<>(List.of(
                code -> {
                    code.accept("AAAA-AAAA");
                    throw new SignIn.Lapsed("the code lapsed: sign in again");
                },
                code -> {
                    code.accept("BBBB-BBBB");
                    throw new SignIn.Denied();
                },
                code -> {
                    throw new IOException("the website cannot be reached");
                },
                code -> {
                    throw new IOException("the website cannot be reached");
                },
                code -> {
                    code.accept("CCCC-CCCC");
                    throw new IOException("HTTP 503");
                },
                code -> {
                    code.accept("DDDD-DDDD");
                    return approved;
                }));
        MachineStore.Machine m = SignIn.untilApproved(code -> script.removeFirst().run(code), c -> events.add("code " + c),
                () -> events.add("no code"), f -> events.add("said " + f), ms -> events.add("wait " + ms));
        assertEquals(approved, m);
        assertEquals(List.of("code AAAA-AAAA", "code BBBB-BBBB",
                "no code", "said Not signed in: the website cannot be reached", "wait 2000",
                "no code", "said Not signed in: the website cannot be reached", "wait 4000",
                "code CCCC-CCCC", "no code", "said Not signed in: HTTP 503", "wait 2000",
                "code DDDD-DDDD"), events);
    }

    @Test
    void the_wait_doubles_to_a_minute() throws Exception {
        List<Long> waits = new ArrayList<>();
        int[] tries = {0};
        SignIn.untilApproved(code -> {
            if (++tries[0] <= 7) {
                throw new IOException("offline");
            }
            code.accept("WDJB-MJHT");
            return new MachineStore.Machine("http://site", "tok", "box");
        }, c -> {}, () -> {}, f -> {}, waits::add);
        assertEquals(List.of(2_000L, 4_000L, 8_000L, 16_000L, 32_000L, 60_000L, 60_000L), waits);
    }

    private static List<Rectangle> bounds(SignInScreen s) {
        return List.of(s.heading.getBounds(), s.code.getBounds(), s.copy.getBounds(), s.hint.getBounds());
    }

    private static String hint(SignInScreen s) {
        StringBuilder b = new StringBuilder();
        for (Component c : s.hint.getComponents()) {
            b.append(c instanceof JLabel l ? l.getText() : ((JButton) c).getText());
        }
        return b.toString();
    }

    private String text() throws Exception {
        return (String) clipboard.getData(DataFlavor.stringFlavor);
    }
}
