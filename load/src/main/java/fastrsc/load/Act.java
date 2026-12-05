package fastrsc.load;

import java.io.IOException;
import java.util.SplittableRandom;

/**
 * A client's activity: a small state machine run once a tick on what its view holds. Each sends at most a packet or
 * two a tick, as a player clicking would: gathering at a site and banking or dropping what it gathered, fighting a
 * camp's NPCs (eating, looting, burying), pickpocketing or stealing from stalls, talking through dialogue menus, trading
 * with its partner, walking between towns, or standing about a town. Routes are the atlas's, shared; nothing plans per
 * client. A player that dies, or loses its route, stands about where it is from then on.
 */
abstract class Act {

    static final String[] LINES = {"hello", "selling lobsters", "anyone for a duel", "buying iron ore", "lol", "where is the bank",
        "nice weather", "level up!", "trade me", "brb", "gf", "how do i get to varrock", "free stuff at the bank", "ty"};

    final Client c;
    final View v;
    final SplittableRandom r;
    final Atlas.Site site;
    int cooldown;

    Act(Client c) {
        this.c = c;
        this.v = c.view;
        this.r = c.random;
        this.site = c.plan.site();
    }

    static Act of(Client c) {
        return switch (c.plan.activity()) {
            case MINE, CHOP, FISH -> new Gather(c);
            case FIGHT -> new Fight(c);
            case PICKPOCKET, STALL -> new Thieve(c);
            case TALK -> new Talk(c);
            case TRADE -> new Trade(c);
            case WANDER -> new Wander(c);
            case IDLE -> new Idle(c, c.plan.site().start(), 6);
        };
    }

    /** Once a tick. */
    final void tick() throws IOException {
        if (v.dead) {
            v.dead = false;
            c.pop.did("death");
            lost();
            return;
        }
        if (cooldown > 0) {
            cooldown--;
        }
        if (moveAsked && !v.fighting() && !v.bankOpen && v.tradeWith < 0) {
            // A step aside and back, as a player told to move does: the idle timer counts from the last step
            // (GameStateUpdater.java:101-139), and a player still unmoved a minute after the warning is logged out.
            moveAsked = false;
            send(Wire.WALK, Wire.walkTo(v.x + r.nextInt(-1, 2), v.y + (r.nextBoolean() ? 1 : -1)));
            c.pop.did("moved when told");
            return;
        }
        act();
    }

    private boolean moveAsked;

    /** The idle warning, which every activity answers the same way. */
    final void heard(String m) {
        if (m.endsWith("Please move to a new area")) {
            moveAsked = true;
        }
        message(m);
    }

    abstract void act() throws IOException;

    /** Run inside another activity: its own cooldown, then its act. */
    final void nested() throws IOException {
        if (cooldown > 0) {
            cooldown--;
        }
        act();
    }

    /** A server message, as it arrives. */
    void message(String m) {}

    /** What the client is doing, for the sampled messages. */
    String label() {
        return c.plan.activity().name().toLowerCase();
    }

    /** From now on the client stands about where it is. */
    void lost() {
        if (!(c.act() instanceof Idle)) {
            c.replace(new Idle(c, Grid.pack(v.x, v.y), 6));
        }
    }

    final void send(int opcode, byte[] payload) throws IOException {
        c.send(opcode, payload);
    }

    final int here() {
        return Grid.pack(v.x, v.y);
    }

    // ---- walking a route ----

    private int[] route;
    private int legEnd = -1;
    private int lastTile = -1;
    private int still;
    private int resends;

    final void follow(int[] waypoints) {
        route = waypoints;
        legEnd = -1;
        still = 0;
        resends = 0;
    }

