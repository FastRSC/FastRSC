package fastrsc.launcher;

import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.Shape;
import java.awt.geom.RoundRectangle2D;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;
import javax.swing.JComponent;
import javax.swing.SwingUtilities;
import javax.swing.Timer;

/**
 * A slim progress bar, the splash's and the window's install bar: a track, and on it the fill, or a part passing along
 * it during an unmeasured wait, as its {@link BarMotion} says, drawn at the screen's pace while anything changes. Hidden,
 * it draws nothing and keeps its room. Each method may be called from any thread.
 */
final class Bar extends JComponent {

    private final BarMotion motion;
    private final Timer frames = new Timer(15, e -> frame());
    private final AtomicBoolean running = new AtomicBoolean();
    private Runnable onShown = () -> {};
    private boolean shown;
    private boolean moving;
    private double fill = -1;

    Bar(BarMotion motion) {
        this.motion = motion;
        setOpaque(false);
        shown = motion.shown(System.currentTimeMillis());
        wake();
    }

    /** {@code r} runs on Swing's thread each time the bar is shown or hidden. */
    void onShown(Runnable r) {
        onShown = r;
    }

    /** Whether the bar draws anything: false while hidden. */
    boolean shown() {
        return shown;
    }

    BarMotion motion() {
        return motion;
    }

    /** A measured task: the installs of {@code files}, from empty to full. */
    Installer.Progress task(List<Release.Artifact> files) {
        motion.task(System.currentTimeMillis());
        wake();
        return Installer.across(files, f -> {
            motion.measured(f);
            wake();
        });
    }

    /** An unmeasured wait. */
    void waiting() {
        motion.waiting(System.currentTimeMillis());
        wake();
    }

    /** Nothing more to show: hidden once the fill has caught up. */
    void idle() {
        motion.idle(System.currentTimeMillis());
        wake();
    }

    private void wake() {
        if (running.compareAndSet(false, true)) {
            SwingUtilities.invokeLater(frames::start);
        }
    }

    /** One frame: repainted when what it shows has changed; the frames stopped while nothing will. */
    private void frame() {
        long now = System.currentTimeMillis();
        boolean s = motion.shown(now);
        boolean m = motion.moving(now);
        double f = motion.fill(now);
        if (s != shown) {
            shown = s;
            onShown.run();
        }
        if (m || m != moving || f != fill) {
            moving = m;
            fill = f;
            repaint();
        }
        if (motion.still(now)) {
            frames.stop();
            running.set(false);
            if (!motion.still(System.currentTimeMillis()) && running.compareAndSet(false, true)) {
                frames.start();
            }
        }
    }

    /** The frames stopped for good: the bar's window is gone. */
    void stop() {
        frames.stop();
    }

    @Override
    protected void paintComponent(Graphics g0) {
        if (!shown) {
            return;
        }
        Graphics2D g = (Graphics2D) g0.create();
        try {
            g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
            g.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL, RenderingHints.VALUE_STROKE_PURE);
            double w = getWidth();
            double h = getHeight();
            Shape track = new RoundRectangle2D.Double(0, 0, w, h, h, h);
            g.setColor(Theme.over(Theme.RAISED, Theme.LINE));
            g.fill(track);
            g.setColor(Theme.ACCENT);
            if (moving) {
                double part = w * 0.3;
                double t = motion.pass(System.currentTimeMillis());
                double x = -part + (w + part) * (t * t * (3 - 2 * t));
                g.clip(track);
                g.fill(new RoundRectangle2D.Double(x, 0, part, h, h, h));
            } else if (fill > 0) {
                g.fill(new RoundRectangle2D.Double(0, 0, Math.max(h, fill * w), h, h, h));
            }
        } finally {
            g.dispose();
        }
        // X11 holds drawing back until its buffer fills or an event comes: flushed, each frame shows when drawn.
        java.awt.Toolkit.getDefaultToolkit().sync();
    }
}
