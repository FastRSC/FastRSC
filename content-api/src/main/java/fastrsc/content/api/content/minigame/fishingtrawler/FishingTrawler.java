package fastrsc.content.api.content.minigame.fishingtrawler;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.event.DelayedEvent;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.update.ChatMessage;
import fastrsc.content.api.model.world.Area;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.net.rsc.ActionSender;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;

/**
 * Upstream's {@code FishingTrawler} (com/openrsc/server/content/minigame/fishingtrawler/FishingTrawler.java): one
 * boat's game, a world event every tick. Every draw is on the boat's own stream, {@code fishing-trawler} owned by the
 * boat's id, whoever bails or whichever tick runs it (reference FishingTrawler.java, {@code scope}; rng-streams §5).
 */
public class FishingTrawler extends DelayedEvent {

    public static final Point SPAWN_LAND = new Point(538, 703);
    public static final int MAX_PLAYERS = 10;
    private static final int SHIP_WATER_LIMIT_SECOND_BOAT = 500;
    private static final int SHIP_WATER_LIMIT_SINK = 1000;

    private static final Point SPAWN_EAST_FAIL = new Point(254, 759);
    private static final Point SPAWN_WEST_FAIL = new Point(302, 759);

    private final int LEAK1 = 1077;
    private final int LEAK2 = 1071;

    private final int BASE_TICK = 640;

    private Area shipArea;
    private Point spawnLocation;
    private Area shipAreaWater;
    private Point shipAreaWaterSpawn;
    private TrawlerBoat boat;
    private Point spawnFail;

    private boolean netBroken = false;
    private int waterLevel;
    private int fishCaught = 0;
    private int timeTillReturn = 0;
    private int ticksTillNextLeak = 6;
    private volatile State currentStage = State.STANDBY;
    private int currentCleanTries;

    private GameObject[] leaks = new GameObject[14];
    private CopyOnWriteArrayList<Player> players = new CopyOnWriteArrayList<Player>();
    private CopyOnWriteArrayList<Player> unteledPlayers = new CopyOnWriteArrayList<Player>();
    private String[] murphys_messages_ship1 = new String[] {"That's the stuff, fill those holes",
        "it's a fierce sea today traveller", "check those nets"};
    private String[] murphys_messages_ship2 = new String[] {"we're going under", "we'll all end up in a watery grave",
        "check those nets"};

    private final List<World> subscribers = new ArrayList<>();

    /** FishingTrawler.java:67-89: a world event, its delay one tick. */
    public FishingTrawler(World world, TrawlerBoat selectedBoat) {
        super(world, null, world.getServer().getConfig().GAME_TICK, "Fishing Trawler Event");

        if (selectedBoat == TrawlerBoat.EAST) {
            shipArea = new Area(270, 278, 740, 744, "FishingTrawler: Fine");
            spawnLocation = new Point(272, 742);

            setShipAreaWater(new Area(245, 253, 727, 731, "FishingTrawler: Water"));
            shipAreaWaterSpawn = new Point(251, 729);
            spawnFail = SPAWN_EAST_FAIL;
        } else {
            shipArea = new Area(318, 326, 740, 744, "FishingTrawler: Fine");
            spawnLocation = new Point(320, 742);

            setShipAreaWater(new Area(293, 301, 727, 731, "FishingTrawler: Water"));
            shipAreaWaterSpawn = new Point(299, 729);
            spawnFail = SPAWN_WEST_FAIL;
        }
        currentCleanTries = 0;
        boat = selectedBoat;
    }

    public TrawlerBoat getBoat() {
        return boat;
    }

    /** FishingTrawler.java:94-98: fairness rule, if 4 minutes is remaining just play with current players. */
    public boolean isAvailable() {
        return this.currentStage == State.STANDBY || (this.currentStage == State.FIRST_SHIP
            && timeTillReturn >= 4 * (60 * 1000) / getWorld().getServer().getConfig().GAME_TICK && players.size() < MAX_PLAYERS);
    }

    /** FishingTrawler.java:100-102: the world, told when the game ends (World.java:977-983). */
    public boolean register(World subscriber) {
        return subscribers.add(subscriber);
    }

    private void unregisterAll() {
        subscribers.clear();
    }

    /** The boat's stream (reference FishingTrawler.java, {@code scope}). */
    private int random(int low, int high) {
        return low + getWorld().engine().streams.stream("fishing-trawler", boat.id()).nextInt(high - low + 1);
    }

