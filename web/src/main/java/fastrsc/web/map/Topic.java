package fastrsc.web.map;

import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;

/**
 * A topic a page subscribes to over its socket ({@link PageSocket}): it authorises each subscription as it opens, and
 * again when the socket's session changes scope.
 */
public interface Topic {

    /**
     * Opens a subscription for {@code viewer} with {@code args}, which sends through {@code out}; throws {@link Refused}
     * when the viewer may not have it or the args name nothing. It may also be refused later, through {@link SubOut#end}.
     * Called on the socket's thread: a topic whose authorising blocks does it on a thread of its own.
     */
    Sub open(Viewer viewer, JsonNode args, SubOut out) throws Refused;

    /** Whether its subscriptions are sent binary frames, which carry no tag: a socket holds one such at most. */
    default boolean binary() {
        return false;
    }

    /** One subscription. */
    interface Sub extends AutoCloseable {

        /** A {@code msg} op's payload. */
        default void receive(JsonNode d) {}

        /**
         * The socket's session was answered in another scope: the subscription goes on in it, or ends through its
         * {@link SubOut#end} (a {@code 403} for one the viewer may no longer have, a {@code 503} for one the page is to
         * open again).
         */
        void rescope(Viewer viewer);

        @Override
        void close();
    }

    /** A subscription refused, with an HTTP status: {@code 400} bad args, {@code 403} not allowed, {@code 404} none. */
    final class Refused extends Exception {
        private final int code;

        public Refused(int code, String message) {
            super(message, null, false, false);
            this.code = code;
        }

        public int code() {
            return code;
        }
    }

    /**
     * Who a socket is served as: its login, null for the public's view, with the token of its session; the address its
     * caps are counted by, and the one the website records.
     */
    record Viewer(StaffLogins.@Nullable Login login, @Nullable String token, String peer, String recorded) {

        public boolean staff() {
            return login != null && login.staff();
        }
    }
}
