package orsc.net;

import java.io.IOException;
import java.net.Socket;
import java.net.URI;
import java.net.URISyntaxException;
import java.util.Locale;

/**
 * Where the game connection goes. A server address ({@code Cache/ip.txt}, or {@code Config.SERVER_IP}) that is a
 * {@code ws://} or {@code wss://} URL is a WebSocket game port, reached through the platform's {@link WebSocketTransport}
 * (the port from {@code port.txt} is not used: the URL names its own); any other address is a host for a TCP socket on
 * the given port, as always.
 *
 * <p>Only the desktop client installs a transport ({@code OpenRSC.main}); on a platform without one, a WebSocket address
 * fails to connect as an unreachable host does.
 */
public final class ServerAddress {

	/** The platform's WebSocket game connection, as a {@link Socket} whose streams carry the game bytes. */
	public interface WebSocketTransport {
		Socket open(URI address) throws IOException;
	}

	private static volatile WebSocketTransport webSocket;

	private ServerAddress() {
	}

	public static void setWebSocketTransport(WebSocketTransport transport) {
		webSocket = transport;
	}

	/** Whether {@code address} names a WebSocket game port rather than a TCP host. */
	public static boolean isWebSocket(String address) {
		if (address == null) {
			return false;
		}
		String a = address.trim().toLowerCase(Locale.ROOT);
		return a.startsWith("ws://") || a.startsWith("wss://");
	}

	/** The connection to a {@code ws://} or {@code wss://} address. */
	public static Socket openWebSocket(String address) throws IOException {
		WebSocketTransport transport = webSocket;
		if (transport == null) {
			throw new IOException("This client has no WebSocket transport: " + address);
		}
		URI uri;
		try {
			uri = new URI(address.trim());
		} catch (URISyntaxException e) {
			throw new IOException("Not a WebSocket address: " + address, e);
		}
		if (uri.getHost() == null) {
			throw new IOException("Not a WebSocket address: " + address);
		}
		return transport.open(uri);
	}
}
