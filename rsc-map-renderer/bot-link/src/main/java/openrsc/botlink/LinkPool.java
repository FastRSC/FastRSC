// SPDX-License-Identifier: MIT
package openrsc.botlink;

import java.io.IOException;
import java.net.URI;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;
import org.jetbrains.annotations.Nullable;

/**
 * The links to one server JVM signed in by one session token, serving every world the JVM runs: channels go on a live
 * link with room ({@link BotLink.Welcome#maxChannels}), and a new link is connected when none has, up to
 * {@code maxLinks}. A lost link is replaced on the next open, after a backoff of 250 ms doubling to 8 s while connects
 * keep failing. Thread-safe.
 */
public final class LinkPool implements AutoCloseable {

    private final URI uri;
    private final String session;
    private final BotLink.Options options;
    private final int maxLinks;
    private final List<BotLink> links = new ArrayList<>();
    private int failures;
    private long nextConnectNanos;
    private @Nullable IOException refusal;
    private long refusedNanos;
    private volatile boolean closed;

    /** @param session the session token every link of the pool says HELLO with */
    public LinkPool(URI uri, String session, BotLink.Options options, int maxLinks) {
        if (maxLinks < 1) {
            throw new IllegalArgumentException("maxLinks " + maxLinks);
        }
        this.uri = uri;
        this.session = session;
        this.options = options;
        this.maxLinks = maxLinks;
    }

    public URI uri() {
        return uri;
    }

    /** The JVM's WELCOME, connecting a link if none is up. */
    public BotLink.Welcome welcome() throws IOException {
        synchronized (links) {
            prune();
            if (!links.isEmpty()) {
                return links.getFirst().welcome();
            }
            return connect(Long.MAX_VALUE).welcome();
        }
    }

    /** Links up. */
    public int links() {
        synchronized (links) {
            prune();
            return links.size();
        }
    }

    /** Opens a stream channel for {@code r}: see {@link #open(BotLink.OpenRequest, Channel.Receiver)}. */
    public Channel open(BotLink.OpenRequest r) throws IOException {
        return open(r, null);
    }

    /**
     * Opens a channel for {@code r} on a link with room, raw when {@code receiver} is given
     * ({@link BotLink#open(BotLink.OpenRequest, Channel.Receiver)}); a link lost while it waits is replaced and the open
     * made again, once.
     *
     * @throws BotLink.OpenRefused for an answer other than OK
     * @throws BotLink.LinkError when the server refused the link: its session, its protocol
     */
    public Channel open(BotLink.OpenRequest r, Channel.@Nullable Receiver receiver) throws IOException {
        return open(r, receiver, Long.MAX_VALUE);
    }

    /**
     * {@link #open(BotLink.OpenRequest, Channel.Receiver)}, but a connect refused after {@code refusedAfter} (by
     * {@link System#nanoTime}) is thrown again at once, with no backoff and no connect.
     */
    private Channel open(BotLink.OpenRequest r, Channel.@Nullable Receiver receiver, long refusedAfter)
            throws IOException {
        IOException last = null;
        for (int attempt = 0; attempt < 2; attempt++) {
            BotLink link = pick(refusedAfter);
            try {
                return link.open(r, receiver);
            } catch (BotLink.OpenRefused e) {
                // Opens picked at once can fill a link past what pick() saw: a full link is tried elsewhere, once.
                if (e.status() != BotLink.Status.BOT_LIMIT || attempt > 0) {
                    throw e;
                }
                last = e;
            } catch (IOException e) {
                if (link.alive()) {
                    throw e;
                }
                last = e;
            }
        }
        throw last;
    }

    /** A managed stream channel: see {@link #openManaged(BotLink.OpenRequest, Channel.Receiver, Managed.Listener)}. */
    public Managed openManaged(BotLink.OpenRequest r, Managed.Listener listener) throws IOException {
        return openManaged(r, null, listener);
    }