    /** One tick along the route: true once at its end (or lost on the way). */
    final boolean walk() throws IOException {
        if (route == null) {
            return true;
        }
        int here = here();
        int end = route[route.length - 1];
        if (Grid.chebyshev(here, end) <= 1) {
            route = null;
            return true;
        }
        if (here == lastTile) {
            still++;
        } else {
            still = 0;
            lastTile = here;
        }
        boolean legDone = legEnd >= 0 && Grid.chebyshev(here, route[legEnd]) <= 1;
        if (legEnd >= 0 && !legDone && still < 5) {
            return false;
        }
        if (still >= 5 && ++resends > 6) {
            c.pop.did("route lost");
            route = null;
            lost();
            return true;
        }
        int nearest = 0;
        for (int i = 0; i < route.length; i++) {
            if (Grid.chebyshev(here, route[i]) <= Grid.chebyshev(here, route[nearest])) {
                nearest = i;
            }
        }
        int from = Math.min(nearest + 1, route.length - 1);
        int steps = Grid.chebyshev(here, route[from]);
        int to = from + 1;
        while (to < route.length && steps + Grid.chebyshev(route[to - 1], route[to]) <= Grid.MAX_LEG
                && Grid.chebyshev(route[from], route[to]) <= 120) {
            steps += Grid.chebyshev(route[to - 1], route[to]);
            to++;
        }
        send(Wire.WALK, Wire.walk(route, from, to));
        c.pop.did("walk leg");
        legEnd = to - 1;
        still = 0;
        return false;
    }

    final boolean routing() {
        return route != null;
    }

    // ---- what is in view ----

    /** The nearest NPC in view of an id the test accepts, not fighting, within {@code range}; -1 for none. */
    final int nearestNpc(java.util.function.IntPredicate id, int range) {
        int best = -1;
        int bestD = Integer.MAX_VALUE;
        for (int i = 0; i < v.npcCount; i++) {
            if (!id.test(v.npcId[i]) || v.npcSprite[i] >= 8) {
                continue;
            }
            int d = Math.max(Math.abs(v.npcX[i] - v.x), Math.abs(v.npcY[i] - v.y));
            if (d <= range && d < bestD) {
                best = i;
                bestD = d;
            }
        }
        return best;
    }

    /** The NPC in view of an id the test accepts nearest {@code tile}, within {@code range} of it; -1 for none. */
    final int nearestNpcTo(java.util.function.IntPredicate id, int tile, int range) {
        int best = -1;
        int bestD = Integer.MAX_VALUE;
        for (int i = 0; i < v.npcCount; i++) {
            if (!id.test(v.npcId[i])) {
                continue;
            }
            int d = Math.max(Math.abs(v.npcX[i] - Grid.x(tile)), Math.abs(v.npcY[i] - Grid.y(tile)));
            if (d <= range && d < bestD) {
                best = i;
                bestD = d;
            }
        }
        return best;
    }

    final boolean eatIfHurt() throws IOException {
        if (v.maxHits == 0 || v.hits * 2 >= v.maxHits) {
            return false;
        }
        for (int i = 0; i < v.invCount; i++) {
            if (Kit.FOOD.contains(v.invId[i])) {
                send(Wire.ITEM_COMMAND, Wire.itemCommand(i, 0));
                c.pop.did("eat");
                cooldown = 2;
                return true;
            }
        }
        return false;
    }

    /** Drops the first item that is not kept; false when none is left. */
    final boolean dropOne(java.util.function.IntPredicate keep) throws IOException {
        for (int i = v.invCount - 1; i >= 0; i--) {
            if (!v.invWielded[i] && !keep.test(v.invId[i])) {
                send(Wire.DROP, Wire.drop(i, v.invAmount[i], c.pop.rules.dropX()));
                c.pop.did("drop");
                return true;
            }
        }
        return false;
    }

    // ---- banking ----

    private int bankTries;
    private int bankWait;

