package orsc.teavm.classlib.java.net;

/**
 * {@link java.net.InetAddress} for the browser, which has no name lookup of its own: the address keeps the host name,
 * which {@link TSocket}'s WebSocket resolves when it connects.
 */
public class TInetAddress {
	private final String hostName;

	private TInetAddress(String hostName) {
		this.hostName = hostName;
	}

	public static TInetAddress getByName(String host) {
		return new TInetAddress(host == null || host.isEmpty() ? "localhost" : host);
	}

	public String getHostName() {
		return hostName;
	}

	public String getHostAddress() {
		return hostName;
	}

	@Override
	public String toString() {
		return hostName + "/" + hostName;
	}
}