    /**
     * FishingTrawler.java:108-257. Upstream's catch logs every exception and goes on (:253-256); a refusal of the
     * facade is rethrown, so it fails loudly.
     */
    @Override
    public void run() {
        try {
            if (this.currentStage == State.CLEANUP) {
                Iterator<Player> it = unteledPlayers.iterator();
                Player aPlayer;
                // attempt to teleport any players
                // who had not been able to get teleported from stage 2
                currentCleanTries++;
                while (it.hasNext()) {
                    aPlayer = it.next();
                    try {
                        aPlayer.setLocation(spawnFail, true);
                        unteledPlayers.remove(aPlayer);
                    } catch (RuntimeException e) {
                        refusal(e);
                    }
                }

                // safe to clean up
                // or maximum attempts to teleport remaining players exceeded
                // finalize
                if (unteledPlayers.size() == 0 || currentCleanTries > 5) {
                    unteledPlayers.clear();
                    resetGame();
                    stop();
                    for (World subscriber : subscribers) {
                        subscriber.update(FishingTrawler.this);
                    }
                    unregisterAll();
                }
                return;
            }
            if (this.currentStage == State.STANDBY) {
                //handled on add player
            } else {
                Iterator<Player> iter = players.iterator();
                Player pl;
                // sweep players to see if they are still there
                while (iter.hasNext()) {
                    pl = iter.next();
                    if (!pl.isLoggedIn() || pl.isRemoved()) {
                        try {
                            disconnectPlayer(pl, false);
                        } catch (RuntimeException e) {
                            refusal(e);
                        }
                    }
                }
                // players logged out or left
                if (players.size() == 0) {
                    resetGame();
                } else if (currentStage == State.FIRST_SHIP) {
                    if (getWaterLevel() >= SHIP_WATER_LIMIT_SECOND_BOAT) {
                        for (Player player : players) {
                            player.message("the boats full of water");
                            player.message("it's sinking!");
                            // this may fail, unknown why, if it does attempt to teleport players
                            // in the other stage
                            try {
                                player.setLocation(shipAreaWaterSpawn, true);
                            } catch (RuntimeException e) {
                                refusal(e);
                                unteledPlayers.add(player);
                            }
                        }
                        for (int i = 0; i < leaks.length; i++) {
                            if (leaks[i] != null) {
                                getWorld().unregisterGameObject(leaks[i]);
                                leaks[i] = null;
                            }
                        }
                        currentStage = State.SECOND_SHIP;
                    }
                } else if (currentStage == State.SECOND_SHIP) {
                    Iterator<Player> it = unteledPlayers.iterator();
                    Player aPlayer;
                    // attempt to teleport any players
                    // who had not been able to get teleported from stage 1
                    while (it.hasNext()) {
                        aPlayer = it.next();
                        try {
                            aPlayer.setLocation(shipAreaWaterSpawn, true);
                            unteledPlayers.remove(aPlayer);
                        } catch (RuntimeException e) {
                            refusal(e);
                        }
                    }
                    if (getWaterLevel() >= SHIP_WATER_LIMIT_SINK) {
                        for (Player player : players) {
                            player.message("the boats gone under");
                            player.message("you're lost at sea!");
                            registerFailure(player);
                            // defensive code, in case this teleport fails
                            // attempt to teleport in the cleanup stage
                            try {
                                player.setLocation(spawnFail, true);
                            } catch (RuntimeException e) {
                                refusal(e);
                                unteledPlayers.add(player);
                            }
                            ActionSender.hideFishingTrawlerInterface(player);
                        }
                        resetGame();
                    }
                }
                cleanRemovedLeaks();
                if (ticksTillNextLeak-- <= 0) {
                    int minimumLeaks = 4;
                    int maximumLeaks = 5 + players.size();
                    if (players.size() == 2) {
                        minimumLeaks = 2;
                        maximumLeaks = 6;
                    } else if (players.size() == 1) {
                        minimumLeaks = 1;
                        maximumLeaks = 5;
                    }
                    int newLeakMax = random(minimumLeaks, maximumLeaks);
                    createLeaks(newLeakMax);
                    catchFish();
                    netBreak();
                    murphySpeak();

                    int minimumBreak = 5 - (players.size() / 2);
                    int maximumBreak = 10;
                    if (players.size() == 2) {
                        minimumBreak = 8;
                        maximumBreak = 15;
                    } else if (players.size() == 1) {
                        minimumBreak = 15;
                        maximumBreak = 24;
                    }

                    ticksTillNextLeak = random(minimumBreak, maximumBreak) * BASE_TICK / getWorld().getServer().getConfig().GAME_TICK;
                }
                setWaterLevel(getWaterLevel() + ((int) (getLeakCount())));
                updateInterfaces();
                if (timeTillReturn-- <= 0) {
                    endGame();
                }
            }
        } catch (Exception e) {
            refusal(e);
            getWorld().log("Fishing Trawler ERROR: " + e);
        }
    }

    /** A refusal of the port in the trawler's own catches: it stops the tick, or contained is caught as upstream's are. */
    private void refusal(Exception e) {
        if (e instanceof UnsupportedOperationException u) {
            getWorld().engine().notBuilt.contain(u, "the world", "the Fishing Trawler");
        }
    }