    /**
     * One tick at the bank: the nearest banker asked (right-click "Bank" where the world has it, else a talk and its
     * menu's first option, "I'd like to access my bank account please"), then everything but the kept items deposited a
     * stack a tick, then the bank closed. True once done or given up.
     */
    final boolean bank(java.util.function.IntPredicate keep) throws IOException {
        if (v.bankOpen) {
            for (int i = 0; i < v.invCount; i++) {
                if (!v.invWielded[i] && !keep.test(v.invId[i])) {
                    if (c.pop.rules.customBanks() && r.nextInt(3) == 0) {
                        send(Wire.BANK_DEPOSIT_ALL, new byte[0]);
                    } else {
                        send(Wire.BANK_DEPOSIT, Wire.deposit(v.invId[i], v.amountOf(v.invId[i]), false));
                    }
                    c.pop.did("deposit");
                    return false;
                }
            }
            send(Wire.BANK_CLOSE, new byte[0]);
            v.bankOpen = false;
            bankTries = 0;
            c.pop.did("banked");
            return true;
        }
        if (v.menuOptions > 0) {
            send(Wire.MENU_REPLY, new byte[] {0});
            c.pop.did("bank menu");
            v.menuOptions = 0;
            bankWait = 8;
            return false;
        }
        if (bankWait > 0) {
            bankWait--;
            return false;
        }
        if (++bankTries > 30) {
            bankTries = 0;
            c.pop.did("bank given up");
            return true;
        }
        int b = nearestNpcTo(c.pop.rules.atlas().bankers::contains, here(), 12);
        if (b < 0) {
            send(Wire.WALK, Wire.walkTo(Grid.x(site.bankTile()), Grid.y(site.bankTile())));
            c.pop.did("bank walk");
            bankWait = 4;
            return false;
        }
        // A talk reaches a banker only from next to it (WalkToMobAction's radius 1); bankers roam their room, so a
        // player waits for one to come near and steps up to it, as a player at a bank does.
        int bx = v.npcX[b];
        int by = v.npcY[b];
        int sx = Grid.x(site.bankTile());
        int sy = Grid.y(site.bankTile());
        if (Math.max(Math.abs(bx - v.x), Math.abs(by - v.y)) > 1) {
            if (Math.abs(by - sy) == 1 && Math.abs(bx - sx) <= 8) {
                send(Wire.WALK, Wire.walkTo(bx, sy));
                bankWait = 2;
            } else if (Math.abs(bx - sx) == 1 && Math.abs(by - sy) <= 8) {
                send(Wire.WALK, Wire.walkTo(sx, by));
                bankWait = 2;
            } else {
                bankWait = 1;
            }
            return false;
        }
        int command = c.pop.rules.bankerCommand();
        if (c.pop.rules.rightClickBank() && command > 0) {
            send(command == 1 ? Wire.NPC_COMMAND1 : Wire.NPC_COMMAND2, Wire.shortPayload(v.npcIndex[b]));
        } else {
            send(Wire.TALK, Wire.shortPayload(v.npcIndex[b]));
        }
        c.pop.did("bank ask");
        bankWait = 8;
        return false;
    }

    // ---- the activities ----

    /** Mining, woodcutting or fishing at a site: work its targets, bank (or drop) a full inventory, go back. */
    static final class Gather extends Act {
        private enum State { WORK, TO_BANK, BANK, BACK, DROP }

        @Override
        String label() {
            return super.label() + "." + state.name().toLowerCase();
        }

        private State state = State.WORK;
        private final int level;
        private final boolean batching;
        private int lastChanges;
        private int sinceClick = 100;
        private int sinceProgress;
        private int patience;
        private boolean tired;

        Gather(Client c) {
            super(c);
            String skill = switch (c.plan.activity()) {
                case MINE -> "Mining";
                case CHOP -> "Woodcutting";
                default -> "Fishing";
            };
            this.level = c.level(skill);
            this.batching = c.pop.rules.batching();
        }

        @Override
        void message(String m) {
            if (m.contains("too tired")) {
                tired = true;
            }
            if (m.startsWith("There is currently no") || m.contains("no ore") || m.contains("You need") || m.contains("has fallen")) {
                sinceClick = 100;
            }
        }

        @Override
        void act() throws IOException {
            switch (state) {
                case WORK -> work();
                case TO_BANK -> {
                    if (walk()) {
                        state = State.BANK;
                    }
                }
                case BANK -> {
                    if (bank(Kit.TOOLS::contains)) {
                        follow(site.fromBank());
                        state = State.BACK;
                    }
                }
                case BACK -> {
                    if (walk()) {
                        state = State.WORK;
                    }
                }
                case DROP -> {
                    if (!dropOne(Kit.TOOLS::contains)) {
                        state = State.WORK;
                    }
                }
            }
        }

