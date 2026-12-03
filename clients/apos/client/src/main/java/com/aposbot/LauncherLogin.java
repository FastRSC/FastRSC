package com.aposbot;

import java.io.BufferedReader;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.lang.reflect.InvocationTargetException;
import java.math.BigInteger;
import java.net.InetAddress;
import java.net.Socket;
import java.net.URI;
import java.nio.charset.StandardCharsets;

/**
 * A login handed over by the fastrsc launcher: started with {@code --launcher}, APOS reads the world's address, the
 * account's name and a login token from its standard input, a {@code key=value} line each ({@code address},
 * {@code account}, {@code token}), and logs in with the token in the password's place, again after a drop. The token is
 * kept in memory only. The address is {@code tcp://host:port}, which stands in for the codebase and the node's port, or
 * a {@code ws://} or {@code wss://} URL, which the game's socket opens as a WebSocket ({@link #socket}); the world's RSA
 * key is read from the world itself, from the configs it sends a custom client.
 */
public final class LauncherLogin {

	private static volatile String host;
	private static volatile int port;
	private static volatile URI webSocket;
	private static volatile String account;
	private static volatile String token;
	private static volatile BigInteger exponent;
	private static volatile BigInteger modulus;
	private static volatile InetAddress tcpAddress;

	private LauncherLogin() {
	}

	/** Whether APOS was started by the launcher with a login. */
	public static boolean active() {
		return account != null && token != null;
	}

	/**
	 * Whether APOS plays a world the launcher named: started by it, or run from a folder holding its login file
	 * ({@link #readWorld}), whose accounts then log in as they are, their passwords the launcher's token.
	 */
	public static boolean world() {
		return host != null;
	}

	/** The login file of the folder APOS is run from ({@code fastrsc-login.txt}): its {@code address}, then the world's key. */
	public static void readWorld(final java.nio.file.Path file) throws IOException {
		final java.util.Map<String, String> l = lines(java.nio.file.Files.newInputStream(file));
		final String address = l.get("address");
		if (address == null) {
			throw new IOException(file + " names no address");
		}
		tokenFile(file);
		world(address);
	}

	private static volatile java.nio.file.Path tokenFile;

	/** The token's file the folder's login file names ({@code token-file}), if it names one. */
	public static void tokenFile(final java.nio.file.Path loginFile) {
		try {
			final String f = lines(java.nio.file.Files.newInputStream(loginFile)).get("token-file");
			if (f != null) {
				tokenFile = java.nio.file.Paths.get(f);
			}
		} catch (final IOException e) {
			// none: the launcher's token as handed over
		}
	}

	/**
	 * The password to log in with: FastRSC's worlds take only the launcher's token, read from its file at each login,
	 * so a renewed one is used; else the token handed over, else {@code given}.
	 */
	public static String password(final String given) {
		final java.nio.file.Path f = tokenFile;
		if (f != null) {
			try {
				final String t = new String(java.nio.file.Files.readAllBytes(f), StandardCharsets.UTF_8).trim();
				if (!t.isEmpty()) {
					return t;
				}
			} catch (final IOException e) {
				System.out.println("The launcher's token could not be read: " + e.getMessage());
			}
		}
		return token != null ? token : given;
	}

	/** The host that stands in for the codebase's: a TCP address's, else this machine. */
	public static String host() {
		return host;
	}

	/** The TCP port, or 0 for a WebSocket address. */
	public static int port() {
		return port;
	}

	public static String account() {
		return account;
	}

	public static String token() {
		return token;
	}

	public static BigInteger exponent() {
		return exponent;
	}

	public static BigInteger modulus() {
		return modulus;
	}

	/** The launcher's lines read from {@code in} until it closes, then the world's RSA key read from it. */
	public static void read(final InputStream in) throws IOException {
		final java.util.Map<String, String> l = lines(in);
		final String address = l.get("address");
		final String name = l.get("account");
		final String secret = l.get("token");
		if (address == null || name == null || secret == null) {
			throw new IOException("the launcher's login lacks its address, account or token");
		}
		account = name;
		token = secret;
		world(address);
	}

	/** {@code key=value} lines read until {@code in} closes, the first of each key kept. */
	private static java.util.Map<String, String> lines(final InputStream in) throws IOException {
		final java.util.Map<String, String> l = new java.util.HashMap<>();
		try (BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
			for (String line = r.readLine(); line != null; line = r.readLine()) {
				final int eq = line.indexOf('=');
				if (eq > 0 && !line.startsWith("#")) {
					l.putIfAbsent(line.substring(0, eq).trim(), line.substring(eq + 1).trim());
				}
			}
		}
		return l;
	}

