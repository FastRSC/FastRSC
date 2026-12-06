import com.aposbot.BotLoader;
import com.aposbot.utility.LauncherApi;
import com.aposbot.utility.LauncherHttp;
import com.aposbot.utility.RasterOps;

import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.io.IOException;
import java.net.InetAddress;
import java.net.Socket;

/**
 * The login screen's Worlds button, added to Jagex's login panel below Cancel: the realm's worlds from the fastrsc
 * launcher's API on the game port (bot.properties' {@code port}), Default first. A choice is asked for on the login's
 * own connection ({@link #socket}); with none the character's file at the launcher decides. The list is drawn by
 * {@link #drawHook}, which fastrsc's build (clients/java/apos, RemapApplet) calls after the login panel is drawn, and
 * clicked through {@link #MOUSE}, which sees the applet's mouse before APOS's MouseHandler passes it to the game.
 */
final class LoginWorlds {

	private static final LauncherApi API = new LauncherHttp();
	private static final int X = 410;
	/** Below Ok and Cancel, 30 apart from 250 (the client's login panel). */
	private static final int Y = 310;
	/** The list's foot: above the login screen's status lines, over its picture, where it covers no control. */
	private static final int BOTTOM = 187;
	private static final int ROW = 14;
	private static final int WIDTH = 150;

	private static Object panel;
	private static int button = -1;
	private static int label = -1;
	private static volatile long drawn;
	private static volatile boolean open;
	private static volatile int request;
	private static volatile LauncherApi.Worlds shown;
	private static volatile String error;
	/** The world a login asks for: -1 none, 0 Default, else its number. */
	private static volatile int chosen = -1;
	/** The world Default goes to, as the launcher last named it: -1 while unknown. */
	private static volatile int defaultWorld = -1;
	private static boolean choiceLoaded;
	/** The login panel's username box, its control (RemapApplet hands it over); -1 before. */
	private static int usernameControl = -1;
	private static boolean prefilled;
	/** The username box's text as the login screen's reset began: kept through it, as the Java client keeps it. */
	private static String kept;
	private static volatile boolean labelStale;
	private static volatile int mouseX;
	private static volatile int mouseY;

	/** A press it takes is consumed, so the game does not see it. */
	static final MouseAdapter MOUSE = new MouseAdapter() {
		@Override
		public void mouseMoved(final MouseEvent e) {
			mouseX = e.getX();
			mouseY = e.getY();
		}

		@Override
		public void mouseDragged(final MouseEvent e) {
			mouseMoved(e);
		}

		@Override
		public void mousePressed(final MouseEvent e) {
			if (LoginWorlds.mousePressed(e)) {
				e.consume();
			}
		}
	};

	private LoginWorlds() {
	}

	/** The world the next login goes to: the one chosen, or the one Default goes to; "World" while it is unknown. */
	private static String label() {
		final int c = chosen;
		final int world = c == 0 ? defaultWorld : c;
		return world > 0 ? "World (" + world + ")" : "World";
	}

	/** Each login screen frame, before the panel's input: the button added to a new login panel, its click read. */
	static void inputHook() {
		final Extension c = Extension.getInstance();
		final qa p = c.yi;
		if (p == null) {
			return;
		}
		if (p != panel) {
			panel = p;
			p.c(-90, 120, 25, X, Y);
			label = p.a(false, (byte) -127, 4, X, label(), Y);
			button = p.d(X, 120, Y, -94, 25);
			if (!choiceLoaded) {
				choiceLoaded = true;
				launcherStrings();
				loadChoice();
			}
		}
		if (labelStale) {
			labelStale = false;
			p.a(label, label(), 27642);
		}
		if (p.a((byte) -105, button)) {
			toggle();
		}
	}

	/** The login panel's username box: its control, from Jagex's login panel as RemapApplet finds it. */
	static void usernameControl(final int control) {
		usernameControl = control;
	}

