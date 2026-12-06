package fastrsc.launcher;

import com.formdev.flatlaf.FlatClientProperties;
import com.formdev.flatlaf.FlatDarkLaf;
import com.formdev.flatlaf.FlatLaf;
import com.formdev.flatlaf.util.FontUtils;
import java.awt.Color;
import java.awt.Cursor;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.Insets;
import java.awt.LayoutManager;
import java.awt.RenderingHints;
import java.awt.font.TextAttribute;
import java.util.List;
import java.util.Map;
import javax.swing.AbstractButton;
import javax.swing.BorderFactory;
import javax.swing.JButton;
import javax.swing.JComponent;
import javax.swing.JPanel;
import javax.swing.UIManager;

/**
 * The website's dark look on the launcher's window (docs/launcher.md §8): FlatLaf's dark theme over the site's dark design
 * tokens (rsc-map-renderer's {@code viewer/src/ui/tokens.css}, its {@code :root}), its corners and spacing, and the site's
 * face, Noto Sans, which the jar carries. Dark alone, as the site is where the system states no preference: nothing tells
 * Java the system's light or dark setting on every system.
 */
final class Theme {

    private static final Color WHITE = Color.WHITE;

    /** {@code --ov-surface-solid}: the page. */
    static final Color SURFACE = new Color(0x12161c);
    /** {@code --ov-raised}: the card, and what lies on it. */
    static final Color RAISED = new Color(0x1a1f27);
    /** {@code --ov-line} and {@code --ov-line-strong}, as drawn over whatever is beneath. */
    static final Color LINE = alpha(WHITE, 0.10);
    static final Color LINE_STRONG = alpha(WHITE, 0.18);
    /** {@code --ov-hover} and {@code --ov-press}, as drawn over whatever is beneath. */
    static final Color HOVER = alpha(WHITE, 0.06);
    static final Color PRESS = alpha(WHITE, 0.10);
    static final Color TEXT = new Color(0xe8ebef);
    static final Color TEXT_2 = new Color(0xa9b2be);
    static final Color TEXT_3 = new Color(0x8a94a1);
    static final Color ACCENT = new Color(0xe9b949);
    static final Color ON_ACCENT = new Color(0x1b1405);
    static final Color ACCENT_TEXT = new Color(0xf0c766);
    static final Color FOCUS = new Color(0x8cc8ff);
    static final Color DANGER = new Color(0xff7b72);
    /** {@code --ov-selected}, over the card: a list's chosen row. */
    static final Color SELECTED = over(RAISED, ACCENT, 0.16);
    /** {@code --ov-r-ctl} and {@code --ov-r-panel}, as FlatLaf's arcs (diameters). */
    static final int ARC_CONTROL = 12;
    static final int ARC_PANEL = 20;
    /** {@code --ov-fs-body}, {@code --ov-fs-meta} and {@code --ov-fs-label}. */
    static final int FS_BODY = 13;
    static final int FS_META = 12;
    static final int FS_LABEL = 11;
    /** The site's face (web/frontend/src/font.css), at each weight the site sets. */
    static final String FONT = "Noto Sans";
    static final String FONT_MEDIUM = "Noto Sans Medium";
    static final String FONT_SEMIBOLD = "Noto Sans SemiBold";
    private static final List<String> FONT_FILES = List.of("NotoSans-Regular.ttf", "NotoSans-Medium.ttf",
            "NotoSans-SemiBold.ttf", "NotoSans-Bold.ttf");
    /** {@code --ov-mono}'s faces, the first the system has. */
    private static final List<String> MONO = List.of("SF Mono", "Menlo", "Cascadia Mono", "Consolas", "Noto Sans Mono",
            "DejaVu Sans Mono", "Liberation Mono");

    private Theme() {}

