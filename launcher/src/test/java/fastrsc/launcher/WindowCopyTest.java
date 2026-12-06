package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.awt.Component;
import java.awt.datatransfer.Clipboard;
import java.awt.datatransfer.DataFlavor;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import javax.swing.JButton;
import javax.swing.JComponent;
import javax.swing.JLabel;
import javax.swing.JPanel;
import javax.swing.JPasswordField;
import javax.swing.JTable;
import javax.swing.SwingUtilities;
import javax.swing.TransferHandler;
import javax.swing.table.DefaultTableModel;
import org.junit.jupiter.api.Test;

/** What the window copies: a character's name from the table, each of Custom's details by its Copy. */
class WindowCopyTest {

    final Clipboard clipboard = new Clipboard("test");

    @Test
    void copying_rows_copies_only_their_names_one_a_line_in_the_tables_order() throws Exception {
        JTable table = new JTable(new DefaultTableModel(new Object[][] {{"Wren", "Default (1)", "—"}, {"Robin", "2", "world 2"},
                {"Ash", "3", "—"}}, new Object[] {"Character", "World", "Online"}));
        table.setTransferHandler(Window.namesOnCopy());

        table.setRowSelectionInterval(1, 1);
        table.getTransferHandler().exportToClipboard(table, clipboard, TransferHandler.COPY);
        assertEquals("Robin", text());

        table.setRowSelectionInterval(2, 2);
        table.addRowSelectionInterval(0, 0);
        table.getTransferHandler().exportToClipboard(table, clipboard, TransferHandler.COPY);
        assertEquals("Wren\nAsh", text());
    }

    @Test
    void each_of_customs_copies_copies_its_whole_value_and_says_copied_at_its_width() throws Exception {
        JPanel custom = new JPanel();
        Map<String, JComponent> values = new LinkedHashMap<>();
        Map<String, String> full = new LinkedHashMap<>();
        Window.buildCustom(custom, values, full, () -> clipboard);
        full.put("Host", "127.0.0.1");
        full.put("Port", "43594");
        full.put("Username", "Wren");
        full.put("Password", "abcdefghij0123456789");
        full.put("RSA exponent", "65537");
        full.put("RSA modulus", "1234567890123456789012345678901234567890");
        assertEquals(List.of("Host", "Port", "Username", "Password", "RSA exponent", "RSA modulus"), List.copyOf(values.keySet()));

        JPasswordField password = assertInstanceOf(JPasswordField.class, values.get("Password"));
        password.setText(full.get("Password"));
        assertNotEquals((char) 0, password.getEchoChar(), "the password hidden until its eye shows it");

        Component[] parts = custom.getComponents();
        for (String name : full.keySet()) {
            int at = List.of(parts).indexOf(labelled(parts, name));
            JButton copy = assertInstanceOf(JButton.class, parts[at + 2], name + "'s Copy beside its value");
            assertEquals("Copy", copy.getText());
            assertFalse(copy.isRequestFocusEnabled(), name + "'s Copy takes no focus from a click");
            assertTrue(copy.isFocusable(), name + "'s Copy reached by Tab");
            int width = copy.getPreferredSize().width;
            copy.doClick(0);
            assertEquals(full.get(name), text(), name);
            assertEquals("Copied", copy.getText(), name);
            assertEquals(width, copy.getPreferredSize().width, name + ": nothing moves");
        }
        JButton last = (JButton) parts[parts.length - 1];
        long end = System.nanoTime() + 5_000_000_000L;
        String[] shown = {""};
        while (System.nanoTime() < end) {
            SwingUtilities.invokeAndWait(() -> shown[0] = last.getText());
            if (shown[0].equals("Copy")) {
                break;
            }
            Thread.sleep(50);
        }
        assertEquals("Copy", shown[0], "back to Copy after a moment");
    }

    private static JLabel labelled(Component[] parts, String name) {
        for (Component c : parts) {
            if (c instanceof JLabel l && name.equals(l.getText())) {
                return l;
            }
        }
        throw new AssertionError("no label " + name);
    }

    private String text() throws Exception {
        return (String) clipboard.getData(DataFlavor.stringFlavor);
    }
}
