// SPDX-License-Identifier: MIT
package openrsc.botlink;

import java.io.IOException;
import java.net.URI;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;
import org.jetbrains.annotations.Nullable;

/**
 * The links to one world: channels go on a live link with room ({@link BotLink.Welcome#maxChannels}), and a new link
 * is connected when none has, up to {@code maxLinks}. A lost link is replaced on the next open, after a backoff of
 * 250 ms doubling to 8 s while connects keep failing. Thread-safe.
 */
public final class LinkPool implements AutoCloseable {

    private final URI uri;
    private final BotLink.Options options;
    private final int maxLinks;
    private final List<BotLink> links = new ArrayList<>();
    private int failures;
    private long nextConnectNanos;
    private volatile boolean closed;

    public LinkPool(URI uri, BotLink.Options options, int maxLinks) {
        if (maxLinks < 1) {
            throw new IllegalArgumentException("maxLinks " + maxLinks);
        }
        this.uri = uri;
        this.options = options;
        this.maxLinks = maxLinks;
    }

    public URI uri() {
        return uri;
    }

    /** The world's WELCOME, connecting a link if none is up. */
    public BotLink.Welcome welcome() throws IOException {
        synchronized (links) {
            prune();
            if (!links.isEmpty()) {
                return links.getFirst().welcome();
            }
            return connect().welcome();
        }
    }

    /** Links up. */
    public int links() {
        synchronized (links) {
            prune();
            return links.size();
        }
    }

    /**
     * Opens a channel for {@code r} on a link with room; a link lost while it waits is replaced and the open made
     * again, once.
     *
     * @throws BotLink.OpenRefused for an answer other than OK
     */
    public Channel open(BotLink.OpenRequest r) throws IOException {
        IOException last = null;
        for (int attempt = 0; attempt < 2; attempt++) {
            BotLink link = pick();
            try {
                return link.open(r);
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

    /**
     * A channel for {@code r} that the pool keeps open: when its link is lost it is opened again on another link, which
     * the server answers by reattaching the held player, and {@code listener} is handed the new channel. It stays
     * closed after a server close, a {@link Channel.End#TAKEN_OVER} or a refused reopen.
     */
    public Managed openManaged(BotLink.OpenRequest r, Managed.Listener listener) throws IOException {
        Managed m = new Managed(this, r, listener);
        m.attach(open(r));
        return m;
    }

    private BotLink pick() throws IOException {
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
                return connect();
            }
            throw new IOException("every link to " + uri + " is full: " + maxLinks + " links of "
                    + links.getFirst().welcome().maxChannels() + " channels");
        }
    }

    /** A new link, after the backoff; under the lock. */
    private BotLink connect() throws IOException {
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
            BotLink l = BotLink.connect(uri, options);
            failures = 0;
            nextConnectNanos = 0;
            links.add(l);
            return l;
        } catch (IOException e) {
            failures++;
            long backoff = Math.min(8_000, 250L << Math.min(5, failures - 1));
            nextConnectNanos = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(backoff);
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

    /** A channel kept open across lost links ({@link #openManaged}). */
    public static final class Managed {

        /** What a managed channel tells its owner, on the pool's threads. */
        public interface Listener {
            /** A reopen reattached: the server sends the full login state on {@code c}, as to a fresh login. */
            void reattached(Channel c);

            /** It will not be reopened: {@code why} ended it, or {@code error} refused the reopen. */
            void ended(Channel.End why, @Nullable IOException error);
        }

        private final LinkPool pool;
        private final BotLink.OpenRequest request;
        private final Listener listener;
        private volatile @Nullable Channel current;
        private volatile boolean stopped;

        Managed(LinkPool pool, BotLink.OpenRequest request, Listener listener) {
            this.pool = pool;
            this.request = request;
            this.listener = listener;
        }

        public @Nullable Channel current() {
            return current;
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

        private void reopen() {
            long hold = 15_000;
            long deadline = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(hold * 4);
            long backoff = 250;
            IOException last = null;
            while (!stopped && !pool.closed && System.nanoTime() < deadline) {
                try {
                    Channel c = pool.open(request);
                    attach(c);
                    listener.reattached(c);
                    return;
                } catch (BotLink.OpenRefused e) {
                    // An already-logged-in answer while the old player departs: it may log in shortly.
                    if (e.status() != BotLink.Status.REFUSED || e.code() != 4) {
                        listener.ended(Channel.End.LINK_LOST, e);
                        return;
                    }
                    last = e;
                } catch (IOException e) {
                    last = e;
                }
                try {
                    Thread.sleep(backoff);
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
