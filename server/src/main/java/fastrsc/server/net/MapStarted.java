package fastrsc.server.net;

/**
 * A session the map started for a character offline (docs/2026-11-24-world-map.md §7.8): a bot channel carried by the
 * map links that control it in place of a bot link, logged in as the custom client with the link's right for its
 * credential, the first control's link's address and WebSocket upgrade its own. What the world writes to it is dropped:
 * every controller reads the character's own stream (§7.5). Held while a control is on it; when the last ends it is a
 * bot link's channel lost, held to the activity time-out. A deliberate deviation (design §2, D-map-control).
 */
final class MapStarted implements BotChannel.Carrier {

    private final MapControls owner;
    private final BotTransport.World world;
    final long hash;
    private final String account;
    private final String host;
    private final Wire.Handshake upgrade;
    private final BotChannel channel;
    /** Written on the game thread once its login is answered with a success. */
    private boolean answered;
    private int code;

    MapStarted(MapControls owner, MapControl.Control first) {
        this.owner = owner;
        this.world = first.world;
        this.hash = first.hash;
        this.account = first.account;
        this.host = first.link.host;
        this.upgrade = first.link.handshake();
        this.channel = BotTransport.startMap(world, this, first.name, first.account);
    }

    /** Its channel; null when the world's client version is no custom client's, so nothing started. */
    BotChannel channel() {
        return channel;
    }

    boolean answered() {
        return answered;
    }

    /** Its login's success code. */
    int code() {
        return code;
    }

    /** Whether its connection is closing: its player leaving or gone. */
    boolean leaving() {
        return channel.closing() || channel.closed();
    }

    /** Held no more: a control attached again. */
    void resume() {
        var _ = channel.resume(this);
    }

    /** No control left on it: held as a lost link's channel is. */
    void detach() {
        channel.detach(this, false);
    }

    /** Its right gone and no control left on it: logged out as its own logout and a lost connection would. */
    void logOut() {
        world.hooks.logOut(channel);
    }

    @Override
    public void openSent() {}

    @Override
    public void openAnswered() {}

    @Override
    public void put(int id, BotChannel c) {}

    @Override
    public void forget(int id, BotChannel c) {}

    @Override
    public void closeChannel(int id, BotChannel c, int reason) {
        world.hooks.onGameThread(() -> owner.closed(this));
    }

    /** Never: a map's session is not of the hosted family. */
    @Override
    public void held(BotTransport.World w, int id) {}

    @Override
    public void opened(BotTransport.World w, int id, int status, int code, int retryAfterMs) {
        boolean ok = status == BotWire.OK;
        world.hooks.onGameThread(() -> {
            if (ok) {
                answered = true;
                this.code = code;
            }
            owner.opened(this, ok, code);
        });
    }

    /** Dropped: every controller reads the character's own stream. */
    @Override
    public void data(BotChannel c, int id, byte[] b, int off, int len) {}

    @Override
    public String label() {
        return "the map's session of " + account;
    }

    @Override
    public String host() {
        return host;
    }

    @Override
    public boolean tls() {
        return upgrade != null && upgrade.tls();
    }

    @Override
    public String client() {
        return MapControl.CLIENT;
    }

    @Override
    public boolean map() {
        return true;
    }

    @Override
    public Wire.Handshake upgrade() {
        return upgrade;
    }
}
