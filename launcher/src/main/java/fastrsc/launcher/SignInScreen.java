package fastrsc.launcher;

import java.awt.Component;
import java.awt.Container;
import java.awt.Dimension;
import java.awt.FlowLayout;
import java.awt.Font;
import java.awt.Insets;
import java.awt.LayoutManager;
import java.awt.datatransfer.Clipboard;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.font.FontRenderContext;
import java.util.function.Supplier;
import javax.swing.BorderFactory;
import javax.swing.JButton;
import javax.swing.JLabel;
import javax.swing.JPanel;
import javax.swing.JRootPane;
import javax.swing.JTextField;
import javax.swing.SwingConstants;
import javax.swing.SwingUtilities;

/**
 * The window's screen while signed out, the user's layout: Welcome to FastRSC; the code at the window's vertical centre,
 * Copy beside it on its line; under it, smaller, where to type it. The code is selectable text (a double click selects
 * it whole); until one is given, its place holds a dim placeholder of its shape, and nothing moves when it comes.
 */
final class SignInScreen {

    /** What the code's place shows while there is no code: its shape, dim. */
    static final String PLACEHOLDER = "····-····";

    final JPanel panel = Theme.clear(new JPanel());
    final JLabel heading = new JLabel("Welcome to FastRSC", SwingConstants.CENTER);
    final JTextField code = new JTextField(PLACEHOLDER);
    final JButton copy;
    /** The page to type the code on, opened in the browser on each click. */
    final JButton link;
    final JPanel hint = Theme.clear(new JPanel(new FlowLayout(FlowLayout.CENTER, 0, 0)));

    /** {@code at} the page's address as shown, {@code openLink} opens it. */
    SignInScreen(String at, Runnable openLink, Supplier<Clipboard> clipboard) {
        heading.setFont(Theme.font(Theme.FONT_SEMIBOLD, Font.PLAIN, 24f));
        heading.setForeground(Theme.TEXT);

        code.setFont(Theme.mono(44f));
        code.setForeground(Theme.TEXT);
        code.setDisabledTextColor(Theme.LINE_STRONG);
        code.setEditable(false);
        code.setOpaque(false);
        code.setBorder(BorderFactory.createEmptyBorder());
        code.setHorizontalAlignment(SwingConstants.CENTER);
        code.setColumns(PLACEHOLDER.length());
        code.addMouseListener(new MouseAdapter() {
            @Override
            public void mouseClicked(MouseEvent e) {
                if (SwingUtilities.isLeftMouseButton(e) && e.getClickCount() == 2 && code.isEnabled()) {
                    SwingUtilities.invokeLater(code::selectAll);
                }
            }
        });
        copy = Window.copyButton(code::getText, clipboard);

        link = Window.link(new JButton(at), 14f, openLink);
        JLabel before = new JLabel("Enter this code at ");
        JLabel after = new JLabel(" to log in.");
        for (JLabel l : new JLabel[] {before, after}) {
            l.setFont(Theme.font(Theme.FONT, Font.PLAIN, 14f));
            l.setForeground(Theme.TEXT_2);
        }
        hint.add(before);
        hint.add(link);
        hint.add(after);

        panel.setLayout(new Centred(heading, code, copy, hint));
        panel.add(heading);
        panel.add(code);
        panel.add(copy);
        panel.add(hint);
        showWaiting();
    }

    /** No code: the placeholder in its place, Copy off; the focus, if either had it, not handed on to the link. */
    void showWaiting() {
        if ((code.isFocusOwner() || copy.isFocusOwner()) && panel.getRootPane() != null) {
            panel.getRootPane().requestFocusInWindow();
        }
        code.setText(PLACEHOLDER);
        code.setEnabled(false);
        copy.setEnabled(false);
    }

    /** {@code userCode} in the code's place, selectable, Copy on. */
    void showCode(String userCode) {
        code.setColumns(Math.max(PLACEHOLDER.length(), userCode.length()));
        code.setText(userCode);
        code.setCaretPosition(0);
        code.setEnabled(true);
        copy.setEnabled(true);
    }

    /** The code shown; null while there is none. */
    String shownCode() {
        return code.isEnabled() ? code.getText() : null;
    }

    /**
     * The screen's layout: the code's capitals centred on the window's middle (the root pane's), clamped to the panel,
     * and on its width; Copy at its right, centred on the capitals; the heading above and the hint below, each centred.
     */
    static final class Centred implements LayoutManager {
        static final int HEADING_GAP = 40;
        static final int HINT_GAP = 14;
        static final int COPY_GAP = 12;
        private final Component heading;
        private final JTextField code;
        private final Component copy;
        private final Component hint;

        Centred(Component heading, JTextField code, Component copy, Component hint) {
            this.heading = heading;
            this.code = code;
            this.copy = copy;
            this.hint = hint;
        }

        @Override
        public void addLayoutComponent(String name, Component comp) {}

        @Override
        public void removeLayoutComponent(Component comp) {}

        @Override
        public Dimension preferredLayoutSize(Container parent) {
            Dimension h = heading.getPreferredSize();
            Dimension c = code.getPreferredSize();
            Dimension k = copy.getPreferredSize();
            Dimension t = hint.getPreferredSize();
            int half = Math.max(h.height + HEADING_GAP + capsCentre(), t.height + HINT_GAP + c.height - capsCentre());
            Insets in = parent.getInsets();
            return new Dimension(Math.max(Math.max(h.width, t.width), c.width + 2 * (COPY_GAP + k.width)) + in.left + in.right,
                    2 * half + in.top + in.bottom);
        }

        @Override
        public Dimension minimumLayoutSize(Container parent) {
            return preferredLayoutSize(parent);
        }

        @Override
        public void layoutContainer(Container parent) {
            int w = parent.getWidth();
            int h = parent.getHeight();
            int middle = h / 2;
            JRootPane root = SwingUtilities.getRootPane(parent);
            if (root != null) {
                middle = SwingUtilities.convertPoint(root, 0, root.getHeight() / 2, parent).y;
            }
            Dimension hd = heading.getPreferredSize();
            Dimension c = code.getPreferredSize();
            Dimension k = copy.getPreferredSize();
            Dimension t = hint.getPreferredSize();
            int caps = capsCentre();
            int top = hd.height + HEADING_GAP + caps;
            int bottom = c.height - caps + HINT_GAP + t.height;
            middle = Math.max(top, Math.min(h - bottom, middle));
            int codeY = middle - caps;
            int codeX = (w - c.width) / 2;
            code.setBounds(codeX, codeY, c.width, c.height);
            copy.setBounds(codeX + c.width + COPY_GAP, middle - k.height / 2, k.width, k.height);
            heading.setBounds((w - hd.width) / 2, codeY - HEADING_GAP - hd.height, hd.width, hd.height);
            hint.setBounds((w - t.width) / 2, codeY + c.height + HINT_GAP, t.width, t.height);
        }

        /** From the code field's top to the middle of its capitals. */
        private int capsCentre() {
            Font f = code.getFont();
            int ascent = code.getFontMetrics(f).getAscent();
            double capHeight = f.createGlyphVector(new FontRenderContext(null, true, true), "H").getVisualBounds().getHeight();
            Insets in = code.getInsets();
            int field = code.getPreferredSize().height - in.top - in.bottom;
            int text = code.getFontMetrics(f).getHeight();
            return in.top + (field - text) / 2 + ascent - (int) Math.round(capHeight / 2);
        }
    }
}
