package fastrsc.harness.recording;

/** The digest categories of record/replay design §1.4; the ordinal is the mask bit. */
public enum Category {
    PLAYERS_POS("players.pos"),
    PLAYERS_STATS("players.stats"),
    PLAYERS_VITALS("players.vitals"),
    PLAYERS_INV("players.inv"),
    PLAYERS_WORN("players.worn"),
    PLAYERS_BANK("players.bank"),
    PLAYERS_PROGRESS("players.progress"),
    PLAYERS_CACHE("players.cache"),
    PLAYERS_INTERACTION("players.interaction"),
    NPCS("npcs"),
    GROUND("ground"),
    SCENERY("scenery"),
    PID("pid"),
    RNG("rng"),
    COUNTS("counts"),
    MARKET("market");

    public final String label;

    Category(String label) {
        this.label = label;
    }
}
