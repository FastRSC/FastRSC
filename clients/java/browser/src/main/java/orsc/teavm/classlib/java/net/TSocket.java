package orsc.teavm.classlib.java.net;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import orsc.BrowserRuntime;
import orsc.net.WebSocketConn;

/**
 * {@link java.net.Socket} for the browser: the game connection is a WebSocket ({@link WebSocketConn}), to the page's
 * server ({@link BrowserRuntime#serverUrl}) or, without one, to {@code ws(s)://host:port/} for the address the client
 * picked. The client only ever uses a socket's streams, so {@code Network_Socket} drives it unchanged.
 */
public class TSocket {
	private final WebSocketConn conn;

	public TSocket(TInetAddress address, int port) throws IOException {
		String url = BrowserRuntime.serverUrl != null
			? BrowserRuntime.serverUrl
			: WebSocketConn.serverUrl(address.getHostName(), port);
		conn = new WebSocketConn(url);
		conn.connect();
	}

	public InputStream getInputStream() {
		return conn.getInputStream();
	}

	public OutputStream getOutputStream() {
		return conn.getOutputStream();
	}

	public void setSoTimeout(int timeout) {
	}

	public void setTcpNoDelay(boolean on) {
	}

	public void close() {
		conn.close();
	}
}
