package fastrsc.launcher;

import java.awt.BorderLayout;
import java.awt.Dimension;
import java.awt.FlowLayout;
import java.awt.Font;
import java.awt.Point;
import java.awt.event.WindowAdapter;
import java.awt.event.WindowEvent;
import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.lang.reflect.InvocationTargetException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Properties;
import java.util.concurrent.TimeUnit;
import javax.swing.BorderFactory;
import javax.swing.JButton;
import javax.swing.JFrame;
import javax.swing.JLabel;
import javax.swing.JPanel;
import javax.swing.JTextPane;
import javax.swing.SwingConstants;
import javax.swing.SwingUtilities;
import javax.swing.Timer;
import javax.swing.text.SimpleAttributeSet;
import javax.swing.text.StyleConstants;

/**
 * The window the launcher starts in (docs/launcher.md §6.5): the name, one status line and a bar, while the release is
 * checked, an update installed and the website read; on a failure, what failed and Retry. Closing it ends the launcher.
 * The bar is a {@link Bar}. A launcher handed over to by an update goes on from its predecessor's splash: the same place,
 * line and bar ({@link #handOver}). Each method may be called from any thread.
 */
final class Splash {

    /** How long a launcher handing over waits for its successor's splash before it ends all the same. */
    private static final long HANDOVER_MS = 15_000;

    private final JFrame frame = new JFrame("FastRSC");
    private final JTextPane line = new JTextPane();
    private final Bar bar;
    private final JButton retry = new JButton("Retry");
    private final Point at;
    private final Path continued;
    private volatile String said = " ";

    /**
     * {@code onRetry} runs on Swing's thread when Retry is pressed, the splash busy again. {@code from} names the
     * predecessor's splash to go on from ({@link Updater#SPLASH}), or null.
     */
    Splash(Runnable onRetry, String from) {
        long now = System.currentTimeMillis();
        Properties p = read(from);
        double fill = 0;
        long since = now;
        Point where = null;
        try {
            fill = Double.parseDouble(p.getProperty("fill", "0"));
            since = Long.parseLong(p.getProperty("waitingSince", Long.toString(now)));
            if (p.getProperty("x") != null) {
                where = new Point(Integer.parseInt(p.getProperty("x")), Integer.parseInt(p.getProperty("y")));
            }
        } catch (NumberFormatException e) {
            // a fresh splash
        }
        bar = new Bar(new BarMotion(fill, since, now));
        at = where;
        continued = from == null || from.isEmpty() ? null : Path.of(from);
        JLabel brand = new JLabel("FastRSC", SwingConstants.CENTER);
        brand.setFont(Theme.font(Theme.FONT, Font.BOLD, 22f));
        brand.setForeground(Theme.TEXT);
        line.setEditable(false);
        line.setFocusable(false);
        line.setOpaque(false);
        line.setBorder(null);
        line.setForeground(Theme.TEXT_2);
        line.setFont(Theme.font(Theme.FONT, Font.PLAIN, 14f));
        said = p.getProperty("line", " ");
        text(said);
        bar.setPreferredSize(new Dimension(0, 4));
        Theme.primary(retry);
        retry.setVisible(false);
        retry.addActionListener(e -> {
            busy();
            onRetry.run();
        });
        JPanel rows = Theme.clear(new JPanel(new BorderLayout(0, 14)));
        rows.add(brand, BorderLayout.NORTH);
        rows.add(line, BorderLayout.CENTER);
        rows.add(bar, BorderLayout.SOUTH);
        JPanel buttons = Theme.clear(new JPanel(new FlowLayout(FlowLayout.CENTER, 0, 0)));
        buttons.add(retry);
        JPanel page = new JPanel(new BorderLayout(0, 12));
        page.setBackground(Theme.SURFACE);
        page.setBorder(BorderFactory.createEmptyBorder(24, 32, 20, 32));
        page.add(rows, BorderLayout.CENTER);
        page.add(buttons, BorderLayout.SOUTH);
        frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
        frame.getContentPane().setBackground(Theme.SURFACE);
        frame.getContentPane().add(page);
        frame.setSize(440, 230);
        frame.setResizable(false);
        if (at != null) {
            frame.setLocation(at);
        } else {
            frame.setLocationRelativeTo(null);
        }
        frame.addWindowListener(new WindowAdapter() {
            @Override
            public void windowOpened(WindowEvent e) {
                // Drawn whole at once, not a part at a time as each repaint comes.
                javax.swing.JRootPane root = frame.getRootPane();
                root.paintImmediately(0, 0, root.getWidth(), root.getHeight());
                java.awt.Toolkit.getDefaultToolkit().sync();
                if (continued == null) {
                    bar.motion().waitFrom(System.currentTimeMillis());
                } else {
                    // The predecessor's splash goes once this one has been drawn over it.
                    Timer t = new Timer(150, x -> {
                        try {
                            Files.deleteIfExists(continued);
                        } catch (IOException ex) {
                            // the predecessor ends at its time-out
                        }
                    });
                    t.setRepeats(false);
                    t.start();
                }
            }
        });
    }