        private void work() throws IOException {
            if (v.full()) {
                if (site.toBank() != null && r.nextInt(4) != 0) {
                    follow(site.toBank());
                    state = State.TO_BANK;
                } else {
                    state = State.DROP;
                }
                return;
            }
            if (tired) {
                tired = false;
                c.pop.did("tired");
            }
            if (v.invChanges != lastChanges) {
                lastChanges = v.invChanges;
                sinceProgress = 0;
                c.pop.did("gathered");
            } else {
                sinceProgress++;
            }
            sinceClick++;
            if (v.fighting()) {
                return;
            }
            boolean again = batching ? sinceProgress >= 12 && sinceClick >= 12 : sinceClick >= patience || sinceProgress == 0 && sinceClick >= 2;
            if (!again) {
                return;
            }
            Atlas.Target t = pick();
            if (t == null) {
                return;
            }
            send(t.command() == 2 ? Wire.OBJECT_COMMAND2 : Wire.OBJECT_COMMAND1, Wire.tile(Grid.x(t.tile()), Grid.y(t.tile())));
            c.pop.did("click " + c.plan.activity().name().toLowerCase());
            sinceClick = 0;
            patience = 5 + r.nextInt(4);
        }

        /** A target within reach of the level, nearer ones likelier. */
        private Atlas.Target pick() {
            var ts = site.targets();
            Atlas.Target best = null;
            int bestScore = Integer.MAX_VALUE;
            for (int k = 0; k < 4; k++) {
                Atlas.Target t = ts.get(r.nextInt(ts.size()));
                if (t.level() > level) {
                    continue;
                }
                int score = Grid.chebyshev(here(), t.tile()) + r.nextInt(6);
                if (score < bestScore) {
                    best = t;
                    bestScore = score;
                }
            }
            return best;
        }
    }

    /** Fighting a camp's NPCs: attack one not already fighting, eat when hurt, take bones and coins, bury the bones. */
    static final class Fight extends Act {
        private final java.util.Set<Integer> ids = new java.util.HashSet<>();

        Fight(Client c) {
            super(c);
            for (Atlas.Target t : site.targets()) {
                ids.add(t.id());
            }
        }

        @Override
        void act() throws IOException {
            if (eatIfHurt()) {
                return;
            }
            if (v.fighting() || cooldown > 0) {
                return;
            }
            for (int i = 0; i < v.itemCount; i++) {
                int id = v.itemId[i];
                if ((id == Kit.BONES || id == Kit.BIG_BONES || id == Kit.COINS) && !v.full()
                        && Math.max(Math.abs(v.itemX[i] - v.x), Math.abs(v.itemY[i] - v.y)) <= 3) {
                    send(Wire.TAKE, Wire.take(v.itemX[i], v.itemY[i], id));
                    c.pop.did("take");
                    cooldown = 3;
                    return;
                }
            }
            int bones = v.slotOf(Kit.BONES) >= 0 ? v.slotOf(Kit.BONES) : v.slotOf(Kit.BIG_BONES);
            if (bones >= 0) {
                send(Wire.ITEM_COMMAND, Wire.itemCommand(bones, 0));
                c.pop.did("bury");
                cooldown = 2;
                return;
            }
            if (v.full()) {
                dropOne(id -> Kit.FOOD.contains(id) || id == Kit.COINS);
                cooldown = 1;
                return;
            }
            int n = nearestNpc(ids::contains, 10);
            if (n >= 0) {
                send(Wire.ATTACK_NPC, Wire.shortPayload(v.npcIndex[n]));
                c.pop.did("attack");
                cooldown = 6 + r.nextInt(5);
            } else if (Grid.chebyshev(here(), site.start()) > 6) {
                send(Wire.WALK, Wire.walkTo(Grid.x(site.start()), Grid.y(site.start())));
                cooldown = 6;
            } else {
                cooldown = 3;
            }
        }
    }

    /** Pickpocketing a site's marks, or stealing from its stalls; eating when hurt, dropping loot once full. */
    static final class Thieve extends Act {
        private final int level;

        Thieve(Client c) {
            super(c);
            this.level = c.level("Thieving");
        }