    /** The look installed, on Swing's thread before the first window; false when FlatLaf would not load. */
    static boolean install() {
        // The jar carries none of FlatLaf's native libraries: the system's own window frame.
        System.setProperty("flatlaf.useNativeLibrary", "false");
        // The jar's faces, each registered unless the system has one by its name; missing glyphs fall back to the
        // system's fonts, as the site's stack does.
        for (String family : List.of(FONT, FONT_MEDIUM, FONT_SEMIBOLD)) {
            FontUtils.registerFontFamilyLoader(family, () -> {
                for (String file : FONT_FILES) {
                    FontUtils.installFont(Theme.class.getResource("fonts/" + file));
                }
            });
        }
        FlatLaf.setPreferredFontFamily(FONT);
        FlatLaf.setPreferredSemiboldFontFamily(FONT_SEMIBOLD);
        FlatDarkLaf.setGlobalExtraDefaults(Map.of(
                "@background", hex(SURFACE),
                "@foreground", hex(TEXT),
                "@accentColor", hex(ACCENT),
                "@selectionBackground", hex(over(RAISED, ACCENT, 0.35)),
                "@selectionForeground", hex(TEXT),
                "@selectionInactiveBackground", hex(over(RAISED, ACCENT, 0.35)),
                "@selectionInactiveForeground", hex(TEXT)));
        if (!FlatDarkLaf.setup()) {
            return false;
        }
        UIManager.put("defaultFont", font(FONT, Font.PLAIN, FS_BODY));
        UIManager.put("Component.arc", ARC_CONTROL);
        UIManager.put("Button.arc", ARC_CONTROL);
        UIManager.put("TextComponent.arc", ARC_CONTROL);
        UIManager.put("Component.focusWidth", 1);
        UIManager.put("Component.innerFocusWidth", 1);
        UIManager.put("Component.focusColor", FOCUS);
        UIManager.put("Component.focusedBorderColor", FOCUS);
        UIManager.put("Component.borderColor", over(RAISED, LINE));
        UIManager.put("Component.disabledBorderColor", over(RAISED, LINE));

        // The site's .btn: no fill of its own, its line, the hover and press tints, at --ov-ctl-h.
        UIManager.put("Button.font", font(FONT_MEDIUM, Font.PLAIN, FS_BODY));
        UIManager.put("Button.background", alpha(WHITE, 0));
        UIManager.put("Button.hoverBackground", HOVER);
        UIManager.put("Button.pressedBackground", PRESS);
        UIManager.put("Button.focusedBackground", alpha(WHITE, 0));
        UIManager.put("Button.borderColor", LINE);
        UIManager.put("Button.hoverBorderColor", LINE_STRONG);
        UIManager.put("Button.focusedBorderColor", FOCUS);
        UIManager.put("Button.disabledBorderColor", alpha(WHITE, 0.05));
        UIManager.put("Button.foreground", TEXT);
        UIManager.put("Button.disabledText", TEXT_3);
        UIManager.put("Button.margin", new Insets(5, 12, 5, 12));
        UIManager.put("ToggleButton.font", font(FONT_SEMIBOLD, Font.PLAIN, FS_META));
        UIManager.put("ToggleButton.background", alpha(WHITE, 0));
        UIManager.put("ToggleButton.hoverBackground", HOVER);
        UIManager.put("ToggleButton.pressedBackground", PRESS);
        UIManager.put("ToggleButton.foreground", TEXT_2);
        UIManager.put("ToggleButton.selectedBackground", ACCENT);
        UIManager.put("ToggleButton.selectedForeground", ON_ACCENT);

        // The site's .field: the hover tint over the card, its line.
        Color field = over(RAISED, HOVER);
        UIManager.put("TextField.background", field);
        UIManager.put("TextField.inactiveBackground", field);
        UIManager.put("TextField.foreground", TEXT);
        UIManager.put("TextField.inactiveForeground", TEXT);
        UIManager.put("TextField.caretForeground", TEXT);
        UIManager.put("TextField.placeholderForeground", TEXT_3);
        UIManager.put("ComboBox.background", field);
        UIManager.put("ComboBox.buttonBackground", field);
        UIManager.put("ComboBox.buttonEditableBackground", field);
        UIManager.put("ComboBox.buttonArrowColor", TEXT_2);
        UIManager.put("ComboBox.buttonHoverArrowColor", TEXT);
        UIManager.put("ComboBox.popupBackground", RAISED);
        UIManager.put("ComboBox.selectionBackground", SELECTED);
        UIManager.put("ComboBox.selectionForeground", TEXT);
        UIManager.put("List.background", RAISED);
        UIManager.put("List.foreground", TEXT);
        UIManager.put("List.selectionBackground", SELECTED);
        UIManager.put("List.selectionForeground", TEXT);
        UIManager.put("List.selectionInactiveBackground", SELECTED);
        UIManager.put("List.selectionInactiveForeground", TEXT);

        // The site's tables (.hs-thead, .hs-row): the head's small capitals in the third ink between two lines, a line
        // under each row, the chosen row in the accent's tint.
        UIManager.put("Table.background", RAISED);
        UIManager.put("Table.foreground", TEXT);
        UIManager.put("Table.selectionBackground", SELECTED);
        UIManager.put("Table.selectionForeground", TEXT);
        UIManager.put("Table.selectionInactiveBackground", SELECTED);
        UIManager.put("Table.selectionInactiveForeground", TEXT);
        UIManager.put("Table.gridColor", over(RAISED, LINE));
        UIManager.put("Table.cellFocusColor", FOCUS);
        UIManager.put("Table.cellMargins", new Insets(2, 14, 2, 14));
        UIManager.put("TableHeader.background", RAISED);
        UIManager.put("TableHeader.foreground", TEXT_3);
        UIManager.put("TableHeader.separatorColor", RAISED);
        UIManager.put("TableHeader.bottomSeparatorColor", over(RAISED, LINE));
        UIManager.put("TableHeader.hoverBackground", RAISED);
        UIManager.put("TableHeader.pressedBackground", RAISED);
        UIManager.put("TableHeader.height", 30);
        UIManager.put("TableHeader.cellMargins", new Insets(2, 14, 2, 14));
        UIManager.put("TableHeader.font", label());
        UIManager.put("ScrollPane.arc", ARC_CONTROL);
        UIManager.put("ScrollPane.background", RAISED);
        UIManager.put("Viewport.background", RAISED);
        UIManager.put("ScrollBar.thumbArc", 999);
        UIManager.put("ScrollBar.width", 10);
        UIManager.put("ScrollBar.thumbInsets", new Insets(2, 2, 2, 2));
        UIManager.put("ScrollBar.track", RAISED);
        UIManager.put("ScrollBar.thumb", over(RAISED, LINE_STRONG));
        UIManager.put("ScrollBar.hoverThumbColor", over(RAISED, alpha(WHITE, 0.28)));
        UIManager.put("ScrollBar.pressedThumbColor", over(RAISED, alpha(WHITE, 0.36)));

        // The account menu, as the site's user menu: the card's fill, the strong line, rows tinted under the pointer.
        UIManager.put("PopupMenu.background", RAISED);
        UIManager.put("PopupMenu.borderColor", over(RAISED, LINE_STRONG));
        UIManager.put("PopupMenu.borderInsets", new Insets(4, 1, 4, 1));
        UIManager.put("MenuItem.background", RAISED);
        UIManager.put("MenuItem.foreground", TEXT);
        UIManager.put("MenuItem.selectionBackground", over(RAISED, PRESS));
        UIManager.put("MenuItem.selectionForeground", TEXT);
        UIManager.put("MenuItem.margin", new Insets(6, 12, 6, 24));
        UIManager.put("MenuItem.minimumWidth", 140);

        UIManager.put("ProgressBar.arc", 999);
        UIManager.put("ProgressBar.foreground", ACCENT);
        UIManager.put("ProgressBar.background", over(RAISED, LINE));
        UIManager.put("ProgressBar.horizontalSize", new Dimension(146, 4));
        UIManager.put("Label.foreground", TEXT);
        UIManager.put("Label.disabledForeground", TEXT_3);
        UIManager.put("Panel.background", SURFACE);
        return true;
    }