    /**
     * A channel for {@code r} that the pool keeps open, raw when {@code receiver} is given, which then hears every
     * channel's bytes in turn: when its link is lost it is opened again on another link, reattach only
     * ({@link BotLink.OpenRequest#reattachOnly}), which the server answers by reattaching the held player (the full login
     * state sent again), and {@code listener} is handed the new channel. It stays closed after a server close, a
     * {@link Channel.End#TAKEN_OVER}, a refused reopen (the player no longer held: never a fresh login) or a reopen
     * whose connect was refused ({@link #refused}).
     *
     * @throws BotLink.OpenRefused when the first open is refused
     */
    public Managed openManaged(BotLink.OpenRequest r, Channel.@Nullable Receiver receiver, Managed.Listener listener)
            throws IOException {
        Managed m = new Managed(this, r, receiver, listener);
        m.attach(open(r, receiver));
        return m;
    }

    private BotLink pick(long refusedAfter) throws IOException {
        synchronized (links) {
            if (closed) {
                throw new IOException("link pool closed");
            }
            prune();
            BotLink best = null;
            for (BotLink l : links) {
                if (l.load() < l.welcome().maxChannels() && (best == null || l.load() < best.load())) {
                    best = l;
                }
            }
            if (best != null) {
                return best;
            }
            if (links.size() < maxLinks) {
                return connect(refusedAfter);
            }
            throw new IOException("every link to " + uri + " is full: " + maxLinks + " links of "
                    + links.getFirst().welcome().maxChannels() + " channels");
        }
    }

    /** A new link, after the backoff; under the lock. */
    private BotLink connect(long refusedAfter) throws IOException {
        IOException r = refusal;
        if (r != null && refusedNanos > refusedAfter) {
            throw r;
        }
        long wait = nextConnectNanos - System.nanoTime();
        if (wait > 0) {
            try {
                TimeUnit.NANOSECONDS.sleep(wait);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new IOException("interrupted", e);
            }
        }
        try {
            BotLink l = BotLink.connect(uri, session, options);
            failures = 0;
            nextConnectNanos = 0;
            refusal = null;
            links.add(l);
            return l;
        } catch (IOException e) {
            failures++;
            long backoff = Math.min(8_000, 250L << Math.min(5, failures - 1));
            nextConnectNanos = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(backoff);
            if (refused(e)) {
                refusal = e;
                refusedNanos = System.nanoTime();
            }
            throw e;
        }
    }

    private void prune() {
        links.removeIf(l -> !l.alive());
    }

    @Override
    public void close() {
        List<BotLink> all;
        synchronized (links) {
            closed = true;
            all = new ArrayList<>(links);
            links.clear();
        }
        all.forEach(BotLink::close);
    }

    /**
     * Whether {@code e} is a connect the host refused outright: nothing listens on the port. Its innermost cause is a
     * {@link java.net.ConnectException}, which the JDK's WebSocket client also wraps around an unreachable network, a
     * name that does not resolve and its own connect timeout: none of those is one.
     */
    static boolean refused(Throwable e) {
        Throwable t = e;
        while (true) {
            String message = t.getMessage();
            if (t instanceof java.io.InterruptedIOException
                    || t instanceof java.net.http.HttpTimeoutException
                    || (message != null && message.contains("timed out"))) {
                return false;
            }
            Throwable cause = t.getCause();
            if (cause == null || cause == t) {
                return t instanceof java.net.ConnectException;
            }
            t = cause;
        }
    }

    /** A channel kept open across lost links ({@link #openManaged}). */
    public static final class Managed {

        /** What a managed channel tells its owner, on the pool's threads. */
        public interface Listener {
            /**
             * Its link was lost: what the channel's stream had begun of a frame will never end, and the reopens begin.
             * Called before any byte of a reattached channel.
             */
            default void lost() {}

            /** A reopen reattached: the server sends the full login state on {@code c}, as to a fresh login. */
            void reattached(Channel c);

            /** It will not be reopened: {@code why} ended it, or {@code error} refused the reopen. */
            void ended(Channel.End why, @Nullable IOException error);
        }

        private final LinkPool pool;
        private final BotLink.OpenRequest request;
        private final BotLink.OpenRequest reopenRequest;
        private final Channel.@Nullable Receiver receiver;
        private final Listener listener;
        private volatile @Nullable Channel current;
        private volatile boolean stopped;

