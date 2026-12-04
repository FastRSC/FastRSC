package fastrsc.launcher;

import com.formdev.flatlaf.FlatClientProperties;
import com.formdev.flatlaf.FlatLightLaf;
import java.awt.Color;
import java.awt.Font;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.LayoutManager;
import java.awt.RenderingHints;
import java.util.List;
import java.util.Map;
import javax.swing.JButton;
import javax.swing.JComponent;
import javax.swing.JPanel;
import javax.swing.UIManager;

/**
 * The website's look on the launcher's window (docs/launcher.md §8): FlatLaf's light theme over the site's light design
 * tokens (rsc-map-renderer's {@code viewer/src/ui/tokens.css}), its corners and spacing, and the system's UI font as the
 * site's {@code system-ui}. Light alone: nothing tells Java the system's light or dark setting on every system.
 */
final class Theme {

    static final Color SURFACE = new Color(0xfafaf7);
    static final Color RAISED = Color.WHITE;
    static final Color LINE = new Color(0xdcdddd);
    static final Color LINE_STRONG = new Color(0xcbcccd);
    static final Color TEXT = new Color(0x151920);
    static final Color TEXT_2 = new Color(0x4a5361);
    static final Color ACCENT = new Color(0xe9b949);
    static final Color SELECTED = new Color(0xfaefd7);
    static final Color HOVER = new Color(0xf1f1ef);
    static final Color FOCUS = new Color(0x0a62c9);
    static final Color DANGER = new Color(0xc2281f);
    /** {@code --ov-r-ctl} and {@code --ov-r-panel}, as FlatLaf's arcs (diameters). */
    static final int ARC_CONTROL = 12;
    static final int ARC_PANEL = 20;
    /** {@code --ov-mono}'s faces, the first the system has. */
    private static final List<String> MONO = List.of("SF Mono", "Menlo", "Cascadia Mono", "Consolas", "Noto Sans Mono",
            "DejaVu Sans Mono", "Liberation Mono");

    private Theme() {}

    /** The look installed, on Swing's thread before the first window; false when FlatLaf would not load. */
    static boolean install() {
        // The jar carries none of FlatLaf's native libraries: the system's own window frame.
        System.setProperty("flatlaf.useNativeLibrary", "false");
        FlatLightLaf.setGlobalExtraDefaults(Map.of(
                "@background", "#fafaf7",
                "@foreground", "#151920",
                "@accentColor", "#e9b949",
                "@selectionBackground", "#faefd7",
                "@selectionForeground", "#151920",
                "@selectionInactiveBackground", "#faefd7",
                "@selectionInactiveForeground", "#151920"));
        if (!FlatLightLaf.setup()) {
            return false;
        }
        UIManager.put("Component.arc", ARC_CONTROL);
        UIManager.put("Button.arc", ARC_CONTROL);
        UIManager.put("TextComponent.arc", ARC_CONTROL);
        UIManager.put("Component.focusWidth", 1);
        UIManager.put("Component.focusColor", FOCUS);
        UIManager.put("Component.focusedBorderColor", FOCUS);
        UIManager.put("Component.borderColor", LINE_STRONG);
        UIManager.put("Button.borderColor", LINE);
        UIManager.put("Button.background", RAISED);
        UIManager.put("Button.hoverBackground", HOVER);
        UIManager.put("Button.margin", new java.awt.Insets(5, 12, 5, 12));
        UIManager.put("TextField.background", RAISED);
        UIManager.put("ComboBox.background", RAISED);
        UIManager.put("ComboBox.buttonBackground", RAISED);
        UIManager.put("ComboBox.buttonArrowColor", TEXT_2);
        UIManager.put("List.background", RAISED);
        UIManager.put("List.selectionBackground", SELECTED);
        UIManager.put("List.selectionForeground", TEXT);
        UIManager.put("List.selectionInactiveBackground", SELECTED);
        UIManager.put("List.selectionInactiveForeground", TEXT);
        UIManager.put("ScrollPane.arc", ARC_CONTROL);
        UIManager.put("ScrollBar.thumbArc", 999);
        UIManager.put("ScrollBar.width", 10);
        UIManager.put("ScrollBar.thumbInsets", new java.awt.Insets(2, 2, 2, 2));
        UIManager.put("ScrollBar.track", RAISED);
        UIManager.put("ProgressBar.arc", 999);
        UIManager.put("ProgressBar.foreground", ACCENT);
        UIManager.put("ProgressBar.background", LINE);
        UIManager.put("ProgressBar.horizontalSize", new java.awt.Dimension(146, 4));
        UIManager.put("Label.foreground", TEXT);
        return true;
    }

    /**
     * The gold primary button, as the site's {@code .btn.primary}; disabled, the site's {@code .btn:disabled}, the whole
     * button at half opacity, mixed over the white card it sits on.
     */
    static JButton primary(JButton b) {
        b.putClientProperty(FlatClientProperties.STYLE, "background:#e9b949; foreground:#1b1405; borderColor:#e9b949;"
                + " hoverBackground:#dcae43; pressedBackground:#cfa33f; focusedBorderColor:#0a62c9; font:bold;"
                + " disabledBackground:#f4dca4; disabledBorderColor:#f4dca4; disabledText:#8d8a82");
        return b;
    }

    /** The first of {@code --ov-mono}'s faces the system has, bold at {@code size}; the system's monospace else. */
    static Font mono(float size) {
        for (String name : MONO) {
            Font f = new Font(name, Font.BOLD, Math.round(size));
            if (f.getFamily().equalsIgnoreCase(name)) {
                return f.deriveFont(size);
            }
        }
        return new Font(Font.MONOSPACED, Font.BOLD, Math.round(size)).deriveFont(size);
    }

    /** A panel painted as the site's card: white, its line, {@code --ov-r-panel}'s corners. */
    static JPanel card(LayoutManager layout) {
        JPanel p = new JPanel(layout) {
            @Override
            protected void paintComponent(Graphics g) {
                Graphics2D g2 = (Graphics2D) g.create();
                g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
                g2.setColor(RAISED);
                g2.fillRoundRect(0, 0, getWidth() - 1, getHeight() - 1, ARC_PANEL, ARC_PANEL);
                g2.setColor(LINE);
                g2.drawRoundRect(0, 0, getWidth() - 1, getHeight() - 1, ARC_PANEL, ARC_PANEL);
                g2.dispose();
            }
        };
        p.setOpaque(false);
        return p;
    }

    /** {@code c} painted with no background of its own, on the card or the page beneath. */
    static <T extends JComponent> T clear(T c) {
        c.setOpaque(false);
        return c;
    }
}