    /**
     * The gold primary button, as the site's {@code .btn.primary}; disabled, the site's {@code .btn:disabled}, the whole
     * button at half opacity, mixed over the card it sits on.
     */
    static JButton primary(JButton b) {
        b.putClientProperty(FlatClientProperties.STYLE, "background:" + hex(ACCENT) + "; foreground:" + hex(ON_ACCENT)
                + "; borderColor:" + hex(ACCENT) + "; hoverBorderColor:" + hex(ACCENT_TEXT)
                + "; hoverBackground:" + hex(ACCENT_TEXT) + "; pressedBackground:" + hex(over(ACCENT, ON_ACCENT, 0.12))
                + "; focusedBackground:" + hex(ACCENT) + "; focusedBorderColor:" + hex(FOCUS)
                + "; disabledBackground:" + hex(over(RAISED, ACCENT, 0.5)) + "; disabledBorderColor:" + hex(over(RAISED, ACCENT, 0.5))
                + "; disabledText:" + hex(over(over(RAISED, ACCENT, 0.5), ON_ACCENT, 0.5)));
        b.setFont(font(FONT_SEMIBOLD, Font.PLAIN, FS_BODY));
        return b;
    }

    /**
     * {@code b} as the site's link in running text ({@code .info-sec a}): the accent's text colour, underlined, in the body
     * face at {@code size}, the hand over it; no frame or fill, but the focus ring when the keyboard reaches it.
     */
    static JButton link(JButton b, float size) {
        b.putClientProperty(FlatClientProperties.BUTTON_TYPE, FlatClientProperties.BUTTON_TYPE_BORDERLESS);
        b.putClientProperty(FlatClientProperties.STYLE, "hoverBackground:" + hex(alpha(WHITE, 0)) + "; pressedBackground:"
                + hex(alpha(WHITE, 0)) + "; margin:1,2,1,2");
        b.setForeground(ACCENT_TEXT);
        b.setFont(font(FONT, Font.PLAIN, size).deriveFont(Map.of(TextAttribute.UNDERLINE, TextAttribute.UNDERLINE_ON)));
        b.setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
        return b;
    }