        Managed(LinkPool pool, BotLink.OpenRequest request, Channel.@Nullable Receiver receiver, Listener listener) {
            this.pool = pool;
            this.request = request;
            this.reopenRequest = new BotLink.OpenRequest(
                    request.world(), request.version(), request.username(), request.uid(), request.limits(), true);
            this.receiver = receiver;
            this.listener = listener;
        }

        /** The channel now: ended while a reopen is under way, or for good once {@link Listener#ended} was called. */
        public @Nullable Channel current() {
            return current;
        }

        /**
         * Sends {@code n} bytes of {@code b} on the channel now; false, the bytes dropped, while it is between links or
         * after it ended, as a socket that went away drops what its client wrote.
         */
        public boolean send(byte[] b, int off, int n) {
            Channel c = current;
            if (c == null) {
                return false;
            }
            try {
                c.send(b, off, n);
                return true;
            } catch (IOException e) {
                return false;
            }
        }

        /** Stops reopening and closes the channel. */
        public void close() {
            stopped = true;
            Channel c = current;
            if (c != null) {
                c.close();
            }
        }

        void attach(Channel c) {
            current = c;
            var _ = c.ended().thenAccept(why -> {
                if (why == Channel.End.LINK_LOST && !stopped && !pool.closed) {
                    Thread.ofVirtual()
                            .name("botlink-reopen-" + request.username())
                            .start(this::reopen);
                } else {
                    listener.ended(why, null);
                }
            });
        }

        /**
         * Opens again, reattach only, until four hold times have passed: the server holds the player for one, then lets
         * it go once it can, and an open finds it until it has gone. A connect refused since the link was lost, this
         * channel's or another reopen's, ends it at once; a connect that fails otherwise is tried again. Each wait is a
         * backoff of 250 ms
         * doubling to 4 s, or a THROTTLED answer's {@code retry_after_ms} if longer, spread as
         * {@link BotLink#retryWaitMs} spreads it. A THROTTLED is retried only when the options leave it to the caller
         * ({@code waitOutThrottled(false)}): else the open waited it out already, and it ends the channel.
         */
        private void reopen() {
            long lostAt = System.nanoTime();
            listener.lost();
            Channel was = current;
            long holdS = 30;
            if (was != null) {
                BotLink.Welcome w = was.link().welcomeOrNull();
                if (w != null) {
                    holdS = Math.max(1, w.holdS());
                }
            }
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(holdS * 4);
            long backoff = 250;
            IOException last = null;
            while (!stopped && !pool.closed && System.nanoTime() < deadline) {
                long hint = 0;
                try {
                    Channel c = pool.open(reopenRequest, receiver, lostAt);
                    attach(c);
                    listener.reattached(c);
                    return;
                } catch (BotLink.OpenRefused e) {
                    // An already-logged-in answer while the old player departs: it may log in shortly.
                    boolean departing = e.status() == BotLink.Status.REFUSED && e.code() == 4;
                    boolean throttled = e.status() == BotLink.Status.THROTTLED && !pool.options.waitOutThrottled();
                    if (!departing && !throttled) {
                        listener.ended(Channel.End.LINK_LOST, e);
                        return;
                    }
                    hint = throttled ? e.retryAfterMs() : 0;
                    last = e;
                } catch (BotLink.LinkError e) {
                    if (e.refusesEveryLink()) {
                        listener.ended(Channel.End.LINK_LOST, e);
                        return;
                    }
                    last = e;
                } catch (IOException e) {
                    if (refused(e)) {
                        listener.ended(Channel.End.LINK_LOST, e);
                        return;
                    }
                    last = e;
                }
                long wait = Math.max(backoff, hint);
                long left = TimeUnit.NANOSECONDS.toMillis(deadline - System.nanoTime());
                if (wait > left) {
                    break;
                }
                try {
                    Thread.sleep(BotLink.retryWaitMs(wait, left));
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    return;
                }
                backoff = Math.min(4_000, backoff * 2);
            }
            listener.ended(Channel.End.LINK_LOST, last);
        }
    }
}
