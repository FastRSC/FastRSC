package orsc.teavm.classlib.java.net;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import orsc.BrowserRuntime;
import orsc.net.BrowserLink;
import orsc.net.WebSocketConn;

/**
 * {@link java.net.Socket} for the browser: a socket of the page's link ({@link BrowserLink}) when the page signed the
 * client in with a token; else the game connection is a WebSocket ({@link WebSocketConn}), to the page's server
 * ({@link BrowserRuntime#serverUrl}) or, without one, to {@code ws(s)://host:port/} for the address the client picked.
 * The client only ever uses a socket's streams, so {@code Network_Socket} drives it unchanged.
 */
public class TSocket {
	private final WebSocketConn conn;
	private final BrowserLink.Streams linked;

	public TSocket(TInetAddress address, int port) throws IOException {
		if (BrowserLink.active()) {
			conn = null;
			linked = BrowserLink.socket();
			return;
		}
		linked = null;
		String url = BrowserRuntime.serverUrl != null
			? BrowserRuntime.serverUrl
			: WebSocketConn.serverUrl(address.getHostName(), port);
		conn = new WebSocketConn(url);
		conn.connect();
	}

	public InputStream getInputStream() {
		return linked != null ? linked.in() : conn.getInputStream();
	}

	public OutputStream getOutputStream() {
		return linked != null ? linked.out() : conn.getOutputStream();
	}

	public void setSoTimeout(int timeout) {
	}

	public void setTcpNoDelay(boolean on) {
	}

	public void close() {
		if (linked != null) {
			linked.close();
		} else {
			conn.close();
		}
	}
}
