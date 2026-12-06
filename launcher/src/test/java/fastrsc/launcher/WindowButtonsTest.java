package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import javax.swing.JButton;
import javax.swing.JTable;
import javax.swing.table.DefaultTableModel;
import org.junit.jupiter.api.Test;

class WindowButtonsTest {

    @Test
    void set_selected_stays_enabled_while_the_rows_are_put_back_and_a_click_takes_no_focus() {
        DefaultTableModel model = new DefaultTableModel(new Object[][] {{"Wren"}, {"Robin"}, {"Ash"}, {"Birch"}}, new Object[] {"name"});
        JTable table = new JTable(model);
        JButton setSelected = Window.clickOnly(new JButton("Set selected"));
        boolean[] restoring = {false};
        Window.enableOnSelection(table, setSelected, () -> restoring[0]);
        table.setRowSelectionInterval(1, 2);
        assertTrue(setSelected.isEnabled());

        List<Object> changes = new ArrayList<>();
        setSelected.addPropertyChangeListener("enabled", e -> changes.add(e.getNewValue()));
        restoring[0] = true;
        model.fireTableDataChanged();
        assertEquals(0, table.getSelectedRowCount(), "the rows shown again drop the selection");
        table.addRowSelectionInterval(1, 2);
        restoring[0] = false;
        assertEquals(List.of(), changes, "never disabled, so the focus is never handed on to the client list");
        assertArrayEquals(new int[] {1, 2}, table.getSelectedRows());

        table.clearSelection();
        assertFalse(setSelected.isEnabled(), "nothing selected by the user: nothing to set");
        for (JButton b : List.of(setSelected, Window.clickOnly(new JButton("Set all")), Window.clickOnly(new JButton("Play")))) {
            assertFalse(b.isRequestFocusEnabled(), b.getText() + ": a click leaves the focus where it was");
            assertTrue(b.isFocusable(), b.getText() + ": the keyboard still reaches it");
        }
    }
}