	/** The character APOS was started with: {@code FASTRSC_CHARACTER}, else its account; "" for none. */
	private static String started() {
		final String started = System.getenv("FASTRSC_CHARACTER");
		final String account = LoginListener.username();
		return started != null && !started.trim().isEmpty() ? started.trim() : account == null ? "" : account.trim();
	}

	/** Before Jagex's reset for the login screen's showing (RemapApplet): the username box's text, noted. */
	static void loginShowing() {
		final qa p = Extension.getInstance().yi;
		kept = p != null && usernameControl >= 0 ? p.yb[usernameControl] : null;
	}

	/**
	 * After Jagex's login screen is reset for its showing (its username box emptied; RemapApplet calls this): the first
	 * time, an empty box filled with the character APOS was started with; after, the box's text put back, as the Java
	 * client keeps it. The rest of the reset stands.
	 */
	static void loginShown() {
		final qa p = Extension.getInstance().yi;
		if (prefilled) {
			if (p != null && usernameControl >= 0 && kept != null) {
				p.a(usernameControl, kept, 27642);
			}
			return;
		}
		prefilled = true;
		final String name = started();
		if (p != null && usernameControl >= 0 && !name.isEmpty()
			&& (p.yb[usernameControl] == null || p.yb[usernameControl].trim().isEmpty())) {
			p.a(usernameControl, name, 27642);
		}
	}

	/**
	 * At the client's start: the Worlds choice the launcher's for the character APOS was started with, its file's world;
	 * none without one. The choice is the client's from then on, sent with every login of the session.
	 */
	private static void loadChoice() {
		final String name = started();
		final String token = API.token();
		if (name.isEmpty() || token == null) {
			return;
		}
		final int port = BotLoader.getServerPort();
		final Thread t = new Thread(() -> {
			try {
				final LauncherApi.Worlds w = API.worlds(port, token, name.trim());
				defaultWorld = w.defaultWorld;
				if (w.current >= 0 && chosen < 0) {
					chosen = w.current;
				}
				labelStale = true;
			} catch (final IOException | RuntimeException e) {
				// no choice: the character's file decides
			}
		}, "Worlds");
		t.setDaemon(true);
		t.start();
	}

	/**
	 * The options tab's lines on where to change the password, recovery questions and contact details (each of its
	 * three endings; Jagex's code draws them and takes no click on them), blanked: the account is the website's. The
	 * tab keeps its layout, as rsc-c's does (options-tab.c, SECURITY_SHOWN).
	 */
	private static final java.util.List<String> SECURITY = java.util.Arrays.asList("To change your contact details,",
		"password, recovery questions, etc..", "please select 'account management'", "from the runescape.com front page",
		"from the link below the gamewindow", "from the runescape front webpage");

	/** Jagex's string table for a launcher's account: the wrong-password line without its "or create a new account". */
	private static void launcherStrings() {
		final String[] il = client.il;
		for (int i = 0; i < il.length; ++i) {
			if ("Try again, or create a new account".equals(il[i])) {
				il[i] = "Try again";
			} else if (SECURITY.contains(il[i])) {
				il[i] = "";
			}
		}
	}

	private static void toggle() {
		open = !open;
		if (!open) {
			return;
		}
		shown = null;
		error = null;
		final int r = ++request;
		final int port = BotLoader.getServerPort();
		final String token = API.token();
		final Thread t = new Thread(() -> {
			LauncherApi.Worlds w = null;
			String e = null;
			if (token == null) {
				e = "No machine token";
			} else {
				try {
					w = API.worlds(port, token, null);
				} catch (final IOException x) {
					e = x.getMessage();
				} catch (final RuntimeException x) {
					System.out.println("Worlds: " + x);
					e = "Bad answer";
				}
			}
			if (r == request) {
				error = e;
				shown = w;
				defaultWorld = w == null ? -1 : w.defaultWorld;
				labelStale = true;
			}
		}, "Worlds");
		t.setDaemon(true);
		t.start();
	}

