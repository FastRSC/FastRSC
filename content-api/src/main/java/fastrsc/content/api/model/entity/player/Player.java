package fastrsc.content.api.model.entity.player;

import fastrsc.content.api.ServerConfiguration;
import fastrsc.content.api.content.party.Party;
import fastrsc.content.api.model.Cache;
import fastrsc.content.api.model.MenuOptionListener;
import fastrsc.content.api.model.PlayerAppearance;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.Skills;
import fastrsc.content.api.model.container.CarriedItems;
import fastrsc.content.api.model.entity.update.UpdateFlags;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.net.rsc.ClientLimitations;
import fastrsc.content.api.util.rsc.MessageType;
import fastrsc.content.runtime.Detached;
import fastrsc.content.runtime.Script;
import fastrsc.server.CheckResult;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import java.util.ArrayList;
import java.util.List;
import fastrsc.content.api.constants.AppearanceId;
import fastrsc.content.api.content.clan.Clan;
import fastrsc.content.api.content.clan.ClanInvite;
import fastrsc.content.api.content.party.PartyInvite;
import fastrsc.content.api.model.container.Bank;
import fastrsc.content.api.model.entity.Entity;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.entity.UnregisterForcefulness;
import fastrsc.content.api.plugins.QuestInterface;
import fastrsc.content.api.util.UsernameChange;
import fastrsc.content.api.util.languages.PreferredLanguage;
import fastrsc.content.api.util.rsc.PrerenderedSleepword;
import java.util.Map;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.event.rsc.impl.projectile.FireCannonEvent;
import fastrsc.content.api.model.Shop;
import fastrsc.content.api.model.entity.npc.Npc;
import java.util.Optional;
import fastrsc.content.api.model.entity.GameObject;

/**
 * Upstream's {@code Player} (model/entity/player/Player.java), as ported content reaches it: a view over
 * the engine's player, made once per player object ({@link World#player}). What the engine has a field
 * for is read and written there; what only content uses (owned plugins, attributes) is kept here.
 */
public final class Player extends Mob implements fastrsc.server.player.Captcha.Queue {

    private final fastrsc.server.model.player.Player p;
    private final CarriedItems carriedItems;
    private final Skills skills;
    private final Cache cache;
    private final PlayerSettings settings;
    private final ClientLimitations clientLimitations;
    private final List<Script> ownedPlugins = new ArrayList<>();
    private Bank bank;

    public Player(World world, fastrsc.server.model.player.Player p) {
        super(world, p);
        this.p = p;
        this.carriedItems = new CarriedItems(this);
        this.skills = new Skills(this);
        this.cache = new Cache(p.cache);
        this.settings = new PlayerSettings(this);
        // LoginPacketHandler.java:508-535: the version's limits, then the packet's.
        this.clientLimitations = new ClientLimitations(p.profile.version());
        clientLimitations.apply(p.clientLimits);
    }

    /** The engine's player this views. */
    public fastrsc.server.model.player.Player engine() {
        return p;
    }

    public String getUsername() {
        return p.username;
    }

    public long getUsernameHash() {
        return p.usernameHash;
    }

    /** Player.java:2990-2993. */
    @Override
    public String toString() {
        return "[Player:" + getIndex() + ":" + getUsername() + " @ (" + getX() + ", " + getY() + ")]";
    }

    @Override
    public int getIndex() {
        return p.index;
    }

    @Override
    public Point getLocation() {
        return Point.location(p.x, p.y);
    }

    @Override
    public int getX() {
        return p.x;
    }

    @Override
    public int getY() {
        return p.y;
    }

    public CarriedItems getCarriedItems() {
        return carriedItems;
    }

    @Override
    public Skills getSkills() {
        return skills;
    }

    public Cache getCache() {
        return cache;
    }

    public PlayerSettings getSettings() {
        return settings;
    }

    public ClientLimitations getClientLimitations() {
        return clientLimitations;
    }

    /** Player.java:4008-4010. */
    public boolean isUsingCustomClient() {
        return p.profile.customClient();
    }

    public int getGroupID() {
        return p.groupId;
    }

    /** Player.java:1998-2000, Group.java:8-18. */
    public boolean isAdmin() {
        return p.groupId == 1 || p.groupId == 0;
    }

    /** Player.java:2002-2004. */
    public boolean isSuperMod() {
        return p.groupId == 2 || isAdmin();
    }

    /** Player.java:2006-2008. */
    public boolean isMod() {
        return p.groupId == 3 || isSuperMod();
    }

    /** Player.java:2010-2012. */
    public boolean isPlayerMod() {
        return p.groupId == 8 || isMod();
    }

    /** Player.java:2014-2016. */
    public boolean isDev() {
        return p.groupId == 5 || isAdmin();
    }

    /** Player.java:2018-2020. */
    public boolean isEvent() {
        return p.groupId == 7 || isMod() || isDev();
    }

    /** Player.java:2033-2035. */
    public boolean isDefaultUser() {
        return p.groupId == 10;
    }

    /** {@code Mob.inCombat} (Mob.java:1095-1097). */
    @Override
    public boolean inCombat() {
        return p.inCombat();
    }

    /**
     * Player.java:2982-2984, World.java:993-995: a player marked under attack. Only {@code Mob.startCombat}
     * marks one, and it releases the same player before it returns, whichever side the player is on
     * (Mob.java:732-796): a player attacker is marked, then released once the victim is known; a player
     * victim is released. The plugin's poll runs while the game thread waits for it, never inside
     * {@code startCombat}, so it never sees a mark.
     */
    public boolean checkUnderAttack() {
        return false;
    }

    /** Player.java:2986-2988: nothing is ever marked ({@link #checkUnderAttack}). */
    public void releaseUnderAttack() {}

    /** Player.java:2350-2354. */
    public void message(String string) {
        ActionSender.sendMessage(this, string);
    }

    /** Player.java:2356-2358. */
    public void playerServerMessage(MessageType type, String string) {
        ActionSender.sendPlayerServerMessage(this, type, string);
    }

    // ---- menus: the engine's, since any packet but a few cancels one (PayloadProcessorManager.java:174-188)

    public MenuOptionListener getMenuHandler() {
        return (MenuOptionListener) p.menuHandler;
    }

    /** Player.java:1340-1344: the old menu reset (and closed on the client) first. */
    public void setMenuHandler(MenuOptionListener menuHandler) {
        resetMenuHandler();
        menuHandler.setOwner(this);
        p.menuHandler = menuHandler;
    }

    public void resetMenuHandler() {
        resetMenuHandler(true);
    }

    /** Player.java:2663-2669. */
    public void resetMenuHandler(boolean hideMenu) {
        setOption(-1);
        p.menuHandler = null;
        if (hideMenu) {
            ActionSender.hideMenu(this);
        }
    }

    public int getOption() {
        return p.option;
    }

    /** Player.java:1382-1387: an option of -1 drops the menu handler, so a menu answered -1 is cancelled at the poll. */
    public void setOption(int option) {
        p.option = option;
        if (option == -1) {
            p.menuHandler = null;
        }
    }

    /** {@code Player.getMenu}: the older menu kind, which nothing ported opens. */
    public Object getMenu() {
        return null;
    }

    // ---- plugins

    public void addOwnedPlugin(Script s) {
        ownedPlugins.add(s);
    }

    public void removeOwnedPlugin(Script s) {
        ownedPlugins.remove(s);
    }

    public List<Script> getOwnedPlugins() {
        return ownedPlugins;
    }

    /** Player.java:858-870: interrupted, which only {@code ifinterrupted} reads, and the NPC let go. */
    public void interruptPlugins() {
        for (Script s : ownedPlugins) {
            s.getScriptContext().setInterrupted(true);
            if (s.getScriptContext().getInteractingNpc() != null) {
                s.getScriptContext().getInteractingNpc().setBusy(false);
            }
        }
    }

