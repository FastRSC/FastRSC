package fastrsc.launcher;

import java.awt.Font;
import java.awt.Image;
import java.awt.Taskbar;
import java.awt.Window;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.URL;
import java.util.ArrayList;
import java.util.List;
import javax.imageio.ImageIO;
import javax.swing.JLabel;

/**
 * The launcher's icon and wordmark, the website's (tools/brand): a window's icon at each size the jar holds
 * ({@code icons/}, tools/brand/generate's), from which the system picks the title bar's and the taskbar's, and on macOS
 * the dock's; and the wordmark, "Fast" in the text's colour and "RSC" in the accent, as the site's top bar draws it.
 */
final class Brand {

    private static final int[] SIZES = {16, 24, 32, 48, 64, 128, 256, 512};
    private static final List<Image> ICONS = load();

    private Brand() {}

    private static List<Image> load() {
        List<Image> icons = new ArrayList<>();
        for (int size : SIZES) {
            URL url = Brand.class.getResource("icons/icon-" + size + ".png");
            if (url == null) {
                throw new IllegalStateException("the jar has no icons/icon-" + size + ".png");
            }
            try {
                icons.add(ImageIO.read(url));
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        }
        return List.copyOf(icons);
    }

    /** Gives {@code window} the icon, and the dock too where the system has one. */
    static void icon(Window window) {
        window.setIconImages(ICONS);
        if (Taskbar.isTaskbarSupported() && Taskbar.getTaskbar().isSupported(Taskbar.Feature.ICON_IMAGE)) {
            Taskbar.getTaskbar().setIconImage(ICONS.getLast());
        }
    }

    /** The wordmark in the site's face, bold, at {@code size} points. */
    static JLabel wordmark(float size, int alignment) {
        JLabel mark = new JLabel("<html>Fast<font color=\"" + Theme.hex(Theme.ACCENT) + "\">RSC</font></html>", alignment);
        mark.setFont(Theme.font(Theme.FONT, Font.BOLD, size));
        mark.setForeground(Theme.TEXT);
        return mark;
    }
}
