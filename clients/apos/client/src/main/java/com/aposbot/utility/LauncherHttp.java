package com.aposbot.utility;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.Socket;
import java.net.URL;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * {@link LauncherApi} over HTTP to {@code 127.0.0.1:<port>}, the machine token as a bearer token. The launcher refuses
 * a request with an {@code Origin} header, which {@link HttpURLConnection} never sends.
 */
public final class LauncherHttp implements LauncherApi {

	private static final int TIMEOUT_MS = 3000;

	@Override
	public String token() {
		String named = System.getenv("FASTRSC_TOKEN_FILE");
		File f = named != null && !named.isEmpty() ? new File(named)
			: new File(System.getProperty("user.home"), "FastRSC" + File.separator + ".token");
		try {
			String t = new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8).trim();
			return t.isEmpty() ? null : t;
		} catch (IOException e) {
			return null;
		}
	}

	@Override
	public Worlds worlds(int port, String token, String character) throws IOException {
		String path = character == null ? "/worlds" : "/worlds?character=" + URLEncoder.encode(character, "UTF-8");
		String text = request(port, token, "GET", path, null);
		try {
			Map<?, ?> o = Json.object(Json.parse(text));
			List<World> list = new ArrayList<>();
			for (Object w : Json.array(o.get("worlds"))) {
				Map<?, ?> m = Json.object(w);
				list.add(new World(Json.integer(m.get("world")), Json.integer(m.get("population")),
					Boolean.TRUE.equals(m.get("full"))));
			}
			Object current = o.get("current");
			return new Worlds(Json.integer(o.get("default")), list,
				current == null ? -1 : "default".equals(current) ? 0 : Json.integer(current));
		} catch (IOException | RuntimeException e) {
			throw failure("Bad answer", e);
		}
	}

	/** A failure shown by its short reason, the words rsc-c's client shows; its cause to the log. */
	private static IOException failure(String reason, Exception cause) {
		System.out.println("Launcher: " + reason + ": " + cause);
		return new IOException(reason, cause);
	}

	@Override
	public void play(Socket socket, int port, String token, int world) throws IOException {
		byte[] body = ("{\"world\":" + (world > 0 ? String.valueOf(world) : "\"default\"") + "}")
			.getBytes(StandardCharsets.UTF_8);
		String head = "POST /play HTTP/1.1\r\nHost: 127.0.0.1:" + port + "\r\nAuthorization: Bearer " + token
			+ "\r\nConnection: Upgrade\r\nUpgrade: fastrsc-game\r\nContent-Type: application/json\r\nContent-Length: "
			+ body.length + "\r\n\r\n";
		try {
			OutputStream out = socket.getOutputStream();
			out.write(head.getBytes(StandardCharsets.US_ASCII));
			out.write(body);
			out.flush();
		} catch (IOException e) {
			throw failure("No launcher", e);
		}
		// One byte at a time, so nothing after the blank line, the game's first bytes, is read here.
		InputStream in;
		ByteArrayOutputStream h = new ByteArrayOutputStream();
		try {
			in = socket.getInputStream();
			int last4 = 0;
			while (last4 != 0x0D0A0D0A) {
				int b = in.read();
				if (b < 0 || h.size() > 16384) {
					throw new IOException("No answer");
				}
				h.write(b);
				last4 = (last4 << 8) | b;
			}
		} catch (IOException e) {
			throw failure("No answer", e);
		}
		String[] lines = new String(h.toByteArray(), StandardCharsets.ISO_8859_1).split("\r\n");
		String[] status = lines[0].split(" ");
		int code;
		try {
			code = status.length > 1 && lines[0].startsWith("HTTP/") ? Integer.parseInt(status[1]) : -1;
		} catch (NumberFormatException e) {
			code = -1;
		}
		if (code == 101) {
			return;
		}
		int length = 0;
		for (String line : lines) {
			int colon = line.indexOf(':');
			if (colon > 0 && line.substring(0, colon).trim().equalsIgnoreCase("Content-Length")) {
				try {
					length = Math.min(Integer.parseInt(line.substring(colon + 1).trim()), 65536);
				} catch (NumberFormatException ignored) {
				}
			}
		}
		byte[] b = new byte[Math.max(length, 0)];
		int n = 0;
		try {
			for (int r; n < b.length && (r = in.read(b, n, b.length - n)) > 0; ) {
				n += r;
			}
		} catch (IOException e) {
			System.out.println("Launcher: the refusal's body: " + e);
		}
		throw new IOException(reason(code, new String(b, 0, n, StandardCharsets.UTF_8)));
	}

	/** A refusal's {@code {"error": "..."}}, else its status. */
	private static String reason(int code, String body) {
		try {
			Object e = Json.object(Json.parse(body)).get("error");
			if (e instanceof String && !((String) e).isEmpty()) {
				return (String) e;
			}
		} catch (IOException ignored) {
		}
		return code < 0 ? "Not the launcher" : "HTTP " + code;
	}

	private static String request(int port, String token, String method, String path, String json) throws IOException {
		HttpURLConnection c = (HttpURLConnection) new URL("http", "127.0.0.1", port, path).openConnection();
		try {
			c.setConnectTimeout(TIMEOUT_MS);
			c.setReadTimeout(TIMEOUT_MS);
			c.setUseCaches(false);
			c.setInstanceFollowRedirects(false);
			c.setRequestMethod(method);
			c.setRequestProperty("Authorization", "Bearer " + token);
			c.setRequestProperty("Accept", "application/json");
			try {
				if (json != null) {
					byte[] b = json.getBytes(StandardCharsets.UTF_8);
					c.setDoOutput(true);
					c.setRequestProperty("Content-Type", "application/json");
					c.setFixedLengthStreamingMode(b.length);
					try (OutputStream out = c.getOutputStream()) {
						out.write(b);
					}
				} else {
					c.connect();
				}
			} catch (IOException e) {
				throw failure("No launcher", e);
			}
			int code;
			String text;
			try {
				code = c.getResponseCode();
				InputStream in = code >= 400 ? c.getErrorStream() : c.getInputStream();
				text = in == null ? "" : read(in);
			} catch (IOException e) {
				throw failure("Not the launcher", e);
			}
			if (code < 0) {
				throw new IOException("Not the launcher");
			}
			if (code / 100 != 2) {
				throw new IOException("HTTP " + code);
			}
			return text;
		} finally {
			c.disconnect();
		}
	}

	private static String read(InputStream in) throws IOException {
		try (InputStream i = in) {
			ByteArrayOutputStream out = new ByteArrayOutputStream();
			byte[] buf = new byte[4096];
			for (int n; (n = i.read(buf)) > 0; ) {
				out.write(buf, 0, n);
			}
			return new String(out.toByteArray(), StandardCharsets.UTF_8);
		}
	}

	/** Just enough JSON: objects, arrays, strings, numbers, booleans and null. */
	static final class Json {
		private final String s;
		private int i;

		private Json(String s) {
			this.s = s;
		}

		static Object parse(String s) throws IOException {
			Json j = new Json(s);
			Object v = j.value();
			j.space();
			if (j.i != s.length()) {
				throw new IOException("bad JSON");
			}
			return v;
		}

		static Map<?, ?> object(Object o) throws IOException {
			if (!(o instanceof Map)) {
				throw new IOException("bad JSON");
			}
			return (Map<?, ?>) o;
		}

		static List<?> array(Object o) throws IOException {
			if (!(o instanceof List)) {
				throw new IOException("bad JSON");
			}
			return (List<?>) o;
		}

		static int integer(Object o) throws IOException {
			if (!(o instanceof Double)) {
				throw new IOException("bad JSON");
			}
			return (int) (double) (Double) o;
		}

		private void space() {
			while (i < s.length() && Character.isWhitespace(s.charAt(i))) {
				i++;
			}
		}

		private Object value() throws IOException {
			space();
			if (i >= s.length()) {
				throw new IOException("bad JSON");
			}
			char c = s.charAt(i);
			if (c == '{') {
				i++;
				Map<String, Object> m = new LinkedHashMap<>();
				space();
				if (peek('}')) {
					return m;
				}
				do {
					space();
					String k = string();
					space();
					expect(':');
					m.put(k, value());
					space();
				} while (peek(','));
				expect('}');
				return m;
			}
			if (c == '[') {
				i++;
				List<Object> l = new ArrayList<>();
				space();
				if (peek(']')) {
					return l;
				}
				do {
					l.add(value());
					space();
				} while (peek(','));
				expect(']');
				return l;
			}
			if (c == '"') {
				return string();
			}
			if (s.startsWith("true", i)) {
				i += 4;
				return Boolean.TRUE;
			}
			if (s.startsWith("false", i)) {
				i += 5;
				return Boolean.FALSE;
			}
			if (s.startsWith("null", i)) {
				i += 4;
				return null;
			}
			int start = i;
			while (i < s.length() && "+-0123456789.eE".indexOf(s.charAt(i)) >= 0) {
				i++;
			}
			try {
				return Double.parseDouble(s.substring(start, i));
			} catch (NumberFormatException e) {
				throw new IOException("bad JSON");
			}
		}

		private String string() throws IOException {
			expect('"');
			StringBuilder b = new StringBuilder();
			while (i < s.length()) {
				char c = s.charAt(i++);
				if (c == '"') {
					return b.toString();
				}
				if (c == '\\') {
					if (i >= s.length()) {
						break;
					}
					char e = s.charAt(i++);
					if (e == 'u') {
						if (i + 4 > s.length()) {
							break;
						}
						try {
							b.append((char) Integer.parseInt(s.substring(i, i + 4), 16));
						} catch (NumberFormatException x) {
							throw new IOException("bad JSON");
						}
						i += 4;
					} else {
						int k = "\"\\/bfnrt".indexOf(e);
						if (k < 0) {
							throw new IOException("bad JSON");
						}
						b.append("\"\\/\b\f\n\r\t".charAt(k));
					}
				} else {
					b.append(c);
				}
			}
			throw new IOException("bad JSON");
		}

		private boolean peek(char c) {
			if (i < s.length() && s.charAt(i) == c) {
				i++;
				return true;
			}
			return false;
		}

		private void expect(char c) throws IOException {
			if (!peek(c)) {
				throw new IOException("bad JSON");
			}
		}
	}
}