    // ---- the bank

    public Bank getBank() {
        if (bank == null) {
            bank = new Bank(this);
        }
        return bank;
    }

    public boolean accessingBank() {
        return p.accessingBank;
    }

    /** Player.java:2791-2793. */
    public void setAccessingBank(boolean b) {
        p.accessingBank = b;
    }

    /** Player.java:4028-4030. */
    public boolean getQolOptOut() {
        return getCache().hasKey("qol_optout");
    }

    /** Player.java:3228-3235: the setting where the world batches, else none. */
    public Boolean getBatchProgressBar() {
        if (getWorld().getServer().getConfig().BATCH_PROGRESSION) {
            if (getCache().hasKey("setting_batch_progressbar")) {
                return getCache().getBoolean("setting_batch_progressbar");
            }
            return true;
        }
        return false;
    }

    /** Player.java:480-482. */
    public int getIronMan() {
        return p.ironMan;
    }

    /** Player.java:534-545: one of the four Ironman modes, and the player's. */
    public boolean isIronMan(int mode) {
        return mode >= 1 && mode <= 4 && p.ironMan == mode;
    }

    // ---- the engine side

    public void send(Outbound packet) {
        p.send(packet);
    }

    /**
     * Player.java:1032-1038: every player of the username, one logged in again among them. Upstream defines no hashCode
     * (:1040-1045), so a hashed collection still finds a player only by its object, as LegendsQuestHolyWater's map does
     * (LegendsQuestHolyWater.java:21, :105).
     */
    @Override
    public boolean equals(Object o) {
        return o instanceof Player other && other.p.usernameHash == p.usernameHash;
    }

    /** Player.java:109. */
    public final int MAX_FATIGUE = 150000;

    /** Player.java:110. */
    public final String MEMBER_MESSAGE = "This feature is only available for members only";

    /**
     * Player.java:117: the command clicked, 0 or 1, which the engine's handlers set and read too; it is the
     * engine's at every entry to content and goes back at every exit ({@link #fromEngine}, {@link #toEngine}).
     */
    public int click = -1;

    /** Player.java:137: the engine's too, which sends it ({@link #fromEngine}, {@link #toEngine}). */
    public int preferredIcon = -1;

    /** Player.java:141: the chat handlers garble a speaker's chat with it on (ChatHandler.java:46-50), the engine's. */
    public boolean speakTongues = false;

    /** Upstream's public fields the engine shares, as the engine holds them, before content runs. */
    public void fromEngine() {
        click = p.click;
        speakTongues = p.speakTongues;
        preferredIcon = p.preferredIcon;
    }

    /** What content set of those fields, back to the engine once it has run. */
    public void toEngine() {
        p.click = click;
        p.speakTongues = speakTongues;
        if (p.preferredIcon != preferredIcon) {
            p.preferredIcon = preferredIcon;
            // The icon is in the player's presence on the other worlds (docs/backbone.md, Presence).
            getWorld().engine().socialsChanged.accept(p.usernameHash);
        }
    }

    /** Player.java:144-145: the word a moderator queued for this player's next sleep, and the moderator. */
    public PrerenderedSleepword queuedSleepword;

    public Player queuedSleepwordSender;

    @Override
    public fastrsc.server.player.Captcha.Prerendered queued() {
        return queuedSleepword == null ? null : queuedSleepword.engine;
    }

    @Override
    public void clearQueued() {
        queuedSleepword = null;
    }

    /** CaptchaGenerator.java:56-58, SleepHandler.java:66-68, :83-85: whatever it throws is dropped. */
    @Override
    public void tellQueuer(String line) {
        try {
            queuedSleepwordSender.message(line);
        } catch (Exception e) {
            // The moderator logged out.
        }
    }

    /** Player.java:1025-1027. */
    @Override
    public void tellQueuerQuest(String line) {
        try {
            queuedSleepwordSender.playerServerMessage(MessageType.QUEST, line);
        } catch (Exception e) {
            // The moderator logged out as well.
        }
    }


    /** Player.java:590-592. */
    public void setShowReceipts(boolean show) {
        getCache().store("show_receipts", show);
    }

    /** Player.java:594-596. */
    public boolean getShowReceipts() {
        return getCache().hasKey("show_receipts") ? getCache().getBoolean("show_receipts") : false;
    }

    /**
     * Player.java:649-651, the engine's tile, which the player-blocking test sets in modes 1 and 2
     * (PathValidation.java:637-640, Path.java:91-99) and a finished walk reads (WalkingQueue.java:36-55).
     */
    public void setLastTileClicked(Point lastTileClicked) {
        p.lastTileClicked = lastTileClicked == null ? -1 : fastrsc.world.map.WorldArea.pack(lastTileClicked.getX(), lastTileClicked.getY());
    }

    /** Player.java:740-761, the engine's ({@code Skulls.addSkull}). */
    public void addSkull(long timeLeft) {
        fastrsc.server.player.Skulls.addSkull(getWorld().engine(), p, timeLeft);
    }

    /**
     * Player.java:972-978: one request at a time, decided at the tick's logout phase as the engine's are; the reason is
     * only logged (UnregisterRequest.java:46), and kept by the login history, whose end it names by its words.
     */
    public void unregister(UnregisterForcefulness force, String reason) {
        p.unregister(fastrsc.server.model.player.Player.Force.valueOf(force.name()), end(reason), reason);
    }

    /** The login history's end a plugin's unregister reason names: a ban's or a kick's words, else none known. */
    private static fastrsc.server.persist.LoginHistory.End end(String reason) {
        String r = reason == null ? "" : reason.toLowerCase(java.util.Locale.ROOT);
        return r.contains("banned") ? fastrsc.server.persist.LoginHistory.End.BANNED
                : r.contains("kicked") ? fastrsc.server.persist.LoginHistory.End.KICKED : fastrsc.server.persist.LoginHistory.End.UNKNOWN;
    }

    /** Player.java:991-993 on the game clock, as the reference has it (reference Player.java:1002-1004). */
    public long getSessionPlay() {
        return getWorld().gameTime() - p.sessionStart;
    }

    /**
     * Player.java:1117-1171: nothing on a world with no level requirements to wield; on an equipment tab world
     * {@code checkEquipment2}; else each wielded inventory item whose requirements the max levels miss is told of and taken
     * off, with its sound.
     */
    public void checkEquipment() {
        ServerConfiguration config = getWorld().getServer().getConfig();
        if (config.NO_LEVEL_REQUIREMENT_WIELD) {
            return;
        }
        if (config.WANT_EQUIPMENT_TAB) {
            checkEquipment2();
            return;
        }
        // Taking an item off the inventory only clears its flag, so the slots stand as upstream's iterator walks them.
        for (fastrsc.content.api.model.container.Item item : getCarriedItems().getInventory().getItems()) {
            if (item.isWielded() && failsWieldLevels(item, fastrsc.content.api.constants.Skill.ATTACK.id())) {
                var _ = getCarriedItems().getEquipment().unequipItem(new fastrsc.content.api.model.struct.UnequipRequest(this, item,
                        fastrsc.content.api.model.struct.UnequipRequest.RequestType.FROM_INVENTORY, true));
            }
        }
    }

