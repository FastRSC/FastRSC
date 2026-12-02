package orsc.net;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;
import java.net.SocketException;
import java.net.SocketTimeoutException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.WebSocket;
import java.nio.ByteBuffer;
import java.time.Duration;
import java.util.ArrayDeque;
import java.util.Arrays;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/**
 * A game connection over a WebSocket, as a {@link Socket}: its streams carry the same bytes as a TCP game socket's.
 * Every binary message (or fragment) the server sends is appended to the input stream, its boundaries carrying
 * nothing; each write to the output stream goes out as one binary message. The {@code binary} subprotocol is offered,
 * as browsers do; Ping and Close are answered by the JDK.
 *
 * <p>It fails as a TCP socket does: a Close from the server is the end of the stream ({@code read} gives -1 once the
 * buffered bytes are read), a broken link is an {@link IOException} from every read and write, a read waits at most
 * {@link #setSoTimeout} and then throws {@link SocketTimeoutException}, and after {@link #close} every call throws
 * "Socket closed".
 */
public final class WebSocketSocket extends Socket {

	private static final Duration CONNECT_TIMEOUT = Duration.ofSeconds(20);
	/** How long a Close we sent waits for the server's before the connection is dropped. */
	private static final long CLOSE_LINGER_MS = 5_000;

	private static final HttpClient HTTP = HttpClient.newBuilder().connectTimeout(CONNECT_TIMEOUT).build();

	private final URI address;
	private final InputStream in = new In();
	private final OutputStream out = new Out();

	/** Guards everything below it. */
	private final Object lock = new Object();
	private final ArrayDeque<byte[]> chunks = new ArrayDeque<>();
	private int headOffset;
	private int available;
	private boolean endOfStream;
	private IOException failure;
	private boolean closed;
	private int soTimeoutMs;
	private WebSocket webSocket;
	/** The last send started; the next waits for it, as the JDK allows one at a time. */
	private CompletableFuture<?> lastSend = CompletableFuture.completedFuture(null);

	private WebSocketSocket(URI address) {
		this.address = address;
	}

	/** Opens the WebSocket at {@code address} ({@code ws://} or {@code wss://}), waiting for the upgrade. */
	public static Socket connect(URI address) throws IOException {
		WebSocketSocket socket = new WebSocketSocket(address);
		WebSocket ws;
		try {
			ws = HTTP.newWebSocketBuilder()
				.connectTimeout(CONNECT_TIMEOUT)
				.subprotocols("binary")
				.buildAsync(address, socket.new Listener())
				.get(CONNECT_TIMEOUT.toMillis() * 2, TimeUnit.MILLISECONDS);
		} catch (ExecutionException e) {
			Throwable cause = e.getCause() != null ? e.getCause() : e;
			throw cause instanceof IOException ? (IOException) cause
				: new IOException("WebSocket connect failed: " + address + ": " + cause, cause);
		} catch (TimeoutException e) {
			throw new SocketTimeoutException("WebSocket connect timed out: " + address);
		} catch (InterruptedException e) {
			Thread.currentThread().interrupt();
			throw new IOException("WebSocket connect interrupted: " + address, e);
		}
		synchronized (socket.lock) {
			socket.webSocket = ws;
		}
		return socket;
	}

	private final class Listener implements WebSocket.Listener {

		@Override
		public void onOpen(WebSocket ws) {
			ws.request(1);
		}

		@Override
		public CompletionStage<?> onBinary(WebSocket ws, ByteBuffer data, boolean last) {
			if (data.hasRemaining()) {
				byte[] chunk = new byte[data.remaining()];
				data.get(chunk);
				synchronized (lock) {
					chunks.addLast(chunk);
					available += chunk.length;
					lock.notifyAll();
				}
			}
			ws.request(1);
			return null;
		}

		@Override
		public CompletionStage<?> onText(WebSocket ws, CharSequence data, boolean last) {
			ws.request(1);
			return null;
		}

		@Override
		public CompletionStage<?> onClose(WebSocket ws, int statusCode, String reason) {
			synchronized (lock) {
				endOfStream = true;
				lock.notifyAll();
			}
			return null;
		}

		@Override
		public void onError(WebSocket ws, Throwable error) {
			synchronized (lock) {
				failure = error instanceof IOException ? (IOException) error
					: new SocketException("Connection reset: " + error);
				lock.notifyAll();
			}
		}
	}

	/** Caller holds {@link #lock}. */
	private void checkOpen() throws IOException {
		if (closed) {
			throw new SocketException("Socket closed");
		}
	}

	/** Waits for a byte, the end of the stream or a failure; caller holds {@link #lock}. Gives whether bytes wait. */
	private boolean awaitData() throws IOException {
		long deadline = soTimeoutMs > 0 ? System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(soTimeoutMs) : 0;
		while (true) {
			checkOpen();
			if (available > 0) {
				return true;
			}
			if (failure != null) {
				throw failure;
			}
			if (endOfStream) {
				return false;
			}
			try {
				if (deadline == 0) {
					lock.wait();
				} else {
					long left = deadline - System.nanoTime();
					if (left <= 0) {
						throw new SocketTimeoutException("Read timed out");
					}
					TimeUnit.NANOSECONDS.timedWait(lock, left);
				}
			} catch (InterruptedException e) {
				Thread.currentThread().interrupt();
				throw new java.io.InterruptedIOException("Read interrupted");
			}
		}
	}