        @Override
        void act() throws IOException {
            if (eatIfHurt() || v.fighting() || cooldown > 0) {
                return;
            }
            if (v.full()) {
                dropOne(id -> Kit.FOOD.contains(id) && id != Kit.CAKE || id == Kit.COINS || Kit.TOOLS.contains(id));
                cooldown = 1;
                return;
            }
            if (c.plan.activity() == Mix.Activity.STALL) {
                Atlas.Target t = site.targets().get(r.nextInt(site.targets().size()));
                send(t.command() == 2 ? Wire.OBJECT_COMMAND2 : Wire.OBJECT_COMMAND1, Wire.tile(Grid.x(t.tile()), Grid.y(t.tile())));
                c.pop.did("steal");
                cooldown = 4 + r.nextInt(4);
                return;
            }
            Atlas.Target mark = null;
            int n = -1;
            for (Atlas.Target t : site.targets()) {
                if (t.level() <= level) {
                    int at = nearestNpc(id -> id == t.id(), 10);
                    if (at >= 0) {
                        mark = t;
                        n = at;
                        break;
                    }
                }
            }
            if (n >= 0) {
                send(mark.command() == 2 ? Wire.NPC_COMMAND2 : Wire.NPC_COMMAND1, Wire.shortPayload(v.npcIndex[n]));
                c.pop.did("pickpocket");
                cooldown = 3 + r.nextInt(4);
            } else if (Grid.chebyshev(here(), site.start()) > 6) {
                send(Wire.WALK, Wire.walkTo(Grid.x(site.start()), Grid.y(site.start())));
                cooldown = 6;
            } else {
                cooldown = 4;
            }
        }
    }

    /** Talking to the site's NPCs: a talk, each menu answered at random after a pause, then a while before the next. */
    static final class Talk extends Act {
        private final java.util.Set<Integer> ids = new java.util.HashSet<>();
        private int menuDelay = -1;
        private int shopTicks;

        Talk(Client c) {
            super(c);
            for (Atlas.Target t : site.targets()) {
                ids.add(t.id());
            }
        }

        @Override
        void act() throws IOException {
            if (v.menuOptions > 0) {
                if (menuDelay < 0) {
                    menuDelay = 1 + r.nextInt(4);
                } else if (menuDelay-- == 0) {
                    send(Wire.MENU_REPLY, new byte[] {(byte) r.nextInt(v.menuOptions)});
                    c.pop.did("menu reply");
                    v.menuOptions = 0;
                    menuDelay = -1;
                }
                return;
            }
            if (v.bankOpen) {
                send(Wire.BANK_CLOSE, new byte[0]);
                v.bankOpen = false;
                return;
            }
            if (v.shopOpen) {
                if (++shopTicks > 4) {
                    send(Wire.SHOP_CLOSE, new byte[0]);
                    v.shopOpen = false;
                    shopTicks = 0;
                }
                return;
            }
            if (cooldown > 0) {
                return;
            }
            int n = nearestNpc(ids::contains, 12);
            if (n >= 0) {
                send(Wire.TALK, Wire.shortPayload(v.npcIndex[n]));
                c.pop.did("talk");
                cooldown = 15 + r.nextInt(40);
            } else {
                int x = Grid.x(site.start()) + r.nextInt(-5, 6);
                int y = Grid.y(site.start()) + r.nextInt(-5, 6);
                send(Wire.WALK, Wire.walkTo(x, y));
                cooldown = 8;
            }
        }
    }

    /**
     * Trading with its partner at their bank: the lower-numbered one asks every one to three minutes, the other answers
     * the request with its own; each offers a stack of coins and an item, accepts, and confirms. A trade that stalls is
     * declined.
     */
    static final class Trade extends Act {
        private final boolean leader;
        private boolean asked;
        private boolean offered;
        private boolean accepted;
        private boolean confirmed;
        private int inTrade;
        private final Idle idle;

        Trade(Client c) {
            super(c);
            this.leader = c.number < c.plan.partner();
            // A trade needs the two within four tiles (PlayerTradeHandler.java:107-110).
            this.idle = new Idle(c, site.start(), 1);
            this.cooldown = 20 + r.nextInt(100);
        }

        /** A trade request comes as a message of type 6 from the asker, with no text (PlayerTradeHandler.java:175-179). */
        @Override
        void message(String m) {
            if (v.messageType == 6 && m.isEmpty()) {
                asked = true;
            }
        }