    private static Properties read(String file) {
        Properties p = new Properties();
        if (file != null && !file.isEmpty()) {
            try (Reader r = Files.newBufferedReader(Path.of(file), StandardCharsets.UTF_8)) {
                p.load(r);
            } catch (IOException | RuntimeException e) {
                p.clear();
            }
        }
        return p;
    }

    void show() {
        SwingUtilities.invokeLater(() -> {
            // Its fonts and layout readied before it shows, so its first frame is drawn without a wait.
            frame.addNotify();
            frame.validate();
            java.awt.image.BufferedImage warm = new java.awt.image.BufferedImage(frame.getWidth(), frame.getHeight(),
                    java.awt.image.BufferedImage.TYPE_INT_RGB);
            java.awt.Graphics g = warm.createGraphics();
            frame.getRootPane().paint(g);
            g.dispose();
            frame.setVisible(true);
        });
    }

    /** Working, with nothing to say: the line empty. */
    void busy() {
        say(" ");
    }

    /** {@code text} on the line, during an unmeasured wait: the bar as it was, moving once the wait lasts. */
    void say(String text) {
        bar.waiting();
        line(text);
    }

    /** {@code text} on the line, and the bar measuring the installs of {@code files} from empty to full. */
    Installer.Progress task(String text, List<Release.Artifact> files) {
        line(text);
        return bar.task(files);
    }

    private void line(String text) {
        said = text;
        SwingUtilities.invokeLater(() -> {
            line.setForeground(Theme.TEXT_2);
            text(text);
            retry.setVisible(false);
            bar.setVisible(true);
        });
    }

    /** What failed, with Retry; the bar gone. */
    void fail(String text) {
        SwingUtilities.invokeLater(() -> {
            line.setForeground(Theme.DANGER);
            text(text);
            bar.setVisible(false);
            retry.setVisible(true);
        });
    }

    /** The line's text, centred, wrapped at the window's width. */
    private void text(String text) {
        line.setText(text);
        SimpleAttributeSet centered = new SimpleAttributeSet();
        StyleConstants.setAlignment(centered, StyleConstants.ALIGN_CENTER);
        line.getStyledDocument().setParagraphAttributes(0, line.getStyledDocument().getLength(), centered, false);
    }

    /** Until the bar's fill has caught up with what was reported, at most {@code maxMs}: the bar ends full. */
    void settle(long maxMs) {
        BarMotion model = bar.motion();
        long end = System.currentTimeMillis() + maxMs;
        try {
            while (model.fill(System.currentTimeMillis()) < model.target() && System.currentTimeMillis() < end) {
                Thread.sleep(15);
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    /**
     * The splash's place, line and bar written into a new file in {@code dir} for the launcher handed over to, whose
     * splash goes on from it and deletes it once shown ({@link #awaitTaken}); null when it cannot be written. The wait for
     * that launcher is an unmeasured one, from once the fill has caught up, so both splashes' bars move alike.
     */
    Path handOver(Path dir) {
        BarMotion model = bar.motion();
        settle(2_000);
        bar.waiting();
        Point[] where = new Point[1];
        try {
            SwingUtilities.invokeAndWait(() -> where[0] = frame.isShowing() ? frame.getLocationOnScreen() : null);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } catch (InvocationTargetException e) {
            // the successor's splash centres itself
        }
        Properties p = new Properties();
        p.setProperty("fill", Double.toString(model.target()));
        p.setProperty("waitingSince", Long.toString(model.waitingSince()));
        p.setProperty("line", said);
        if (where[0] != null) {
            p.setProperty("x", Integer.toString(where[0].x));
            p.setProperty("y", Integer.toString(where[0].y));
        }
        try {
            Files.createDirectories(dir);
            Path f = Files.createTempFile(dir, ".splash", ".properties");
            try (Writer w = Files.newBufferedWriter(f, StandardCharsets.UTF_8)) {
                p.store(w, null);
            }
            return f;
        } catch (IOException e) {
            return null;
        }
    }

    /**
     * Until the launcher handed over to, {@code successor}, has shown its splash ({@code state} deleted), has ended, or
     * {@link #HANDOVER_MS} has passed, so the splash on the screen never goes away between the two.
     */
    static void awaitTaken(Path state, Process successor) {
        if (state == null) {
            return;
        }
        long end = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(HANDOVER_MS);
        try {
            while (Files.exists(state) && successor.isAlive() && System.nanoTime() < end) {
                Thread.sleep(20);
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        try {
            Files.deleteIfExists(state);
        } catch (IOException e) {
            // a dot-file in the data folder, which nothing reads
        }
    }

    /** The splash gone, on Swing's thread. */
    void close() {
        bar.stop();
        frame.dispose();
    }
}
