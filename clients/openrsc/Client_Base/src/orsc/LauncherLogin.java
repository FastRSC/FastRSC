package orsc;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;

/**
 * A login handed over by the fastrsc launcher: started with {@code --launcher}, the client reads the world's address,
 * the account's name and a login token from its standard input, a {@code key=value} line each ({@code address},
 * {@code account}, {@code token}). The address stands in for {@code Cache/ip.txt} and {@code port.txt} everywhere the
 * client reads them, the server's configs included. The client logs in with the token in the password's place at its start, and the
 * login screen holds the name and the token after a logout, so its Ok logs in again. The token is kept in memory only:
 * it is never saved with the remembered credentials.
 */
public final class LauncherLogin {

	private static volatile String host;
	private static volatile int port;
	private static volatile String account;
	private static volatile String token;
	private static volatile boolean pending;

	private LauncherLogin() {
	}

	/** Whether this client was started by the launcher with a login. */
	public static boolean active() {
		return account != null && token != null;
	}

	/** The server the launcher named: a {@code ws(s)://} URL, or a TCP host; it stands in for {@code Cache/ip.txt}. */
	public static String host() {
		return host;
	}

	/** The TCP port the launcher named, 0 for a WebSocket URL; it stands in for {@code Cache/port.txt}. */
	public static int port() {
		return port;
	}

	public static String account() {
		return account;
	}

	public static String token() {
		return token;
	}

	/** True once, for the login screen's first input: the start's login. */
	public static boolean takePending() {
		if (!pending) {
			return false;
		}
		pending = false;
		return true;
	}

	/**
	 * The launcher's lines read from {@code in} until it closes: the address set as the server (a {@code ws://} or
	 * {@code wss://} URL as it is, {@code tcp://host:port} as a host and port), the name and token kept for the login.
	 */
	public static void read(InputStream in) throws IOException {
		String address = null;
		String name = null;
		String secret = null;
		BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
		for (String line = r.readLine(); line != null; line = r.readLine()) {
			int eq = line.indexOf('=');
			if (eq <= 0) {
				continue;
			}
			String key = line.substring(0, eq).trim();
			String value = line.substring(eq + 1).trim();
			if (key.equals("address")) {
				address = value;
			} else if (key.equals("account")) {
				name = value;
			} else if (key.equals("token")) {
				secret = value;
			}
		}
		if (address == null || name == null || secret == null) {
			throw new IOException("the launcher's login lacks its address, account or token");
		}
		java.net.URI u = parse(address);
		if (u.getScheme().equalsIgnoreCase("tcp")) {
			host = u.getHost();
			port = u.getPort();
		} else {
			host = address;
			port = 0;
		}
		Config.SERVER_IP = host;
		Config.SERVER_PORT = port;
		account = name;
		token = secret;
		pending = true;
	}

	/**
	 * {@code address} parsed once, its host and port the ones connected to: a {@code ws://} or {@code wss://} URL, or
	 * {@code tcp://host:port}, with no user, query or fragment. Refused unless it is {@code wss://} or its host is this
	 * machine's: without TLS the token, and an authentic client's RSA key, cross the network in the clear.
	 */
	static java.net.URI parse(String address) throws IOException {
		java.net.URI u;
		try {
			u = new java.net.URI(address);
		} catch (java.net.URISyntaxException e) {
			throw new IOException("not a server address: " + address);
		}
		String scheme = u.getScheme() == null ? "" : u.getScheme().toLowerCase(java.util.Locale.ROOT);
		boolean tcp = scheme.equals("tcp");
		if (!tcp && !scheme.equals("ws") && !scheme.equals("wss")) {
			throw new IOException("not a ws://, wss:// or tcp:// address: " + address);
		}
		if (u.getHost() == null || u.getRawUserInfo() != null || u.getRawQuery() != null || u.getRawFragment() != null
				|| u.getPort() > 65535 || tcp && (u.getPort() <= 0 || !u.getRawPath().isEmpty() && !u.getRawPath().equals("/"))) {
			throw new IOException("not a server address: " + address);
		}
		if (!scheme.equals("wss") && !loopback(u.getHost())) {
			throw new IOException("refused: " + address + " is not wss://; only this machine is reached without TLS");
		}
		return u;
	}

	/**
	 * Whether {@code host}, as {@link java.net.URI#getHost} gives it, is a loopback address written out: 127.x.y.z in
	 * plain decimal, or an IPv6 literal in brackets, which {@code InetAddress} parses or refuses but never looks up.
	 */
	static boolean loopback(String host) {
		if (host.startsWith("[") && host.endsWith("]")) {
			try {
				return java.net.InetAddress.getByName(host).isLoopbackAddress();
			} catch (java.net.UnknownHostException e) {
				return false;
			}
		}
		if (!host.matches("127(\\.(0|[1-9][0-9]{0,2})){3}")) {
			return false;
		}
		for (String part : host.split("\\.")) {
			if (Integer.parseInt(part) > 255) {
				return false;
			}
		}
		return true;
	}
}
