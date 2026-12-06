package com.aposbot.utility;

import java.io.IOException;
import java.net.Socket;
import java.util.List;

/**
 * The fastrsc launcher's local API, on the realm's game port of this machine: the machine token the client logs in
 * with, the realm's worlds, and the world a login asks for. The desktop client installs it
 * ({@code ORSCApplet}); without one the login screen has no Worlds button and no password.
 */
public interface LauncherApi {

	/** One of the realm's worlds. */
	final class World {
		public final int number;
		public final int population;
		public final boolean full;

		public World(int number, int population, boolean full) {
			this.number = number;
			this.population = population;
			this.full = full;
		}
	}

	/**
	 * The realm's worlds, the one {@code default} picks now, and the asked-for character's world by its file: -1 for
	 * none, 0 for {@code default}, else its number.
	 */
	final class Worlds {
		public final int defaultWorld;
		public final List<World> worlds;
		public final int current;

		public Worlds(int defaultWorld, List<World> worlds, int current) {
			this.defaultWorld = defaultWorld;
			this.worlds = worlds;
			this.current = current;
		}
	}

	/** The machine token, read at each call so a regenerated one is used; null when there is none. */
	String token();

	/**
	 * A command as the client sends it, without its {@code ::}, read as the launcher reads {@code ::world}
	 * (docs/launcher-tunnel.md §4.1): its first word {@code world} in any case, then {@code default}, 0, or a number,
	 * that number; -1 for anything else, which chooses nothing.
	 */
	static int worldCommand(String command) {
		int space = command.indexOf(' ');
		String name = space == -1 ? command : command.substring(0, space).trim();
		if (!name.toLowerCase(java.util.Locale.ROOT).equals("world")) {
			return -1;
		}
		String rest = space == -1 ? "" : command.substring(space + 1).trim();
		if (rest.toLowerCase(java.util.Locale.ROOT).equals("default")) {
			return 0;
		}
		if (rest.isEmpty() || rest.length() > 9) {
			return -1;
		}
		int n = 0;
		for (int i = 0; i < rest.length(); i++) {
			char c = rest.charAt(i);
			if (c < '0' || c > '9') {
				return -1;
			}
			n = n * 10 + (c - '0');
		}
		return n > 0 ? n : -1;
	}

	/**
	 * {@code GET /worlds} on {@code port}, with {@code ?character=} when {@code character} is not null. Throws with a
	 * short reason, the one rsc-c's client shows: "No launcher", "Not the launcher", "HTTP n" or "Bad answer".
	 */
	Worlds worlds(int port, String token, String character) throws IOException;

	/**
	 * On the login's game connection, before any game bytes: {@code POST /play}, upgraded to {@code fastrsc-game},
	 * {@code world} a number or 0 for {@code default}. Returns on {@code 101}, the socket then the game's; otherwise
	 * throws with the launcher's reason.
	 */
	void play(Socket socket, int port, String token, int world) throws IOException;

	final class Holder {
		private static volatile LauncherApi api;

		private Holder() {
		}

		public static void install(LauncherApi a) {
			api = a;
		}

		public static LauncherApi get() {
			return api;
		}
	}
}