	private static int rows() {
		final LauncherApi.Worlds w = shown;
		final int rows = w == null ? 1 : 1 + w.worlds.size();
		return Math.min(rows, Math.max(1, (BOTTOM - 4) / ROW));
	}

	private static String count(final LauncherApi.World world) {
		return world.full ? world.population + " full" : String.valueOf(world.population);
	}

	/** At least WIDTH, wider for a wider line, at most the screen. */
	private static int width() {
		final Extension c = Extension.getInstance();
		final LauncherApi.Worlds w = shown;
		final String e = error;
		int widest;
		if (w == null) {
			widest = c.stringWidth(e != null ? e : "Loading...", 1);
		} else {
			widest = c.stringWidth("Default (" + w.defaultWorld + ")", 1);
			for (final LauncherApi.World world : w.worlds) {
				widest = Math.max(widest, c.stringWidth("World " + world.number, 1) + 10 + c.stringWidth(count(world), 1));
			}
		}
		return Math.min(Math.max(WIDTH, widest + 10), c.getGameWidth());
	}

	/** Its right edge fixed, the list grows leftwards, and stays on the screen. */
	private static int left() {
		return Math.max(0, X + 60 - width());
	}

	private static int top() {
		return BOTTOM - rows() * ROW - 4;
	}

	private static int rowAt(final int x, final int y) {
		if (shown == null || x < left() || x >= left() + width() || y < top() + 2) {
			return -1;
		}
		final int row = (y - top() - 2) / ROW;
		return row >= rows() ? -1 : row;
	}

	/** After Jagex's login panel is drawn, before the frame is shown: the list, while open. */
	static void drawHook() {
		drawn = System.currentTimeMillis();
		if (!open) {
			return;
		}
		final Extension c = Extension.getInstance();
		final int[] pixels = c.getPixels();
		final int w = c.getGameWidth();
		final int h = pixels.length / w;
		final LauncherApi.Worlds worlds = shown;
		final String e = error;
		final int x = left();
		final int width = width();
		final int top = top();
		final int rows = rows();
		final int height = rows * ROW + 4;
		RasterOps.fillRectAlpha(pixels, w, h, x, top, width, height, 220, 0);
		RasterOps.fillRect(pixels, w, h, x, top, width, 1, 0xFFFFFF);
		RasterOps.fillRect(pixels, w, h, x, top + height - 1, width, 1, 0xFFFFFF);
		RasterOps.fillRect(pixels, w, h, x, top, 1, height, 0xFFFFFF);
		RasterOps.fillRect(pixels, w, h, x + width - 1, top, 1, height, 0xFFFFFF);
		final int hover = rowAt(mouseX, mouseY);
		for (int row = 0; row < rows; ++row) {
			final int y = top + 2 + row * ROW + 11;
			if (worlds == null) {
				c.drawString(e != null ? e : "Loading...", x + 5, y, 1, e != null ? 0xFF0000 : 0xFFFFFF);
				break;
			}
			final int number = row == 0 ? 0 : worlds.worlds.get(row - 1).number;
			final int colour = row == hover ? 0xFFFF00 : number == chosen ? 0x00FF00 : 0xFFFFFF;
			if (row == 0) {
				c.drawString("Default (" + worlds.defaultWorld + ")", x + 5, y, 1, colour);
				continue;
			}
			final LauncherApi.World world = worlds.worlds.get(row - 1);
			c.drawString("World " + world.number, x + 5, y, 1, colour);
			final String count = count(world);
			c.drawString(count, x + width - 5 - c.stringWidth(count, 1), y, 1, world.full ? 0xFF0000 : colour);
		}
	}