        @Override
        void act() throws IOException {
            if (v.tradeWith >= 0) {
                inTrade++;
                if (!offered) {
                    int item = -1;
                    for (int i = 0; i < v.invCount; i++) {
                        if (!v.invWielded[i] && v.invId[i] != Kit.COINS) {
                            item = i;
                            break;
                        }
                    }
                    int coins = Math.min(v.amountOf(Kit.COINS), 10 + r.nextInt(500));
                    int[] ids = new int[2];
                    int[] amounts = new int[2];
                    int k = 0;
                    if (coins > 0) {
                        ids[k] = Kit.COINS;
                        amounts[k++] = coins;
                    }
                    if (item >= 0) {
                        ids[k] = v.invId[item];
                        amounts[k++] = 1;
                    }
                    send(Wire.TRADE_OFFER, Wire.offer(ids, amounts, k));
                    offered = true;
                    return;
                }
                if (v.tradeConfirm && !confirmed) {
                    send(Wire.TRADE_CONFIRM, new byte[0]);
                    confirmed = true;
                } else if (!accepted && inTrade > 3 && v.tradeOffered) {
                    send(Wire.TRADE_ACCEPT, new byte[0]);
                    accepted = true;
                } else if (inTrade > 40) {
                    send(Wire.TRADE_DECLINE, new byte[0]);
                    c.pop.did("trade declined");
                    inTrade = 0;
                }
                return;
            }
            if (inTrade > 0) {
                c.pop.did(confirmed ? "trade done" : "trade closed");
                inTrade = 0;
                cooldown = leader ? 90 + r.nextInt(200) : 0;
            }
            offered = false;
            accepted = false;
            confirmed = false;
            Client partner = c.pop.client(c.plan.partner());
            int index = partner == null ? -1 : partner.serverIndex;
            if (asked && index >= 0) {
                asked = false;
                send(Wire.TRADE_REQUEST, Wire.shortPayload(index));
                return;
            }
            if (leader && cooldown == 0 && index >= 0) {
                send(Wire.TRADE_REQUEST, Wire.shortPayload(index));
                c.pop.did("trade request");
                cooldown = 30;
                return;
            }
            idle.nested();
        }
    }

    /** Walking from town to town by the atlas's routes, a minute or so in each. */
    static final class Wander extends Act {
        private int town;
        private boolean going;
        private final Idle idle;
        private int stay;

        Wander(Client c) {
            super(c);
            this.town = c.pop.rules.atlas().towns.indexOf(site);
            this.idle = new Idle(c, site.start(), 6);
            this.stay = 20 + r.nextInt(80);
        }

        @Override
        void act() throws IOException {
            if (going) {
                if (walk()) {
                    going = false;
                    stay = 30 + r.nextInt(100);
                    c.pop.did("arrived");
                }
                return;
            }
            if (stay-- > 0 || town < 0) {
                idle.nested();
                return;
            }
            var next = c.pop.rules.atlas().routes.get(town);
            if (next.isEmpty()) {
                stay = 1000;
                return;
            }
            Integer[] options = next.keySet().toArray(Integer[]::new);
            int to = options[r.nextInt(options.length)];
            follow(next.get(to));
            town = to;
            going = true;
        }
    }

    /** Standing about: a short walk near its tile every few seconds. */
    static final class Idle extends Act {
        private final int home;
        private final int radius;

        Idle(Client c, int home, int radius) {
            super(c);
            this.home = home;
            this.radius = radius;
            this.cooldown = r.nextInt(10);
        }

        @Override
        void act() throws IOException {
            if (v.menuOptions > 0) {
                send(Wire.MENU_REPLY, new byte[] {(byte) r.nextInt(v.menuOptions)});
                v.menuOptions = 0;
                return;
            }
            if (cooldown > 0) {
                return;
            }
            int x = Grid.x(home) + r.nextInt(-radius, radius + 1);
            int y = Grid.y(home) + r.nextInt(-radius, radius + 1);
            send(Wire.WALK, Wire.walkTo(x, y));
            cooldown = 5 + r.nextInt(8);
        }
    }
}
