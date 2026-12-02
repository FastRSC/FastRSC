package orsc;

/**
 * Whether IdleRSC was started by the fastrsc launcher ({@code bot.cli.LauncherLogin}): its login is
 * a token, kept in memory only, so the login screen's "Remember" saves nothing.
 */
public final class LauncherLogin {

	private static volatile boolean active;

	private LauncherLogin() {
	}

	public static boolean active() {
		return active;
	}

	public static void activate() {
		active = true;
	}
}
