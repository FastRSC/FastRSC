package fastrsc.launcher;

import java.awt.BorderLayout;
import java.awt.CardLayout;
import java.awt.Dimension;
import java.awt.FlowLayout;
import java.awt.GridBagLayout;
import java.awt.GridLayout;
import java.awt.datatransfer.Clipboard;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.util.function.Supplier;
import javax.swing.BorderFactory;
import javax.swing.Box;
import javax.swing.JButton;
import javax.swing.JLabel;
import javax.swing.JPanel;
import javax.swing.JTextField;
import javax.swing.SwingConstants;
import javax.swing.SwingUtilities;

/**
 * The window's screen while signed out: Sign in alone, where the code goes. Pressed, the code takes its place, under the
 * line that says where to type it, until the sign-in ends and Sign in is back. The code is selectable text (a double
 * click selects it whole) with Copy beside it.
 */
final class SignInScreen {

    static final String BUTTON = "button";
    static final String CODE = "code";

    final JPanel panel = Theme.clear(new JPanel(new GridBagLayout()));
    final JButton signIn = Window.clickOnly(Theme.primary(new JButton("Sign in")));
    final JLabel where = new JLabel("Enter this code at ");
    /** The page to type the code on, opened in the browser again on each click: the sign-in waiting goes on, its code kept. */
    final JButton link;
    final JTextField code = new JTextField(" ");
    final JButton copy;
    private final JPanel whereRow = Theme.clear(new JPanel(new FlowLayout(FlowLayout.CENTER, 0, 0)));
    private final JPanel slot = Theme.clear(new JPanel(new CardLayout()));

    /** {@code start} begins a sign-in, Sign in pressed; {@code openLink} opens the code's page. */
    SignInScreen(Runnable start, Runnable openLink, Supplier<Clipboard> clipboard) {
        link = Window.link(new JButton(" "), 15f, openLink);
        copy = Window.copyButton(code::getText, clipboard);
        where.setFont(where.getFont().deriveFont(15f));
        where.setForeground(Theme.TEXT_2);
        whereRow.add(where);
        whereRow.add(link);

        code.setFont(Theme.mono(44f));
        code.setForeground(Theme.TEXT);
        code.setEditable(false);
        code.setOpaque(false);
        code.setBorder(BorderFactory.createEmptyBorder());
        code.setHorizontalAlignment(SwingConstants.CENTER);
        code.putClientProperty("html.disable", Boolean.TRUE);
        code.addMouseListener(new MouseAdapter() {
            @Override
            public void mouseClicked(MouseEvent e) {
                if (SwingUtilities.isLeftMouseButton(e) && e.getClickCount() == 2) {
                    SwingUtilities.invokeLater(code::selectAll);
                }
            }
        });
        // Copy at the code's right and as wide a space at its left, so the code stays centred under the line.
        JPanel codeRow = Theme.clear(new JPanel(new BorderLayout(8, 0)));
        codeRow.add(Box.createHorizontalStrut(copy.getPreferredSize().width), BorderLayout.WEST);
        codeRow.add(code, BorderLayout.CENTER);
        JPanel copyHolder = Theme.clear(new JPanel(new GridBagLayout()));
        copyHolder.add(copy);
        codeRow.add(copyHolder, BorderLayout.EAST);

        signIn.setPreferredSize(new Dimension(Math.max(120, signIn.getPreferredSize().width), 36));
        signIn.addActionListener(e -> {
            signIn.setEnabled(false);
            start.run();
        });
        JPanel buttonHolder = Theme.clear(new JPanel(new GridBagLayout()));
        buttonHolder.add(signIn);
        slot.add(buttonHolder, BUTTON);
        slot.add(codeRow, CODE);

        JPanel box = Theme.clear(new JPanel(new GridLayout(2, 1, 0, 16)));
        box.add(whereRow);
        box.add(slot);
        panel.add(box);
        showButton();
    }

    /** Sign in, enabled, in the code's place; the line above it empty, its room kept. */
    void showButton() {
        code.setText(" ");
        link.setText(" ");
        where.setVisible(false);
        link.setVisible(false);
        signIn.setEnabled(true);
        ((CardLayout) slot.getLayout()).show(slot, BUTTON);
    }

    /** {@code userCode} in Sign in's place, under the line naming {@code at}, the page to type it on. */
    void showCode(String at, String userCode) {
        link.setText(at);
        code.setText(userCode);
        code.setCaretPosition(0);
        where.setVisible(true);
        link.setVisible(true);
        ((CardLayout) slot.getLayout()).show(slot, CODE);
    }

    /** What shows in the code's place: {@link #BUTTON} or {@link #CODE}. */
    String showing() {
        return signIn.getParent().isVisible() ? BUTTON : CODE;
    }
}