    /**
     * Player.java:1047-1115: each worn slot's item whose requirements the max levels miss is told of and taken off, to the
     * bank when the inventory has no room; one still worn is dropped by the drop trigger. Upstream passes the trigger a
     * null inventory slot (Player.java:1107-1111), which the default drop unboxes and throws on (Default.java:148-154),
     * so nothing is dropped and the item stays worn; here the slot is -1, which the drop of a worn item never reads
     * (DropObject.java:37-41, :60-77), a deliberate deviation (design §2, U167).
     */
    public void checkEquipment2() {
        for (int slot = 0; slot < fastrsc.content.api.model.container.Equipment.SLOT_COUNT; slot++) {
            fastrsc.content.api.model.container.Item item = getCarriedItems().getEquipment().get(slot);
            if (item == null || !failsWieldLevels(item, fastrsc.content.api.constants.Skill.AGILITY.id())) {
                continue;
            }
            fastrsc.content.api.model.struct.UnequipRequest request = new fastrsc.content.api.model.struct.UnequipRequest();
            request.item = item;
            request.sound = false;
            request.player = this;
            request.requestType = fastrsc.content.api.model.struct.UnequipRequest.RequestType.FROM_EQUIPMENT;
            request.equipmentSlot = fastrsc.content.api.model.container.Equipment.EquipmentSlot.get(slot);
            if (!getCarriedItems().getEquipment().unequipItem(request)) {
                request.requestType = fastrsc.content.api.model.struct.UnequipRequest.RequestType.FROM_BANK;
                // A bank that cannot take it leaves it worn, for the drop below (Player.java:1103-1111).
                var _ = getCarriedItems().getEquipment().unequipItem(request, false);
            }
            if (getCarriedItems().getEquipment().get(slot) != null) {
                getWorld().triggers().handle(fastrsc.server.action.Triggers.Trigger.DROP_OBJ, p, -1, item.engine(), false);
            }
        }
    }

    /**
     * The level half of each item's check (Player.java:1052-1092, :1129-1168), its messages as it goes: the item's own
     * requirement, then a spear's, a throwing knife's, the Staff of Iban's and a battlestaff's on {@code optionalSkill}
     * (agility on a tab world, attack otherwise); a poisoned dart, knife or spear passes unless the strict checks say not.
     */
    private boolean failsWieldLevels(fastrsc.content.api.model.container.Item item, int optionalSkill) {
        ServerConfiguration config = getWorld().getServer().getConfig();
        fastrsc.content.api.external.ItemDefinition def = item.getDef(getWorld());
        int requiredLevel = def.getRequiredLevel();
        int requiredSkillIndex = def.getRequiredSkillIndex();
        String itemLower = def.getName().toLowerCase();
        Integer optionalLevel = null;
        Integer optionalSkillIndex = null;
        boolean unWield = false;
        boolean bypass = !config.STRICT_CHECK_ALL
                && (itemLower.startsWith("poisoned")
                        && ((itemLower.endsWith("throwing dart") && !config.STRICT_PDART_CHECK)
                                || (itemLower.endsWith("throwing knife") && !config.STRICT_PKNIFE_CHECK)
                                || (itemLower.endsWith("spear") && !config.STRICT_PSPEAR_CHECK)));
        if (itemLower.endsWith("spear") || itemLower.endsWith("throwing knife")) {
            optionalLevel = requiredLevel <= 10 ? requiredLevel : requiredLevel + 5;
            optionalSkillIndex = optionalSkill;
        }
        if (item.getCatalogId() == fastrsc.content.api.constants.ItemId.STAFF_OF_IBAN.id()) {
            optionalLevel = requiredLevel;
            optionalSkillIndex = optionalSkill;
        }
        if (itemLower.contains("battlestaff")) {
            optionalLevel = requiredLevel;
            optionalSkillIndex = optionalSkill;
        }
        fastrsc.content.api.constants.Skills names = getWorld().getServer().getConstants().getSkills();
        if (getSkills().getMaxStat(requiredSkillIndex) < requiredLevel) {
            if (!bypass) {
                message("You are not a high enough level to use this item");
                message("You need to have a " + names.getSkillName(requiredSkillIndex) + " level of " + requiredLevel);
                unWield = true;
            }
        }
        if (optionalSkillIndex != null && getSkills().getMaxStat(optionalSkillIndex) < optionalLevel) {
            if (!bypass) {
                message("You are not a high enough level to use this item");
                message("You need to have a " + names.getSkillName(optionalSkillIndex) + " level of " + optionalLevel);
                unWield = true;
            }
        }
        return unWield;
    }

    /**
     * Player.java:1198-1200: the NPC kills by NPC id, a {@code HashMap} (:111), whose iteration order content's lists
     * follow (RegularPlayer.java:1148, :1164). A {@code HashMap} that is only put into iterates by its puts' order
     * alone (its bins in index order, a bin's keys as they were put, resizes and tree bins included), so one filled in
     * the engine's record of upstream's puts iterates as upstream's does.
     */
    public Map<Integer, Integer> getKillCache() {
        java.util.HashMap<Integer, Integer> cache = new java.util.HashMap<>();
        for (int id : p.killsPut) {
            cache.put(id, p.kills.get(id));
        }
        return cache;
    }

    /** Player.java:1227-1229. */
    public int getCombatStyle() {
        return p.combatStyle;
    }

    /** Player.java:1231-1234: the style, and the client told. */
    @Override
    public void setCombatStyle(int style) {
        p.combatStyle = style;
        p.send(new Outbound.CombatStyle(p.combatStyle));
    }

    /** Player.java:1236-1238: the client's address, which the engine records as the player joins (Player.java:440). */
    public String getCurrentIP() {
        if (p.loginIp == null) {
            throw new fastrsc.server.Unreachable("content reaches only players that have joined, whose address is set as they do (Player.java:440)");
        }
        return p.loginIp;
    }

    /** Player.java:1244-1246. */
    public long getCurrentLogin() {
        return p.currentLogin;
    }

    /** Player.java:1252-1255 on the wall clock, as the reference has it (reference Player.java:1263-1266). */
    public int getDaysSinceLastLogin() {
        long now = getWorld().wallTime() / 1000;
        return (int) ((now - p.lastLogin) / 86400);
    }

    /** Player.java:1278-1284: none where the world has no fatigue. */
    public int getFatigue() {
        return getConfig().WANT_FATIGUE ? p.fatigue : 0;
    }

    /** Player.java:1286-1293: the fatigue and its packet, or none on a world without fatigue. */
    public void setFatigue(int fatigue) {
        if (getWorld().getServer().getConfig().WANT_FATIGUE) {
            p.fatigue = fatigue;
            p.send(new Outbound.Fatigue(p.fatigue));
        } else {
            p.fatigue = 0;
        }
    }

    /** Player.java:1299-1301: the IP of the login before this one, as the store had it. */
    public String getLastIP() {
        return p.lastIp;
    }

    /** Player.java:1346-1349, on the wall clock as the reference has it (reference Player.java:1357-1360). */
    public int getMinutesMuteLeft() {
        long now = getWorld().wallTime();
        return (int) ((getMuteExpires() - now) / 60000);
    }

    /** Player.java:1351-1356: the user's mute's end, 0 for none. */
    public long getMuteExpires() {
        return fastrsc.server.player.Mutes.muteExpires(p);
    }