	/** A press while the list is open on the login screen: a row chooses its world, and any press closes the list. */
	private static boolean mousePressed(final MouseEvent e) {
		if (!open || System.currentTimeMillis() - drawn > 500) {
			return false;
		}
		final int row = rowAt(e.getX(), e.getY());
		final LauncherApi.Worlds w = shown;
		if (row >= 0 && w != null) {
			chosen = row == 0 ? 0 : w.worlds.get(row - 1).number;
			labelStale = true;
		}
		open = false;
		return true;
	}

	/**
	 * A {@code ::world} sent (CommandListener), read as the launcher reads it: the choice made its world when the realm's
	 * list has it, or Default, and the button relabelled; the command goes on to the launcher, which answers it
	 * (docs/launcher-tunnel.md §4.1).
	 */
	static void command(final String command) {
		final int world = LauncherApi.worldCommand(command);
		final String token = API.token();
		if (world < 0 || token == null) {
			return;
		}
		final int port = BotLoader.getServerPort();
		final Thread t = new Thread(() -> {
			try {
				final LauncherApi.Worlds w = API.worlds(port, token, null);
				defaultWorld = w.defaultWorld;
				boolean listed = world == 0;
				for (final LauncherApi.World each : w.worlds) {
					listed |= each.number == world;
				}
				if (listed) {
					chosen = world;
				}
				labelStale = true;
			} catch (final IOException | RuntimeException e) {
				// no list: the choice stands
			}
		}, "Worlds");
		t.setDaemon(true);
		t.start();
	}

	/** The login screen's password, Jagex's box gone: the machine token, read at each login ("" without one). */
	static String password() {
		final String token = API.token();
		return token == null ? "" : token;
	}

	/** Jagex's connection-failure lines, "Sorry! Unable to connect." and the one shown under it. */
	private static final String[] CONNECT_LINES = {"Sorry! Unable to connect.",
		"Check internet settings or try another world"};
	/** Their places in Jagex's string table while a refusal's lines stand in them; -1 for none. */
	private static final int[] connectAt = {-1, -1};

	/**
	 * The game connection, in place of Jagex's {@code new Socket(InetAddress, int)} (RemapApplet): with no machine token,
	 * none; with a world chosen, asked for on it before any game bytes. Either refusal is shown at once, in place of
	 * Jagex's "Unable to connect" lines, with no retry, as the source-built clients show it.
	 */
	static Socket socket(final InetAddress address, final int port) throws IOException {
		restoreConnectLines();
		open = false;
		final String token = API.token();
		if (token == null) {
			throw refused("No machine token", "Start the FastRSC launcher");
		}
		final Socket s = new Socket(address, port);
		final int c = chosen;
		if (c < 0) {
			return s;
		}
		try {
			API.play(s, port, token, c);
			return s;
		} catch (final IOException | RuntimeException e) {
			try {
				s.close();
			} catch (final IOException ignored) {
			}
			final String reason = e.getMessage() != null ? e.getMessage() : e.getClass().getSimpleName();
			System.out.println("The world was refused: " + reason);
			throw refused("The world was refused", reason);
		}
	}

	/**
	 * A refusal: its two lines in place of Jagex's connection-failure ones, and the login's attempts left ({@code Vh},
	 * which a login sets to 2 and a reconnection to 10) none, so Jagex's catch shows them rather than retrying.
	 */
	private static IOException refused(final String first, final String second) {
		final String[] il = client.il;
		for (int i = 0; i < il.length; ++i) {
			for (int j = 0; j < CONNECT_LINES.length; ++j) {
				if (CONNECT_LINES[j].equals(il[i]) && connectAt[j] < 0) {
					connectAt[j] = i;
					il[i] = j == 0 ? first : second;
				}
			}
		}
		Extension.getInstance().Vh = 0;
		return new IOException(first + ": " + second);
	}

	private static void restoreConnectLines() {
		for (int j = 0; j < CONNECT_LINES.length; ++j) {
			if (connectAt[j] >= 0) {
				client.il[connectAt[j]] = CONNECT_LINES[j];
				connectAt[j] = -1;
			}
		}
	}
}