    /** FishingTrawler.java:259-264. */
    private void updateInterfaces() {
        int minutesLeft = timeTillReturn * getWorld().getServer().getConfig().GAME_TICK / (1000 * 60);
        for (Player player : players) {
            ActionSender.updateFishingTrawler(player, waterLevel, minutesLeft, fishCaught, isNetBroken());
        }
    }

    /** FishingTrawler.java:266-273. */
    private void cleanRemovedLeaks() {
        for (int leakIndex = 0; leakIndex < leaks.length; leakIndex++) {
            GameObject leak = leaks[leakIndex];
            if (leak != null && leak.isRemoved()) {
                leaks[leakIndex] = null;
            }
        }
    }

    /** FishingTrawler.java:275-279. */
    private void catchFish() {
        if (!isNetBroken() && random(0, 1) == 0) {
            fishCaught += random(0, players.size() + 3);
        }
    }

    /** FishingTrawler.java:281-290. */
    private void netBreak() {
        if (random(0, 100) >= 75) {
            setNetBroken(true);
            for (Player player : players) {
                ActionSender.sendBox(player,
                    "@red@ The trawler net is damaged% %you cannot catch any fish with a damaged net",
                    false);
            }
        }
    }

    /** FishingTrawler.java:292-307. */
    void murphySpeak() {
        Npc npc = null;
        String message = "";
        if (currentStage == State.FIRST_SHIP) {
            npc = getWorld().getNpc(NpcId.MURPHY_BOAT.id(), shipArea.getMinX(), shipArea.getMaxX(), shipArea.getMinY(),
                shipArea.getMaxY());
            message = murphys_messages_ship1[random(0, murphys_messages_ship1.length - 1)];
        } else if (currentStage == State.SECOND_SHIP) {
            npc = getWorld().getNpc(NpcId.MURPHY_BOAT.id(), getShipAreaWater().getMinX(), getShipAreaWater().getMaxX(),
                getShipAreaWater().getMinY(), getShipAreaWater().getMaxY());
            message = murphys_messages_ship2[random(0, murphys_messages_ship2.length - 1)];
        }
        if (npc != null) {
            npc.getUpdateFlags().setChatMessage(new ChatMessage(npc, message, null));
        }
    }

    /** FishingTrawler.java:309-333. */
    private void endGame() {
        if (players.size() == 0 || fishCaught == 0) {
            // no reward
        } else {
            // x2 since about half will be filled with junk
            int rewardForEach = 2 * fishCaught / players.size();
            for (Player player : players) {
                int successfulTrips = 1;
                if (player.getCache().hasKey("fishing_trawler_success")) {
                    successfulTrips += player.getCache().getInt("fishing_trawler_success");
                }
                ActionSender.sendBox(player,
                    "@yel@you have trawled a full net% %@yel@It's time to go back in and inspect the catch", false);
                player.message("murphy turns the boat towards shore");
                player.setLocation(SPAWN_LAND, true);
                player.getCache().set("fishing_trawler_reward", rewardForEach);
                player.getCache().set("fishing_trawler_success", successfulTrips);
                ActionSender.hideFishingTrawlerInterface(player);
            }
        }
        players.clear();
        resetGame();
        this.currentStage = State.CLEANUP;
    }

    /** FishingTrawler.java:335-339: the time in ms, then the world's ticks. */
    public void start() {
        timeTillReturn = random(5, 12) * 60 * 1000;
        timeTillReturn = timeTillReturn / getWorld().getServer().getConfig().GAME_TICK;
        currentStage = State.FIRST_SHIP;
    }

    /** FishingTrawler.java:341-354. */
    public void resetGame() {
        setFishCaught(0);
        setTimeTillReturn(-1);
        setWaterLevel(0);
        setNetBroken(false);

        for (int i = 0; i < leaks.length; i++) {
            if (leaks[i] != null) {
                getWorld().unregisterGameObject(leaks[i]);
                leaks[i] = null;
            }
        }
        players.clear();
    }

    public boolean isNetBroken() {
        return netBroken;
    }

    public void setNetBroken(boolean netBroken) {
        this.netBroken = netBroken;
    }

    public int getWaterLevel() {
        return waterLevel;
    }

    public void setWaterLevel(int waterLevel) {
        this.waterLevel = waterLevel;
    }

    public Area getShipArea() {
        return shipArea;
    }

    public void setShipArea(Area shipArea) {
        this.shipArea = shipArea;
    }