    /** Player.java:1358-1361. */
    public void setMuteExpires(long l) {
        p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, l).with(fastrsc.server.persist.CharacterStore.Flag.GLOBAL_MUTE, l);
    }

    /** The user's global mute's end, 0 for none, as {@code isGlobalMuted} reads it (Player.java:2131-2132). */
    public long getGlobalMuteExpires() {
        Long end = p.flags.globalMute();
        return end == null ? 0 : end;
    }

    /** Player.java:1363-1365. */
    public void setGlobalMuteExpires(long l) {
        p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.GLOBAL_MUTE, l);
    }

    /** Player.java:1367-1369. */
    public void setShadowMute(boolean n) {
        p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.SHADOW_MUTE, n);
    }

    /** Player.java:1371-1376. */
    public boolean isShadowMuted() {
        return fastrsc.server.player.Mutes.isShadowMuted(p);
    }

    /** Whether the user is hidden from the public world map ({@code ::mapoptout}). */
    public boolean isMapHidden() {
        return p.flags.mapHidden();
    }

    /** The user hidden from the public world map, or shown on it again. */
    public void setMapHidden(boolean hidden) {
        p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.MAP_HIDDEN, hidden);
    }

    /** Player.java:1393-1395. */
    public int getQuestPoints() {
        return p.questPoints;
    }

    /** Player.java:1397-1399. */
    public void setQuestPoints(int questPoints) {
        p.questPoints = questPoints;
    }

    /** Player.java:1940-1942. */
    public void incQuestPoints(int amount) {
        setQuestPoints(getQuestPoints() + amount);
    }

    /** Player.java:3729-3734. */
    public boolean isExperienceFrozen() {
        if (!getCache().hasKey("freezexp")) {
            return false;
        }
        return getCache().getBoolean("freezexp");
    }

    /** Player.java:1674-1684, the engine's ({@code Experience.awardQuest}). */
    public void incQuestExp(int i, int amount, boolean useFatigue) {
        getWorld().experience().awardQuest(p, i, amount, useFatigue);
    }

    /** Player.java:1412-1417. */
    public int getQuestStage(int id) {
        Integer stage = p.quests.get(id);
        return stage == null ? 0 : stage;
    }

    /** Player.java:1419-1424. */
    public int getQuestStage(QuestInterface q) {
        return getQuestStage(q.getQuestId());
    }

    /** Player.java:1489-1491. */
    public String getStaffName() {
        return Group.getStaffPrefix(getWorld(), getGroupID()) + getUsername();
    }

    /** Player.java:1594-1596: the account's former name as the login loaded it (PlayerService.java:171), "" for none. */
    public String getFormerName() {
        return p.formerName;
    }

    /** Player.java:1749-1751, the engine's port of {@code incExp} (Player.java:1753-1918). */
    public void incExp(int skill, int origSkillXP, boolean useFatigue) {
        getWorld().experience().award(p, skill, origSkillXP, useFatigue, false);
    }


    /** Player.java:1985-1988: the appearance goes out again with the new group's crown; the save keeps the group. */
    public void setGroupID(int id) {
        p.appearanceChanged = true;
        p.groupId = id;
        getWorld().engine().socialsChanged.accept(p.usernameHash);
    }






    /** Player.java:2022-2031: an owner, admin, super moderator or moderator. */
    public boolean hasElevatedPriveledges() {
        return p.groupId >= 0 && p.groupId <= 3;
    }


    /** Player.java:1203-1205: the engine's flag, which lets the appearance packet through. */
    public void setChangingAppearance(boolean b) {
        p.changingAppearance = b;
    }

    /** Player.java:947-951: only in combat. */
    @Override
    public void resetCombatEvent() {
        if (inCombat()) {
            super.resetCombatEvent();
        }
    }

    /** Player.java:2073-2075, the engine's (set at login, cleared by the save of a logout). */
    public boolean isLoggedIn() {
        return p.loggedIn;
    }

    /** Player.java:2095-2106 ({@code ::stayin}): for staff only, the engine's flag that {@code canLogout} reads, and the word. */
    public void toggleDenyAllLogoutRequests() {
        if (isMod() || isAdmin() || isDev() || isEvent()) {
            p.denyAllLogoutRequests = !p.denyAllLogoutRequests;
            if (p.denyAllLogoutRequests) {
                playerServerMessage(MessageType.QUEST, "All logout requests will now be @red@denied.");
            } else {
                playerServerMessage(MessageType.QUEST, "Logout requests will now be @gre@possible to fulfill.");
            }
            playerServerMessage(MessageType.QUEST, "Type @or2@::stayin@whi@ to toggle this.");
        }
    }

    /** Player.java:2108-2110. */
    public boolean getDenyAllLogoutRequests() {
        return p.denyAllLogoutRequests;
    }

    /** Player.java:2112-2114. */
    public boolean isMale() {
        return p.male;
    }

    /** Player.java:2120-2128, on the wall clock as the reference has it (reference Player.java:2131-2139). */
    public boolean isMuted() {
        final long muteExpires = getMuteExpires();
        if (muteExpires == 0) {
            return false;
        }
        if (muteExpires == -1) {
            return true;
        }
        return muteExpires - getWorld().wallTime() > 0;
    }

    /** Player.java:2130-2136, on the wall clock (reference Player.java:2141-2147). */
    public boolean isGlobalMuted() {
        final Long globalMute = p.flags.globalMute();
        return globalMute != null && (globalMute - getWorld().wallTime() > 0 || globalMute == -1);
    }

    /** Player.java:2158-2160. */
    public boolean isSkulled() {
        return p.skulled();
    }

    /** Player.java:2195-2328, the engine's death ({@code Death.killedBy}); {@code mob} null for a death with no opponent. */
    public void killedBy(Mob mob) {
        getWorld().handlers().combat().deaths.killed(p, mob == null ? null : mob.engineMob());
    }

    /** Player.java:2374-2376. */
    public void playSound(String sound) {
        ActionSender.sendSound(this, sound);
    }

    /** Player.java:2570-2577, the engine's ({@code Skulls.removeSkull}). */
    public void removeSkull() {
        fastrsc.server.player.Skulls.removeSkull(p);
    }

    /**
     * Player.java:2706-2716: none while one is queued, unless forced; the save on the login executor, the engine's. A
     * logout's save is the engine's own logout.
     */
    public void save(boolean logout, boolean force) {
        if (logout) {
            throw new fastrsc.server.Unreachable("content saves only outside a logout (Admins.java:456); a logout's save is the engine's");
        }
        if (p.saving && !force) {
            return;
        }
        p.saving = true;
        getWorld().engine().queueSave.accept(p);
    }

    /** Player.java:2770-2782: the quest's reward, its stage done, the stats, the live feed's row. */
    public void sendQuestComplete(Script script, int questId) {
        if (getConfig().WANT_OPENPK_POINTS) {
            return;
        }
        if (getQuestStage(questId) != -1) {
            getWorld().getQuest(questId).handleReward(script, this);
            updateQuestStage(questId, -1);
            ActionSender.sendStats(this);
            getWorld().engine().gameLog(fastrsc.server.persist.GameLogRow.Table.LIVE_FEEDS, p, null, getUsername(), "has completed the "
                    + getWorld().getQuest(questId).getQuestName() + " quest and now has " + getQuestPoints() + " quest points!");
        }
    }


    /** Player.java:2844-2849. */
    public void setQuestStage(int q, int stage) {
        if (getConfig().WANT_OPENPK_POINTS) {
            return;
        }
        p.setQuestStage(q, stage);
    }

    /** Player.java:2851-2857. */
    public void updateQuestStage(int q, int stage) {
        if (getConfig().WANT_OPENPK_POINTS) {
            return;
        }
        p.setQuestStage(q, stage);
        ActionSender.sendQuestInfo(this, q, stage);
    }

    /** Player.java:2859-2865. */
    public void updateQuestStage(QuestInterface q, int stage) {
        updateQuestStage(q.getQuestId(), stage);
    }

    /** Player.java:2906-2930, the engine's ({@code Sleep.startSleepEvent}). */
    public void startSleepEvent(boolean bed) {
        getWorld().engine().sleep.startSleepEvent(p, bed);
    }

    /** Player.java:3004-3006. */
    public void updateWornItems(AppearanceId appearanceId) {
        this.updateWornItems(appearanceId.getSuggestedWieldPosition(), appearanceId.id());
    }

    /** Player.java:3008-3010. */
    public void updateWornItems(int indexPosition, AppearanceId appearanceId) {
        this.updateWornItems(indexPosition, appearanceId.id());
    }

    /** Player.java:1210-1212. */
    public long getCastTimer() {
        return p.lastSpellCast;
    }

    /** Player.java:3075-3077. */
    public long getOpenPkPoints() {
        return p.openPkPoints;
    }

    /** Player.java:3079-3082: the points, and the client told ({@code sendPoints}, ActionSender.java:481-485). */
    public void setOpenPkPoints(long openPkPoints) {
        p.openPkPoints = openPkPoints;
        p.send(new Outbound.OpenPkPoints(p.openPkPoints));
    }

    /** Player.java:3102-3104. */
    public int getNpcKills() {
        return p.npcKills;
    }

    /** Player.java:3193-3198: the cache's {@code setting_block_global}, 1 without one. */
    public int getGlobalBlock() {
        if (getCache().hasKey("setting_block_global")) {
            return getCache().getInt("setting_block_global");
        }
        return 1;
    }

    private Social social;

    /** Player.java:3511-3513: one per player. */
    public Social getSocial() {
        if (social == null) {
            social = new Social(this);
        }
        return social;
    }

    /** Player.java:3519-3555: an admin's chosen icon, else the rank's colour with custom ranks shown, else the rank's crown. */
    public int getIcon() {
        if (preferredIcon != -1) {
            if (isAdmin()) {
                return preferredIcon;
            }
        }
        if (getWorld().getServer().getConfig().WANT_CUSTOM_RANK_DISPLAY) {
            if (isAdmin()) {
                return 0x0100FF00;
            }
            if (isMod()) {
                return 0x010000FF;
            }
            if (isDev()) {
                return 0x01FF0000;
            }
            if (isEvent()) {
                return 0x014D33BD;
            }
            if (isPlayerMod()) {
                return 0x03FFFFFF;
            }
            return 0;
        }
        if (isAdmin()) {
            return 0x02FFFFFF;
        }
        if (isMod()) {
            return 0x03FFFFFF;
        }
        if (isPlayerMod()) {
            return 0x03FFFFFF;
        }
        return 0;
    }

    /** Player.java:3557-3587: staff may choose an icon, a player moderator any but the admin's crown (2). */
    public byte getIconAuthentic() {
        if (preferredIcon != -1) {
            if (isAdmin() || isMod() || isDev() || isEvent()) {
                return (byte) (preferredIcon & 0xFF);
            }
            if (isPlayerMod()) {
                if ((byte) (preferredIcon & 0xFF) != 2) {
                    return (byte) (preferredIcon & 0xFF);
                }
            }
        }
        if (isAdmin()) {
            return 2;
        }
        if (isMod()) {
            return 2;
        }
        if (isDev()) {
            return 2;
        }
        if (isEvent()) {
            return 2;
        }
        if (isPlayerMod()) {
            return 1;
        }
        return 0;
    }

    /** Player.java:3610-3612: the entity id, the character's row (Logins). */
    public int getDatabaseID() {
        return (int) p.databaseId;
    }

    /** Entity.java:108-110: a player's entity id is its database id (Player.java:3614-3616). */
    @Override
    public int getID() {
        return getDatabaseID();
    }

    /** Player.java:3627-3629: the engine's invitation ({@code Parties}), or null for none. */
    public PartyInvite getActivePartyInvite() {
        return p.partyInvite == null ? null : new PartyInvite(this);
    }

    /** Player.java:3635-3637: the clan the player is attached to, the engine's {@code Clans.clanOf}. */
    public Clan getClan() {
        fastrsc.server.social.ClanState.Clan c = getWorld().handlers().clans().clanOf(p);
        return c == null ? null : new Clan(getWorld(), c);
    }

    /** Player.java:3644-3646. */
    public ClanInvite getActiveClanInvite() {
        return getWorld().handlers().clans().invited(p) ? new ClanInvite(this) : null;
    }

    /** Player.java:3679-3681. */
    public boolean toggleCacheInvisible() {
        return setCacheInvisible(!stateIsInvisible());
    }

    /** Player.java:3683-3685. */
    public boolean isInvisibleTo(Entity observer) {
        return stateIsInvisible() && hasHigherRankThan(observer);
    }

    /** Player.java:3667-3677: above anything but a player; above a player of a higher group id. */
    public boolean hasHigherRankThan(Entity observer) {
        if (!(observer instanceof Player obs)) {
            return true;
        }
        return getGroupID() < obs.getGroupID();
    }

    /** Player.java:3687-3696: the cache's "invisible". */
    public boolean stateIsInvisible() {
        if (!getCache().hasKey("invisible")) {
            return false;
        }
        return getCache().getBoolean("invisible");
    }

    /** Player.java:3698-3702: the engine's view and appearance read the cache's "invisible". */
    public boolean setCacheInvisible(boolean invisible) {
        getUpdateFlags().setAppearanceChanged(true);
        getCache().store("invisible", invisible);
        return invisible;
    }

    /** Player.java:3719-3723: the engine's combat and appearance read the cache's "invulnerable". */
    public boolean setCacheInvulnerable(boolean invulnerable) {
        getUpdateFlags().setAppearanceChanged(true);
        getCache().store("invulnerable", invulnerable);
        return invulnerable;
    }

    /** Player.java:3725-3727, over Player.java:3707-3717. */
    public boolean toggleCacheInvulnerable() {
        boolean invulnerable = getCache().hasKey("invulnerable") && getCache().getBoolean("invulnerable");
        return setCacheInvulnerable(!invulnerable);
    }

    /** Player.java:3736-3739: the engine's experience reads the cache's "freezexp". */
    public boolean setFreezeXp(boolean freezeXp) {
        getCache().store("freezexp", freezeXp);
        return freezeXp;
    }

    /** Player.java:3741-3743. */
    public boolean toggleFreezeXp() {
        return setFreezeXp(!isExperienceFrozen());
    }

    /** Player.java:3745-3751: a summon over any before it, its return point where the player stood. */
    public Point summon(Point summonLocation) {
        Point originalLocation = getLocation();
        resetSummonReturnPoint();
        setSummonReturnPoint();
        teleport(summonLocation.getX(), summonLocation.getY(), true);
        return originalLocation;
    }

    /** Player.java:3753-3755. */
    public Point summon(Player summonTo) {
        return summon(summonTo.getLocation());
    }

    /** Player.java:3757-3764: kept from the first summon. */
    public void setSummonReturnPoint() {
        if (wasSummoned()) {
            return;
        }
        getCache().set("return_x", getX());
        getCache().set("return_y", getY());
        getCache().store("was_summoned", true);
    }

    /** Player.java:3766-3770. */
    private void resetSummonReturnPoint() {
        getCache().remove("return_x");
        getCache().remove("return_y");
        getCache().remove("was_summoned");
    }

    /** Player.java:3772-3784. */
    private int getSummonReturnX() {
        if (!getCache().hasKey("return_x")) {
            return -1;
        }
        return getCache().getInt("return_x");
    }

    private int getSummonReturnY() {
        if (!getCache().hasKey("return_y")) {
            return -1;
        }
        return getCache().getInt("return_y");
    }

    /** Player.java:3786-3794: back to the return point, the point forgotten. */
    public Point returnFromSummon() {
        if (!wasSummoned()) {
            return null;
        }
        Point originalLocation = getLocation();
        teleport(getSummonReturnX(), getSummonReturnY(), true);
        resetSummonReturnPoint();
        return originalLocation;
    }

    /** Player.java:3796-3798. */
    public void setSummoned(boolean wasSummoned) {
        getCache().store("was_summoned", wasSummoned);
    }

    /** Player.java:3800-3805. */
    public boolean wasSummoned() {
        if (!getCache().hasKey("was_summoned")) {
            return false;
        }
        return getCache().getBoolean("was_summoned");
    }

    /** Player.java:3807-3812: the return point kept from the first jailing, then the cell at (75, 1641) with a bubble. */
    public Point jail() {
        Point originalLocation = getLocation();
        setJailReturnPoint();
        teleport(75, 1641, true);
        return originalLocation;
    }

    /** Player.java:3814-3821: a player already jailed keeps the return point it has. */
    private void setJailReturnPoint() {
        if (isJailed()) {
            return;
        }
        getCache().set("jail_return_x", getX());
        getCache().set("jail_return_y", getY());
        getCache().store("is_jailed", true);
    }

    /** Player.java:3823-3827. */
    private void resetJailReturnPoint() {
        getCache().remove("jail_return_x");
        getCache().remove("jail_return_y");
        getCache().remove("is_jailed");
    }

    /** Player.java:3829-3841: -1 without a key, so a player jailed by hand ({@code setJailed}) goes to (-1, -1). */
    private int getJailReturnX() {
        if (!getCache().hasKey("jail_return_x")) {
            return -1;
        }
        return getCache().getInt("jail_return_x");
    }

    private int getJailReturnY() {
        if (!getCache().hasKey("jail_return_y")) {
            return -1;
        }
        return getCache().getInt("jail_return_y");
    }

    /** Player.java:3843-3851: null for a player not jailed; else back to the return point, the point forgotten. */
    public Point releaseFromJail() {
        if (!isJailed()) {
            return null;
        }
        Point originalLocation = getLocation();
        teleport(getJailReturnX(), getJailReturnY(), true);
        resetJailReturnPoint();
        return originalLocation;
    }

    /** Player.java:3853-3855. */
    public void setJailed(boolean isJailed) {
        getCache().store("is_jailed", isJailed);
    }

    /** Player.java:3857-3862: the cache's "is_jailed". */
    public boolean isJailed() {
        if (!getCache().hasKey("is_jailed")) {
            return false;
        }
        return getCache().getBoolean("is_jailed");
    }

    /** Player.java:3864-3885, the engine's take. */
    @CheckResult
    public boolean groundItemTake(GroundItem item) {
        return getWorld().handlers().items().groundItemTake(p, item.engine());
    }

    /** Player.java:3936-3938, {@code Skills.getTotalLevel} (Skills.java:88-94). */
    public int getTotalLevel() {
        return p.totalLevel();
    }

    /**
     * Player.java:3948-3950: the version, and with it the protocol the player is served in, the engine's. A version of no
     * protocol family is refused, a deliberate deviation (design §2, U116): the player is told as upstream tells one out of
     * range (RegularPlayer.java:1298), and the plugin ends there, so {@code ::setversion} neither claims the switch nor
     * stores the version for the next login (RegularPlayer.java:1293-1296).
     */
    public void setClientVersion(int cv) {
        if (!p.setClientVersion(getWorld().engine(), cv)) {
            message("The requested client version is out of bounds of what we think your client could be.");
            throw new fastrsc.content.runtime.Script.End("a client version of no protocol family");
        }
    }

    /** Entity.java:163-165, the engine's. */
    @Override
    public boolean isRemoved() {
        return p.removed;
    }

    /** Player.java:3952-3954. */
    public int getClientVersion() {
        return p.clientVersion;
    }

    /** Player.java:3956-3958. */
    public boolean isUsingClientBeforeQP() {
        return p.clientVersion >= 14 && p.clientVersion <= 38;
    }

    /** Player.java:3960. */
    public boolean isUsing38CompatibleClient() {
        return p.clientVersion == 38;
    }

    /** Player.java:3962. */
    public boolean isUsing39CompatibleClient() {
        return p.clientVersion == 39 || p.clientVersion == 40;
    }

    /** Player.java:3964. */
    public boolean isUsing69CompatibleClient() {
        return p.clientVersion == 69;
    }

    /** {@code qolOptOutWarned} and {@code certOptOutWarned} (Player.java:139-140): the session's, never saved. */
    private boolean qolOptOutWarned;
    private boolean certOptOutWarned;

    /** Player.java:4016-4018. */
    public boolean getQolOptOutWarned() {
        return qolOptOutWarned;
    }

    /** Player.java:4020-4022. */
    public void setQolOptOutWarned(boolean warned) {
        qolOptOutWarned = warned;
    }

    /** Player.java:4024-4026. */
    public void setQolOptOut() {
        getCache().store("qol_optout", true);
    }

    /** Player.java:4032-4034. */
    public boolean getCertOptOutWarned() {
        return certOptOutWarned;
    }

    /** Player.java:4036-4038. */
    public void setCertOptOutWarned(boolean warned) {
        certOptOutWarned = warned;
    }

    /** Player.java:4040-4042. */
    public void setCertOptOut() {
        getCache().store("cert_optout", true);
    }

    /** Player.java:4044-4046. */
    public boolean getCertOptOut() {
        return getCache().hasKey("cert_optout");
    }

    /**
     * Player.java:4061-4086: the player's own look, then each worn item's sprite over it, from the equipment tab or the
     * inventory.
     */
    public void exitMorph() {
        getSettings().getAppearance().restorePlayerAppearance();
        for (int i = 0; i < 12; i++) {
            updateWornItems(i, getSettings().getAppearance().getSprite(i));
        }
        if (getConfig().WANT_EQUIPMENT_TAB) {
            for (fastrsc.content.api.model.container.Item item : getCarriedItems().getEquipment().getList()) {
                if (item == null) {
                    continue;
                }
                fastrsc.content.api.external.ItemDefinition itemDef = item.getDef(getWorld());
                if (itemDef.getWieldPosition() < 12) {
                    updateWornItems(itemDef.getWieldPosition(), itemDef.getAppearanceId(), itemDef.getWearableId(), true);
                }
            }
        } else {
            for (fastrsc.content.api.model.container.Item item : getCarriedItems().getInventory().getItems()) {
                if (item == null) {
                    continue;
                }
                fastrsc.content.api.external.ItemDefinition itemDef = item.getDef(getWorld());
                if (item.getItemStatus().isWielded()) {
                    updateWornItems(itemDef.getWieldPosition(), itemDef.getAppearanceId(), itemDef.getWearableId(), true);
                }
            }
        }
        getUpdateFlags().setAppearanceChanged(true);
    }

    /**
     * Player.java:4105-4139: off tutorial island where the skip is offered, out of combat and not busy: the tutorial
     * key gone, the respawn tile, the tutorial's items where the world gives them, the line, the tutorial flag, and the
     * global chat notice fifteen seconds on, an event of no one's.
     */
    public boolean skipTutorial() {
        if (getLocation().onTutorialIsland() && getConfig().SHOW_TUTORIAL_SKIP_OPTION) {
            if (inCombat()) {
                message("You cannot do that whilst fighting!");
                return false;
            }
            if (isBusy()) {
                return false;
            }
            if (getCache().hasKey("tutorial")) {
                getCache().remove("tutorial");
            }
            teleport(getConfig().RESPAWN_LOCATION_X, getConfig().RESPAWN_LOCATION_Y, false);
            if (getConfig().SKIP_TUTORIAL_GIVES_ITEMS) {
                giveTutorialItems();
            }
            message("Skipped tutorial, welcome to Lumbridge");
            ActionSender.sendPlayerOnTutorial(this);
            final Player player = this;
            getWorld().getServer().getGameEventHandler().add(
                new fastrsc.content.api.event.DelayedEvent(getWorld(), null, 15000, "TellAboutGlobalChat") {
                    public void run() {
                        getSocial().messagePlayerOffTutorialIfTheyAreEligibleForGlobalChat(player);
                        stop();
                    }
                });
            return true;
        }
        return false;
    }

    /** Player.java:4141-4206: each of the tutorial's items the player holds in neither pack nor bank, in its order. */
    private void giveTutorialItems() {
        java.util.LinkedHashMap<Integer, Integer> itemsToAdd = new java.util.LinkedHashMap<>();
        itemsToAdd.put(ItemId.BRONZE_AXE.id(), 1);
        itemsToAdd.put(ItemId.TINDERBOX.id(), 1);
        itemsToAdd.put(ItemId.COOKEDMEAT.id(), 1);
        itemsToAdd.put(ItemId.NET.id(), 1);
        itemsToAdd.put(ItemId.BRONZE_PICKAXE.id(), 1);
        itemsToAdd.put(ItemId.TIN_ORE.id(), 1);
        itemsToAdd.put(ItemId.AIR_RUNE.id(), 12);
        itemsToAdd.put(ItemId.MIND_RUNE.id(), 8);
        itemsToAdd.put(ItemId.WATER_RUNE.id(), 3);
        itemsToAdd.put(ItemId.EARTH_RUNE.id(), 2);
        itemsToAdd.put(ItemId.BODY_RUNE.id(), 1);
        itemsToAdd.put(ItemId.SLEEPING_BAG.id(), 1);
        fastrsc.content.api.model.container.Inventory inventory = getCarriedItems().getInventory();
        // A full pack drops the item at the player's feet (Inventory.java:154-164); upstream drops these answers too
        // (Player.java:4167-4202).
        for (Map.Entry<Integer, Integer> entry : itemsToAdd.entrySet()) {
            int itemId = entry.getKey();
            int amount = entry.getValue();
            if (itemId == ItemId.BRONZE_PICKAXE.id()) {
                if (!inventory.contains(new Item(ItemId.SHRIMP.id(), 1)) && !inventory.contains(new Item(ItemId.RAW_SHRIMP.id(), 1))
                        && !getBank().hasItemId(ItemId.RAW_SHRIMP.id()) && !getBank().hasItemId(ItemId.SHRIMP.id())) {
                    var _ = inventory.add(new Item(ItemId.SHRIMP.id(), 1));
                }
                if (!inventory.contains(new Item(itemId, 1)) && !getBank().hasItemId(itemId)) {
                    var _ = inventory.add(new Item(itemId, amount));
                }
            } else if (itemId == ItemId.COOKEDMEAT.id()) {
                int cookedMeatAmount = getBank().countId(ItemId.COOKEDMEAT.id()) + inventory.countId(ItemId.COOKEDMEAT.id());
                boolean hasBurntMeat = inventory.contains(new Item(ItemId.BURNTMEAT.id(), 1)) || getBank().hasItemId(ItemId.BURNTMEAT.id());
                if (cookedMeatAmount <= 0) {
                    var _ = inventory.add(new Item(ItemId.COOKEDMEAT.id(), 1));
                }
                if (!inventory.contains(new Item(ItemId.WOODEN_SHIELD.id(), 1)) && !getBank().hasItemId(ItemId.WOODEN_SHIELD.id())) {
                    var _ = inventory.add(new Item(ItemId.WOODEN_SHIELD.id(), amount));
                }
                if (!inventory.contains(new Item(ItemId.BRONZE_LONG_SWORD.id(), 1)) && !getBank().hasItemId(ItemId.BRONZE_LONG_SWORD.id())) {
                    var _ = inventory.add(new Item(ItemId.BRONZE_LONG_SWORD.id(), amount));
                }
                if (!hasBurntMeat) {
                    var _ = inventory.add(new Item(ItemId.BURNTMEAT.id(), 1));
                }
                if (cookedMeatAmount < 2) {
                    var _ = inventory.add(new Item(ItemId.COOKEDMEAT.id(), 1));
                }
            } else if (!inventory.contains(new Item(itemId, 1)) && !getBank().hasItemId(itemId)) {
                var _ = inventory.add(new Item(itemId, amount));
            }
        }
    }

    /** Player.java:4221-4223. */
    public void tellCoordinates() {
        playerServerMessage(MessageType.QUEST, "@whi@You are at @cya@" + getLocation() + "@whi@ or in Jagex notation: @cya@"
                + getLocation().pointToJagexPoint());
    }

    /** Player.java:4225-4227. */
    public boolean getBankPinOptOut() {
        return getCache().hasKey("bankpin_optout");
    }

    /** Player.java:4229. */
    public boolean getBankPinOptIn() {
        return getCache().hasKey("bankpin_optin") || getCache().hasKey("bank_pin");
    }

    /** Player.java:4239-4241: as the login set it (PlayerService.java:472-478). */
    public PreferredLanguage getPreferredLanguage() {
        return PreferredLanguage.getByLocaleName(p.preferredLanguage);
    }

    /** Player.java:4243-4246: the cache keeps the locale name, the session the language. */
    public void setPreferredLanguage(PreferredLanguage language) {
        getCache().store("preferredLanguage", language.getLocaleName());
        p.preferredLanguage = language.getLocaleName();
    }

    /** Player.java:4248-4250. */
    public String getText(String key) {
        return getWorld().getServer().getI18nService().getText(key, this);
    }

    /** Player.java:4252-4254. */
    public String getMez(String key) {
        return getWorld().getServer().getI18nService().getMez(key, this);
    }

    /**
     * Player.java:4393-4400: the scenery the player walks as from now on, the engine's; leaving it puts back the scenery the
     * player stands on.
     */
    public void setSceneryMorph(int id) {
        p.sceneryMorph = id;
        if (id < 0) {
            final GameObject existingObject = getViewArea().getGameObject(getLocation());
            if (existingObject != null && existingObject.getType() != 1) {
                resetScenery(existingObject);
            }
        }
    }

    /** Player.java:4402-4405. */
    public void resetSceneryMorph() {
        if (p.sceneryMorph >= 0) {
            setSceneryMorph(-1);
        }
    }

    /**
     * Player.java:2970-2977, which the engine runs before a morphed player moves ({@code GameWorld.sceneryMorphWalk}): the
     * scenery on the tile left put back, the morph's on the tile reached.
     */
    public void doSceneryMorphWalk(Point point) {
        final GameObject morphObject = getViewArea().getGameObject(getLocation());
        if (morphObject != null) {
            resetScenery(morphObject);
        }
        final GameObject newObject = new GameObject(getWorld(), point, p.sceneryMorph, 0, 0);
        getWorld().registerGameObject(newObject);
    }

    /** Player.java:4423-4425: the rename the player's saves try (PlayerService.java:102-105); the last one set wins. */
    public void setUsernameChangePending(UsernameChange usernameChangePending) {
        p.usernameChangePending = usernameChangePending == null ? null : usernameChangePending::doChangeUsername;
    }

    /** Player.java:4431-4489, the engine's. */
    public boolean isElligibleToGlobalChat() {
        return getWorld().handlers().globalChat().eligible(p);
    }

    /** Player.java:1652-1654: the engine's sprite slots themselves, as upstream hands out its array. */
    public int[] getWornItems() {
        return p.wornItems;
    }

    /** Player.java:2360-2362. */
    public void teleport(int x, int y) {
        teleport(x, y, false);
    }

    /** Player.java:2932-2950, the engine's ({@code Walking.teleport}). */
    public void teleport(int x, int y, boolean bubble) {
        new fastrsc.server.player.Walking(getWorld().engine()).teleport(p, x, y, bubble);
    }

    /** Player.java:3012-3014. */
    public void updateWornItems(int indexPosition, int appearanceId) {
        this.updateWornItems(indexPosition, appearanceId, 0, false);
    }

    /** Player.java:3016-3043, the engine's ({@code Items.updateWornItems}). */
    public void updateWornItems(int indexPosition, int appearanceId, int wearableId, boolean isEquipped) {
        getWorld().handlers().items().updateWornItems(p, indexPosition, appearanceId, wearableId, isEquipped);
    }

    /** Player.java:3618-3620: the engine's party ({@code Parties}) as content's view, null for none. */
    public Party getParty() {
        return Party.of(getWorld(), p.party);
    }

    /** Player.java:2065-2067: the field the bank screen sets ({@code setAccessingBank}, :2791-2793). */
    public boolean isInBank() {
        return p.accessingBank;
    }

    /** Player.java:484-486: the mode the engine saves in the ironman row and sends with the iron man screen. */
    public void setIronMan(int i) {
        p.ironMan = i;
    }

    /** Player.java:496-498. */
    public int getIronManRestriction() {
        return p.ironManRestriction;
    }

    /** Player.java:500-502. */
    public void setIronManRestriction(int i) {
        p.ironManRestriction = i;
    }

    /** Player.java:598-603: stopped and let go; every reset does this too (the engine's {@code Actions}). */
    public void resetCannonEvent() {
        if (p.cannonEvent != null) {
            p.cannonEvent.stop();
            p.cannonEvent = null;
        }
    }

    /** Player.java:605-607. */
    public boolean isCannonEventActive() {
        return p.cannonEvent != null;
    }

    /** Player.java:609-611: held on the engine's player, which its resets stop. */
    public void setCannonEvent(FireCannonEvent event) {
        p.cannonEvent = event;
    }

    /** Player.java:732-734. */
    public boolean accessingShop() {
        return p.shop != null;
    }

    /** Player.java:332-334. */
    private boolean suspiciousPlayer;

    /** Player.java:2181-2183. */
    public boolean isSuspiciousPlayer() {
        return suspiciousPlayer;
    }

    /** Player.java:2185-2192: the flag and a log line; the IP ban after it is commented out upstream. */
    public void setSuspiciousPlayer(boolean suspicious, String reason) {
        suspiciousPlayer = suspicious;
        getWorld().log("player " + getUsername() + " suspicious for " + reason);
    }

    /** Player.java:2690-2696: the engine's, with its 137. */
    public void resetShop() {
        getWorld().handlers().actions().resetShop(p);
    }

    /**
     * Player.java:2784-2789: the minigame's reward, then its live-feed row. The reward runs detached: no override of
     * {@code handleReward} waits, reads the context or draws, so the codemod gives this method no script.
     */
    public void sendMiniGameComplete(int miniGameId, Optional<String> message) {
        getWorld().getMiniGame(miniGameId).handleReward(Detached.NO_SCRIPT, this);
        getWorld().engine().gameLog(fastrsc.server.persist.GameLogRow.Table.LIVE_FEEDS, p, null, getUsername(), "has completed the "
                + getWorld().getMiniGame(miniGameId).getMiniGameName() + " minigame! " + message.orElse(""));
    }

    /** Player.java:2795-2800: the engine's, the player among the shop's viewers. */
    public void setAccessingShop(Shop shop) {
        getWorld().handlers().shops().setAccessingShop(p, shop == null ? null : shop.engine());
    }

    /**
     * Player.java:2952-2967 and {@code Mob.setLocation} (Mob.java:667-677): the appearance update for a
     * teleport or a player with no skull ({@code getSkullType}, Player.java:2166-2171); a move of a tile at
     * most, not a teleport, as a step, any other as a teleport; the move, and the idle clock. A scenery morph walks
     * along first (Player.java:2961-2963).
     */
    public void setLocation(Point point, boolean teleported) {
        if (teleported || !p.skulled()) {
            p.appearanceChanged = true;
            if (teleported) {
                p.teleporting = true;
            }
        }
        if (p.sceneryMorph >= 0) {
            doSceneryMorphWalk(point);
        }
        if (!teleported && Math.abs(p.x - point.getX()) <= 1 && Math.abs(p.y - point.getY()) <= 1) {
            p.hasMoved = true;
        } else {
            p.teleporting = true;
        }
        p.lastMoved = getWorld().gameTime();
        p.warnedToMove = false;
        p.x = point.getX();
        p.y = point.getY();
        getWorld().engine().regions.moved(p);
    }

    /**
     * Player.java:3094-3096: deaths to another player, the engine's count ({@code pkDeaths}, Player.java:2253),
     * which it does not save, so a relog after one starts again from 0 where upstream loads the saved count.
     */
    public int getDeaths() {
        return p.pkDeaths;
    }

    /** Player.java:4231-4233. */
    public boolean getBankPinOption() {
        return (getConfig().WANT_BANK_PINS && !getBankPinOptOut()) || (getConfig().TOLERATE_BANK_PINS && getBankPinOptIn());
    }

    /** Player.java:4556-4558. */
    public void setInteractingNpc(Npc npc) {
        p.interactingNpc = npc == null ? null : npc.engine();
    }

    /** Player.java:4560-4562. */
    public Npc getInteractingNpc() {
        return getWorld().npc(p.interactingNpc);
    }

    /** Player.java:4515-4521: the engine's flag, which a talk that steals this player's menu sets (NpcTalkTo.java:49-58). */
    public boolean getMultiEndedEarly() {
        return p.multiEndedEarly;
    }

    public void setMultiEndedEarly(boolean endedEarly) {
        p.multiEndedEarly = endedEarly;
    }

    /**
     * Player.java:3652-3654 on the wall clock, its 90 s scaled to the tick as the reference has it (reference
     * Player.java:3705-3708).
     */
    public long secondsUntillPool() {
        final long elapsed = getWorld().wallTime() - (getCache().hasKey("last_death") ? getCache().getLong("last_death") : 0);
        return getConfig().scaledGameMs(90000) / 1000 - elapsed / 1000;
    }

    /** Player.java:3656-3658, on the wall clock as {@link #secondsUntillPool} (reference Player.java:3710-3712). */
    public boolean canUsePool() {
        return getWorld().wallTime() - (getCache().hasKey("last_death") ? getCache().getLong("last_death") : 0) > getConfig().scaledGameMs(90000);
    }

    /** Player.java:522-526: an Ironman, Ultimate or Hardcore, not a Transfer. */
    public boolean isIronMan() {
        return p.ironMan >= 1 && p.ironMan <= 3;
    }

    /** Player.java:2766-2768. */
    public void sendMemberErrorMessage() {
        message(MEMBER_MESSAGE);
    }

    /**
     * Player.java:2818-2828: three minutes, unless an antidote's protection has more than that left. The
     * clock is the world's game time (reference Player.java:2871-2881), which the engine's
     * {@code antidoteProtected} reads.
     */
    public void setCurePoisonProtection() {
        long remainingProtection = (p.lastAntidote + p.poisonProtectionTime) - getWorld().gameTime();
        if (remainingProtection > 180000) {
            return;
        }
        p.lastAntidote = getWorld().gameTime();
        p.poisonProtectionTime = 180000;
    }

    /** Player.java:2830-2834: six minutes. */
    public void setAntidoteProtection() {
        p.lastAntidote = getWorld().gameTime();
        p.poisonProtectionTime = 360000;
    }

    /**
     * Player.java:4407-4421: back to the scenery the world booted with on its tile, or gone where it booted with none. A
     * piece already as booted is left.
     */
    public void resetScenery(GameObject gameObject) {
        Point objectCoordinates = Point.location(gameObject.getLoc().getX(), gameObject.getLoc().getY());
        final int initialObjectID = gameObject.getWorld().getSceneryLoc(objectCoordinates);
        if (initialObjectID != gameObject.getID()) {
            if (initialObjectID != -1) {
                // world object from initial json
                final GameObject replaceObj = new GameObject(gameObject.getWorld(), gameObject.getLocation(), initialObjectID,
                        gameObject.getDirection(), gameObject.getType());
                fastrsc.content.api.plugins.Functions.changeloc(gameObject, replaceObj);
            } else {
                // dynamic stuck object
                // unregister
                gameObject.getWorld().unregisterGameObject(gameObject);
            }
        }
    }
}