	private static void world(final String address) throws IOException {
		final URI u = parse(address);
		if (u.getScheme().equalsIgnoreCase("tcp")) {
			host = u.getHost();
			port = u.getPort();
			tcpAddress = InetAddress.getByName(host);
		} else {
			webSocket = u;
			host = "127.0.0.1";
			port = 0;
		}
		readKey();
	}

	/**
	 * The game's connection to the server: {@code new Socket(address, port)} in Jagex's client, rewritten to this by
	 * fastrsc's build (clients/java/apos, RemapApplet). A WebSocket for the launcher's {@code ws://} or {@code wss://}
	 * address, whatever the client asked for; the launcher's {@code tcp://} address as parsed, whatever the client
	 * resolved; else the TCP socket it asked for.
	 */
	public static Socket socket(final InetAddress address, final int port) throws IOException {
		final URI ws = webSocket;
		if (ws == null) {
			final InetAddress launcher = tcpAddress;
			return new Socket(launcher != null ? launcher : address, port);
		}
		// fastrsc's WebSocket socket needs Java 11 (java.net.http), so it is built apart from APOS and found by name.
		try {
			return (Socket) Class.forName("orsc.net.WebSocketSocket").getMethod("connect", URI.class).invoke(null, ws);
		} catch (final InvocationTargetException e) {
			if (e.getCause() instanceof IOException) {
				throw (IOException) e.getCause();
			}
			throw new IOException("the WebSocket to " + ws + " failed", e.getCause());
		} catch (final ReflectiveOperationException | LinkageError e) {
			throw new IOException("this build of APOS has no WebSocket", e);
		}
	}

	/**
	 * The world's RSA key from the configs it sends a custom client: after the 4 bytes it sends a connection, a request
	 * of opcode 19 is answered by one packet whose 7th and 8th strings are the exponent and the modulus, as Plutonium's
	 * -d reads them.
	 */
	private static void readKey() throws IOException {
		final Socket s = socket(tcpAddress, port);
		try {
			s.setSoTimeout(30000);
			final DataInputStream in = new DataInputStream(s.getInputStream());
			final OutputStream out = s.getOutputStream();
			in.readFully(new byte[4]);
			out.write(new byte[] {0, 1, 19});
			out.flush();
			final int length = in.readUnsignedShort() - 2;
			if (length < 0 || length > 65535) {
				throw new IOException("the server's configs are " + length + " bytes");
			}
			final byte[] b = new byte[length];
			in.readFully(b);
			final int[] at = {0};
			string(b, at);
			string(b, at);
			at[0] += 39;
			string(b, at);
			at[0] += 2;
			string(b, at);
			at[0] += 41;
			exponent = new BigInteger(string(b, at));
			modulus = new BigInteger(string(b, at));
		} catch (final NumberFormatException | ArrayIndexOutOfBoundsException e) {
			throw new IOException("the server's configs hold no RSA key", e);
		} finally {
			s.close();
		}
	}

	/**
	 * {@code address} parsed once, its host and port the ones connected to: a {@code ws://} or {@code wss://} URL, or
	 * {@code tcp://host:port}, with no user, query or fragment. Refused unless it is {@code wss://} or its host is this
	 * machine's: without TLS the token, and an authentic client's RSA key, cross the network in the clear.
	 */
	static URI parse(final String address) throws IOException {
		final URI u;
		try {
			u = new URI(address);
		} catch (final java.net.URISyntaxException e) {
			throw new IOException("not a server address: " + address);
		}
		final String scheme = u.getScheme() == null ? "" : u.getScheme().toLowerCase(java.util.Locale.ROOT);
		final boolean tcp = scheme.equals("tcp");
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
	 * Whether {@code host}, as {@link URI#getHost} gives it, is a loopback address written out: 127.x.y.z in plain
	 * decimal, or an IPv6 literal in brackets, which {@code InetAddress} parses or refuses but never looks up.
	 */
	static boolean loopback(final String host) {
		if (host.startsWith("[") && host.endsWith("]")) {
			try {
				return InetAddress.getByName(host).isLoopbackAddress();
			} catch (final java.net.UnknownHostException e) {
				return false;
			}
		}
		if (!host.matches("127(\\.(0|[1-9][0-9]{0,2})){3}")) {
			return false;
		}
		for (final String part : host.split("\\.")) {
			if (Integer.parseInt(part) > 255) {
				return false;
			}
		}
		return true;
	}

	private static String string(final byte[] b, final int[] at) {
		final int start = at[0];
		while (b[at[0]] != 10) {
			at[0]++;
		}
		final String s = new String(b, start, at[0] - start, StandardCharsets.ISO_8859_1);
		at[0]++;
		return s;
	}
}