    /**
     * FishingTrawler.java:380-411: a tile drawn for each leak, two draws kept even when the tile is taken or the leaks are
     * full.
     */
    public void createLeaks(int count) {
        for (int i = 0; i < count; i++) {
            int x = -1;
            int y = -1;

            if (currentStage == State.FIRST_SHIP) {
                x = random(shipArea.getMinX() + 1, shipArea.getMaxX() - 1);
                y = (random(0, 1) == 0 ? spawnLocation.getY() - 1 : spawnLocation.getY() + 1);
            } else if (currentStage == State.SECOND_SHIP) {
                x = random(shipAreaWater.getMinX() + 1, shipAreaWater.getMaxX() - 1);
                y = (random(0, 1) == 0 ? shipAreaWaterSpawn.getY() - 1 : shipAreaWaterSpawn.getY() + 1);
            }
            int freeLeakIndex = getFreeLeakIndex();
            /* The ship is leaking hardcore. */
            if (freeLeakIndex == -1) {
                break;
            } else if (getWorld().getRegionManager().getRegion(x, y).getGameObject(new Point(x, y)) != null) {
                continue;
            }
            int southSide = currentStage == State.FIRST_SHIP ? spawnLocation.getY() - 1 : shipAreaWaterSpawn.getY() - 1;
            int northSide = currentStage == State.FIRST_SHIP ? spawnLocation.getY() + 1 : shipAreaWaterSpawn.getY() + 1;
            if (y == southSide) {
                GameObject newHoleNorth = new GameObject(getWorld(), new Point(x, y), LEAK1, 0, 0);
                getWorld().registerGameObject(newHoleNorth);
                leaks[getFreeLeakIndex()] = newHoleNorth;
            } else if (y == northSide) {
                GameObject newHoleSouth = new GameObject(getWorld(), new Point(x, y), LEAK1, 4, 0);
                getWorld().registerGameObject(newHoleSouth);
                leaks[getFreeLeakIndex()] = newHoleSouth;
            }
        }
    }

    public int getFreeLeakIndex() {
        for (int i = 0; i < leaks.length; i++) {
            if (leaks[i] == null) {
                return i;
            }
        }
        return -1;
    }

    public int getLeakCount() {
        int count = 0;
        for (int i = 0; i < leaks.length; i++) {
            if (leaks[i] != null) {
                count++;
            }
        }
        return count;
    }

    public int getFishCaught() {
        return fishCaught;
    }

    public void setFishCaught(int fishCaught) {
        this.fishCaught = fishCaught;
    }

    public int getTimeTillReturn() {
        return timeTillReturn;
    }

    public void setTimeTillReturn(int timeTillReturn) {
        this.timeTillReturn = timeTillReturn;
    }

    public State getStage() {
        return currentStage;
    }

    public List<Player> getPlayers() {
        return players;
    }

    /** FishingTrawler.java:456-465. */
    public void bailWater() {
        if (this.currentStage == State.FIRST_SHIP) {
            waterLevel -= random(1, 3);
        } else if (this.currentStage == State.SECOND_SHIP) {
            waterLevel -= random(2, 4);
        }
        if (waterLevel < 0) {
            waterLevel = 0;
        }
    }

    /** FishingTrawler.java:467-474. */
    public void addPlayer(Player player) {
        player.setLocation(spawnLocation, true);
        players.add(player);
        ActionSender.showFishingTrawlerInterface(player);
        if (this.currentStage == State.STANDBY) {
            start();
        }
    }

    /** FishingTrawler.java:476-483. */
    public void disconnectPlayer(Player player, boolean fromAction) {
        registerFailure(player);
        players.remove(player);
        player.setLocation(spawnFail, true);
        if (fromAction) {
            ActionSender.hideFishingTrawlerInterface(player);
        }
    }

    /**
     * FishingTrawler.java:485-492: quitting players (by talking to Murphy) always got the west fail spawn regardless of
     * chosen boat.
     */
    public void quitPlayer(Player player) {
        registerFailure(player);
        players.remove(player);
        player.setLocation(SPAWN_WEST_FAIL, true);
        ActionSender.hideFishingTrawlerInterface(player);
    }

    /** FishingTrawler.java:494-500. */
    public void registerFailure(Player player) {
        int failedTrips = 1;
        if (player.getCache().hasKey("fishing_trawler_failures")) {
            failedTrips += player.getCache().getInt("fishing_trawler_failures");
        }
        player.getCache().set("fishing_trawler_failures", failedTrips);
    }

    public Area getShipAreaWater() {
        return shipAreaWater;
    }

    public void setShipAreaWater(Area shipAreaWater) {
        this.shipAreaWater = shipAreaWater;
    }

    public enum TrawlerBoat {

        WEST(0), EAST(1);

        private int id;

        TrawlerBoat(int id) {
            this.id = id;
        }

        public int id() {
            return this.id;
        }
    }

    public enum State {
        CLEANUP(-1),
        STANDBY(0),
        FIRST_SHIP(1),
        SECOND_SHIP(2);

        private int id;

        State(int id) {
            this.id = id;
        }

        public int id() {
            return this.id;
        }
    }
}