	private final class In extends InputStream {

		@Override
		public int read() throws IOException {
			synchronized (lock) {
				if (!awaitData()) {
					return -1;
				}
				byte[] head = chunks.peekFirst();
				int b = head[headOffset++] & 0xff;
				consumed(head, 1);
				return b;
			}
		}

		@Override
		public int read(byte[] b, int off, int len) throws IOException {
			java.util.Objects.checkFromIndexSize(off, len, b.length);
			if (len == 0) {
				return 0;
			}
			synchronized (lock) {
				if (!awaitData()) {
					return -1;
				}
				int n = 0;
				while (n < len && available > 0) {
					byte[] head = chunks.peekFirst();
					int take = Math.min(len - n, head.length - headOffset);
					System.arraycopy(head, headOffset, b, off + n, take);
					headOffset += take;
					n += take;
					consumed(head, take);
				}
				return n;
			}
		}

		/** Caller holds {@link #lock} and has taken {@code n} bytes of {@code head}. */
		private void consumed(byte[] head, int n) {
			available -= n;
			if (headOffset == head.length) {
				chunks.removeFirst();
				headOffset = 0;
			}
		}

		@Override
		public int available() throws IOException {
			synchronized (lock) {
				checkOpen();
				if (available == 0 && failure != null) {
					throw failure;
				}
				return available;
			}
		}

		@Override
		public void close() {
			WebSocketSocket.this.close();
		}
	}

	private final class Out extends OutputStream {

		@Override
		public void write(int b) throws IOException {
			write(new byte[]{(byte) b}, 0, 1);
		}

		@Override
		public void write(byte[] b, int off, int len) throws IOException {
			java.util.Objects.checkFromIndexSize(off, len, b.length);
			if (len == 0) {
				return;
			}
			ByteBuffer message = ByteBuffer.wrap(Arrays.copyOfRange(b, off, off + len));
			CompletableFuture<?> send;
			synchronized (lock) {
				checkOpen();
				if (failure != null) {
					throw failure;
				}
				WebSocket ws = webSocket;
				send = lastSend.handle((r, e) -> null).thenCompose(x -> ws.sendBinary(message, true));
				lastSend = send;
			}
			try {
				send.get();
			} catch (ExecutionException e) {
				Throwable cause = e.getCause() != null ? e.getCause() : e;
				throw cause instanceof IOException ? (IOException) cause
					: new SocketException("Broken pipe: " + cause);
			} catch (InterruptedException e) {
				Thread.currentThread().interrupt();
				throw new java.io.InterruptedIOException("Write interrupted");
			}
		}

		@Override
		public void close() {
			WebSocketSocket.this.close();
		}
	}

	@Override
	public InputStream getInputStream() throws IOException {
		synchronized (lock) {
			checkOpen();
		}
		return in;
	}

	@Override
	public OutputStream getOutputStream() throws IOException {
		synchronized (lock) {
			checkOpen();
		}
		return out;
	}

	/** Sends a Close once the pending send is out, and drops the connection if the server's has not come in time. */
	@Override
	public void close() {
		WebSocket ws;
		CompletableFuture<?> pending;
		synchronized (lock) {
			if (closed) {
				return;
			}
			closed = true;
			ws = webSocket;
			pending = lastSend;
			chunks.clear();
			available = 0;
			lock.notifyAll();
		}
		if (ws == null) {
			return;
		}
		pending.handle((r, e) -> null)
			.thenCompose(x -> ws.sendClose(WebSocket.NORMAL_CLOSURE, ""))
			.whenComplete((r, e) -> {
				if (e != null) {
					ws.abort();
				}
			});
		CompletableFuture.delayedExecutor(CLOSE_LINGER_MS, TimeUnit.MILLISECONDS).execute(() -> {
			if (!ws.isInputClosed()) {
				ws.abort();
			}
		});
	}

	@Override
	public boolean isClosed() {
		synchronized (lock) {
			return closed;
		}
	}

	@Override
	public boolean isConnected() {
		return true;
	}

	@Override
	public void setSoTimeout(int timeout) throws SocketException {
		if (timeout < 0) {
			throw new IllegalArgumentException("timeout < 0");
		}
		synchronized (lock) {
			if (closed) {
				throw new SocketException("Socket closed");
			}
			soTimeoutMs = timeout;
		}
	}

	@Override
	public int getSoTimeout() {
		synchronized (lock) {
			return soTimeoutMs;
		}
	}

	/** Each write is sent at once, so there is nothing to delay. */
	@Override
	public void setTcpNoDelay(boolean on) {
	}

	@Override
	public boolean getTcpNoDelay() {
		return true;
	}

	@Override
	public String toString() {
		return "WebSocketSocket[" + address + "]";
	}
}