    /**
     * A row of choices as the site's realm switch ({@code .seg}, {@code .realm-switch}): one framed strip tinted as a
     * field, its buttons borderless inside it, the chosen one filled gold.
     */
    static JPanel segments(LayoutManager layout) {
        JPanel p = new JPanel(layout) {
            @Override
            protected void paintComponent(Graphics g) {
                Graphics2D g2 = (Graphics2D) g.create();
                g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
                g2.setColor(HOVER);
                g2.fillRoundRect(0, 0, getWidth() - 1, getHeight() - 1, ARC_CONTROL, ARC_CONTROL);
                g2.setColor(LINE);
                g2.drawRoundRect(0, 0, getWidth() - 1, getHeight() - 1, ARC_CONTROL, ARC_CONTROL);
                g2.dispose();
            }
        };
        p.setOpaque(false);
        p.setBorder(BorderFactory.createEmptyBorder(2, 2, 2, 2));
        return p;
    }

    /** {@code b} as one of {@link #segments}' choices. */
    static <T extends AbstractButton> T segment(T b) {
        b.putClientProperty(FlatClientProperties.STYLE, "arc:8; borderWidth:0; focusWidth:0; innerFocusWidth:1;"
                + " margin:3,12,3,12; selectedForeground:" + hex(ON_ACCENT));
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

    /** The site's face {@code family} at {@code size}, the system's fonts behind it for what it lacks. */
    static Font font(String family, int style, float size) {
        return FontUtils.getCompositeFont(family, style, Math.round(size)).deriveFont(size);
    }

    /** The site's small capitals' face ({@code .section-label}, a table's head): semibold, tracked. */
    static Font label() {
        return font(FONT_SEMIBOLD, Font.PLAIN, FS_LABEL).deriveFont(Map.of(TextAttribute.TRACKING, 0.06f));
    }

    /** A panel painted as the site's card: raised, its line, {@code --ov-r-panel}'s corners. */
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

    /** {@code c} at {@code a} opacity. */
    static Color alpha(Color c, double a) {
        return new Color(c.getRed(), c.getGreen(), c.getBlue(), (int) Math.round(a * 255));
    }

    /** {@code top}, at its own opacity, laid over {@code base}: one opaque colour. */
    static Color over(Color base, Color top) {
        return over(base, new Color(top.getRGB() | 0xff000000), top.getAlpha() / 255.0);
    }

    /** {@code top} at {@code a} opacity laid over {@code base}: one opaque colour. */
    static Color over(Color base, Color top, double a) {
        return new Color((int) Math.round(top.getRed() * a + base.getRed() * (1 - a)),
                (int) Math.round(top.getGreen() * a + base.getGreen() * (1 - a)),
                (int) Math.round(top.getBlue() * a + base.getBlue() * (1 - a)));
    }

    /** {@code c} as FlatLaf's styles write it, its opacity kept. */
    static String hex(Color c) {
        return c.getAlpha() == 255 ? String.format("#%06x", c.getRGB() & 0xffffff)
                : String.format("#%06x%02x", c.getRGB() & 0xffffff, c.getAlpha());
    }
}
