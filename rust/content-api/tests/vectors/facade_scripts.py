#!/usr/bin/env python3
"""Writes the facade scripts FacadeModelVectors.java runs and tests/facade_model.rs replays: worlds of players at Lumbridge
with levels, packs, worn items and banks, NPCs and a scenery beside them, then runs of facade calls drawn from the
members' pool with arguments valid, at a boundary, null, out of range and in the wrong state.

    python3 facade_scripts.py <directory>

Every script is seeded by its name, so a run writes the same files."""

import random
import sys
import zlib

# Client versions: the custom client, 235, 203 and 177.
VERSIONS = [10009, 235, 10009, 203, 177, 10009]
# Lumbridge's yard, and the wilderness.
SPOTS = [(122, 650), (123, 652), (125, 653), (121, 654), (126, 651), (124, 655)]
WILD = [(120, 420), (121, 420), (120, 419), (122, 418)]
# A man, a rat, a chicken, a goblin, a cow and an imp.
NPCS = [11, 19, 3, 4, 6, 114]
# Coins, arrows, weapons, shields, helmets, bodies, legs, an amulet, food, bones, logs, a tinderbox, a crown.
ITEMS = [10, 11, 0, 1, 28, 4, 2, 5, 6, 7, 8, 9, 15, 16, 17, 24, 45, 77, 75, 64, 308, 312, 18, 20, 14, 166, 31, 13]
STACKS = {10, 11, 31}
ODD_ITEMS = [-1, 99999, 1400]
SKILL_NAMES = (
    "NONE ATTACK DEFENSE STRENGTH HITS RANGED PRAYER MAGIC COOKING WOODCUTTING FLETCHING FISHING FIREMAKING CRAFTING "
    "SMITHING MINING HERBLAW AGILITY THIEVING RUNECRAFT HARVESTING PRAYGOOD PRAYEVIL GOODMAGIC EVILMAGIC INFLUENCE"
).split()
SKILLS = 18
# The members that change the world, by how their names start: drawn three times as often as the reads.
WRITES = ("set", "update", "teleport", "remove", "shatter", "subtract", "decrement", "normalize", "send", "start", "face", "reset", "play", "new")

# The predicates of a Point that take no argument.
POINT_PREDICATES = (
    "aroundTutorialRatZone fromHopper inArdougne inDwarfArea inHeroQuestRangeRoom inKaramja inMageArena inModRoom "
    "inPlatformArea inTouristTrapCave inVarrock isAroundBoulderRock isAroundTotemPole isInFisherKingRealm "
    "isInSaradominMonksPlace isInSeersPartyHall isInSeersPartyHallDownstairs isInSeersPartyHallUpstairs "
    "isInWatchtowerPedestal isInZamorakMonksPlace isInsideFlameWall isInsideGrandTreeGround onBlackHole onTutorialIsland"
).split()
# Tiles the predicates and the location names tell apart: banks, towns, the tutorial island, the black hole, the mod room.
PLACES = [
    (90, 695), (440, 493), (220, 636), (580, 574), (552, 610), (215, 450), (283, 568), (330, 552), (716, 1401), (510, 2422),
    (453, 3378), (500, 450), (59, 731), (401, 850), (200, 750), (714, 1450), (100, 512), (150, 500), (587, 752), (173, 3525),
    (172, 3529), (170, 3523), (210, 740), (305, 3300), (70, 1640), (400, 700), (130, 500), (120, 460), (550, 600), (0, 0),
    (122, 650), (228, 632), (310, 3340), (600, 3300), (455, 3708), (492, 1408), (416, 161), (617, 3447), (390, 3270),
]
PLAYER_READS = (
    "MAX_FATIGUE MEMBER_MESSAGE click speakTongues preferredIcon accessingShop canUsePool secondsUntillPool getCertOptOutWarned "
    "getQolOptOutWarned getCurrentLogin getFormerName getLastIP getSessionPlay getMuteExpires getMinutesMuteLeft "
    "getGlobalMuteExpires isMuted isGlobalMuted isShadowMuted getIcon getIconAuthentic getKillCache getPossessing isLain "
    "getWornItems isCannonEventActive wasSummoned getPreferredLanguage tellCoordinates "
    "getCurrentIP"
).split()
PLAYER_FLAGS = "speakTongues setCertOptOutWarned setQolOptOutWarned setShadowMute setMapHidden setFreezeXp".split()
PLAYER_INTS = "click preferredIcon setOption setCombatStyle setFatigue setGroupID".split()
PLAYER_LONGS = "setMuteExpires setGlobalMuteExpires setOpenPkPoints".split()
PLAYER_DOES = (
    "removeSkull cure startPoisonEvent resetLain resetFollowing resetMenuHandler setAntidoteProtection "
    "setCurePoisonProtection toggleFreezeXp setSummonReturnPoint returnFromSummon jail releaseFromJail "
    "toggleDenyAllLogoutRequests"
).split()
INTERACTIONS = ["-", "kNPC_ATTACK", "kNPC_TALK_TO", "kNPC_OP", "kNPC_USE_ITEM", "kNPC_KILL", "kNPC_CAST_SPELL", "kNPC_GNOMEBALL_OP"]


def text(s):
    return "s" + s.encode().hex()


class World:
    def __init__(self, r, out, conf, wild):
        self.r, self.out = r, out
        out.append(f"world {conf} 0")
        spots = WILD if wild else SPOTS
        self.players = r.randint(2, 4)
        self.items = 0
        self.objects = 0
        self.grounds = 0
        self.npcs = []
        for k in range(self.players):
            x, y = spots[k]
            out.append(f"player {k} {x} {y} {VERSIONS[k]}")
            out.append(f"watch {x} {y}")
            for skill in range(SKILLS):
                if r.random() < 0.6:
                    level = r.choice([1, 5, 20, 40, 60, 99])
                    out.append(f"stat {k} {skill} {r.randint(0, level)} {level} {r.choice([0, 83, 4000, 100000, 14000000])}")
            for _ in range(r.randint(0, 12)):
                item = r.choice(ITEMS)
                noted = "t" if item not in STACKS and r.random() < 0.15 else "f"
                amount = r.choice([1, 2, 50, 1000]) if item in STACKS or noted == "t" else 1
                out.append(f"inv {k} {item} {amount} {noted} f")
            for _ in range(r.randint(0, 3)):
                item = r.choice(ITEMS)
                out.append(f"eq {k} {r.randint(0, 13)} {item} {r.choice([1, 30]) if item in STACKS else 1}")
            for _ in range(r.randint(0, 4)):
                out.append(f"bank {k} {r.choice(ITEMS)} {r.choice([1, 7, 2000000000])}")
            if r.random() < 0.5:
                out.append(f"set {k} group {r.choice([0, 1, 2, 3, 5, 7, 8, 9, 10])}")
            if r.random() < 0.3:
                out.append(f"set {k} iron {r.randint(0, 4)}")
            if r.random() < 0.3:
                out.append(f"set {k} fatigue {r.choice([0, 1000, 149999, 150000])}")
            if r.random() < 0.3:
                out.append(f"set {k} version {r.choice([14, 38, 39, 177, 235])}")
            if r.random() < 0.3:
                out.append(f"set {k} male {r.choice('tf')}")
            if True:
                out.append(f"set {k} ip {r.choice(['10.0.0.7', '192.168.1.20', '2001:db8::1'])}")
            if r.random() < 0.3:
                out.append(f"set {k} lastlogin {r.choice([0, 1000000, 1700000000])}")
            if r.random() < 0.2:
                out.append(f"set {k} mute {r.choice([-1, 0, 5000, 9000000000000])}")
            if r.random() < 0.3:
                out.append(f"friend {k} {r.choice([1, 12345])}")
            if r.random() < 0.3:
                out.append(f"ignore {k} {r.choice([1, 12345])}")
            if r.random() < 0.4:
                out.append(f"cache {k} {r.choice(['qol_optout', 'cert_optout', 'invisible', 'invisible'])} {r.choice('ttf')}")
        for i in range(r.randint(1, 3)):
            x, y = spots[i]
            out.append(f"npc {r.choice(NPCS)} {x + 1} {y + 1} 3")
            self.npcs.append(i)
        if not wild:
            out.append("scenery 1 128 658 0 0")
            out.append("obj 128 658")
            self.objects = 1
        for _ in range(r.randint(3, 8)):
            self.new_item()
        out.append("dump")

    def new_item(self):
        r = self.r
        kind = r.random()
        k = r.randrange(self.players)
        if kind < 0.45:
            item = r.choice(ITEMS + ODD_ITEMS) if r.random() < 0.9 else r.choice(ODD_ITEMS)
            self.out.append(f"item new {item} {r.choice([1, 1, 1, 2, 5, 50, 0, -1, 2147483647])} {r.choice('ffft')}")
        elif kind < 0.8:
            self.out.append(f"item inv {k} {r.randint(-1, 12)}")
        elif kind < 0.9:
            self.out.append(f"item eq {k} {r.randint(-1, 14)}")
        else:
            self.out.append(f"item bank {k} {r.randint(-1, 4)}")
        self.items += 1

    def p(self):
        return f"p{self.r.randrange(self.players)}"

    def n(self):
        return f"n{self.r.choice(self.npcs)}"

    def mob(self, null=0.1):
        r = self.r
        if r.random() < null:
            return "-"
        return self.p() if r.random() < 0.5 else self.n()

    def entity(self, null=0.1):
        r = self.r
        pick = r.random()
        if pick < 0.15 and self.objects:
            return f"o{r.randrange(self.objects)}"
        if pick < 0.3 and self.grounds:
            return f"g{r.randrange(self.grounds)}"
        return self.mob(null)

    def item(self, null=0.05):
        return "-" if self.r.random() < null else f"i{self.r.randrange(self.items)}"

    def skill(self, odd=0.1):
        r = self.r
        return r.choice([-1, SKILLS, 100, -2147483648]) if r.random() < odd else r.randrange(SKILLS)

    def tile(self):
        r = self.r
        x, y = r.choice(SPOTS + WILD)
        return x + r.randint(-3, 3), y + r.randint(-3, 3)

    def point(self, null=0.08):
        if self.r.random() < null:
            return "-"
        x, y = self.tile()
        return f"{x},{y}"

    def place(self):
        r = self.r
        if r.random() < 0.2:
            return self.point(0)
        x, y = r.choice(PLACES)
        return f"{x + r.randint(-1, 1) if x else 0},{y + r.randint(-1, 1) if y else 0}"

    def catalog(self):
        r = self.r
        return r.choice(ITEMS) if r.random() < 0.9 else r.choice(ODD_ITEMS)

    def call(self):
        r, flag = self.r, lambda: self.r.choice("tf")
        level = lambda: r.choice([0, 1, 5, 20, 99, 120, -1, -50])
        damage = lambda: r.choice([0, 1, 2, 5, 30, 49, -3])
        radius = lambda: r.choice([0, 1, 2, 5, 16, -1])
        who = self.p() if r.random() < 0.6 else self.n()
        x, y = self.tile()
        if r.random() < 0.08:
            self.out.append(f"as {self.p() if r.random() < 0.7 else '-'}")
        key = lambda: r.choice(["k1", "k2", "blink", "gnomeball_npc", "poisonEvent"])
        value = lambda: r.choice(["i:5", "i:-1", "i:0", "b:t", "b:f", "l:9000000000", "s:word", "-"])
        members = [
            lambda: f"Player.isUsing38CompatibleClient {self.p()}",
            lambda: f"Player.isUsing39CompatibleClient {self.p()}",
            lambda: f"Player.isUsing69CompatibleClient {self.p()}",
            lambda: f"Player.getBankPinOptOut {self.p()}",
            lambda: f"Player.getBankPinOption {self.p()}",
            lambda: f"Player.getDatabaseID {self.p()}",
            lambda: f"Player.getID {self.p()}",
            lambda: f"Player.getGlobalBlock {self.p()}",
            lambda: f"Player.getShowReceipts {self.p()}",
            lambda: f"Player.toggleCacheInvisible {self.p()}",
            lambda: f"Player.toggleCacheInvulnerable {self.p()}",
            lambda: f"Player.setQolOptOut {self.p()}",
            lambda: f"Player.setCertOptOut {self.p()}",
            lambda: f"Player.setCacheInvisible {self.p()} {flag()}",
            lambda: f"Player.setCacheInvulnerable {self.p()} {flag()}",
            lambda: f"Player.setShowReceipts {self.p()} {flag()}",
            lambda: f"Player.setChangingAppearance {self.p()} {flag()}",
            lambda: f"Player.setIronMan {self.p()} {r.choice([0, 1, 2, 3, 4, 5, -1])}",
            lambda: f"Player.setIronManRestriction {self.p()} {r.choice([0, 1, 2, 3, 4, 5, -1])}",
            lambda: f"Player.isIronMan0 {self.p()}",
            lambda: f"Player.equals {self.p()} {self.entity()}",
            lambda: f"Skills.setLevelTo {who} {self.skill()} {level()}",
            lambda: f"Player.sendMemberErrorMessage {self.p()}",
            lambda: f"Player.getBankPinOptIn {self.p()}",
            lambda: f"Player.isJailed {self.p()}",
            lambda: f"Mob.setAttribute {who} {key()} {value()}",
            lambda: f"Mob.setAttribute {who} {key()} {value()}",
            lambda: f"Mob.removeAttribute {self.p()} {key()}",
            lambda: f"Mob.getAttributeInt {who} {key()} {r.choice([-1, 0, 7])}",
            lambda: f"Mob.getAttributeBool {who} {key()} {flag()}",
            lambda: f"Mob.getAttributeString {who} {key()}",
            lambda: f"Mob.getAttribute {who} {key()}",
            lambda: f"Mob.setChat {who} {r.choice(['-', text('Hello'), text('a b @red@c')])} {self.mob(0.4)}",
            lambda: f"Player.setTypedChat {self.p()} {text('typed it')}",
            lambda: f"Mob.setDamage {who} {who if r.random() < 0.9 else '-'} {damage()}",
            lambda: f"Player.setAppearanceChanged {self.p()} {flag()}",
            lambda: f"View.objects {who}",
            lambda: f"View.npcs {who}",
            lambda: f"View.players {who}",
            lambda: f"View.objectAt {who} {x},{y}",
            lambda: f"View.objectOf {who} {r.choice([1, 2, 3, 5, 97])} {x} {y}",
            lambda: f"View.groundItem {who} {x},{y}",
            lambda: f"Skill.id k{r.choice(SKILL_NAMES)}",
            lambda: f"Skill.name k{r.choice(SKILL_NAMES)}",
            lambda: f"Skill.equals k{r.choice(SKILL_NAMES[:4])} k{r.choice(SKILL_NAMES[:4])}",
            lambda: f"Skills.getLevel {who} {self.skill()}",
            lambda: f"Skills.getMaxStat {who} {self.skill()}",
            lambda: f"Skills.getMaxStats {who}",
            lambda: f"Skills.getExperience {self.p()} {self.skill()}",
            lambda: f"Skills.setLevel {who} {self.skill()} {level()}",
            lambda: f"Skills.setLevel3 {who} {self.skill()} {level()} {flag()}",
            lambda: f"Skills.sendUpdateAll {who}",
            lambda: f"Skills.subtractLevel {who} {self.skill()} {r.choice([0, 1, 3, 200, -2])}",
            lambda: f"Skills.decrementLevel {who} {self.skill()}",
            lambda: f"Skills.normalize {who} {self.skill()}",
            lambda: f"Skills.getMagicSkills {who}",
            lambda: f"Skills.getPrayerSkills {who}",
            lambda: f"Player.teleport {self.p()} {x} {y}",
            lambda: f"Player.teleport3 {self.p()} {x} {y} {flag()}",
            lambda: f"Player.getSkills {self.p()}",
            lambda: f"Player.getBank {self.p()}",
            lambda: f"Player.getConfig {self.p()}",
            lambda: f"Player.setQuestStage {self.p()} {r.choice([0, 1, 17, 50, -1, 999])} {r.choice([-1, 0, 1, 2, 5])}",
            lambda: f"Player.updateQuestStage {self.p()} {r.choice([0, 1, 17, 50, -1, 999])} {r.choice([-1, 0, 1, 2, 5])}",
            lambda: self.gain(self.p(), self.skill(0), r.choice([0, 1, 25, 400, 5000, 100000, -4]), flag()),
            lambda: self.hurt("Player.damage", self.p(), damage()),
            lambda: f"Player.startCombat {self.p()} {self.mob()}",
            lambda: f"Player.updateWornItems2 {self.p()} {r.randint(0, 11)} {r.choice([0, 1, 2, 5, 60, 200])}",
            lambda: f"Player.updateWornItems4 {self.p()} {r.randint(0, 11)} {r.choice([0, 1, 5, 60])} {r.choice([0, 1, 64, 640, 700])} {flag()}",
            lambda: f"Player.getGroupID {self.p()}",
            lambda: f"Player.getFatigue {self.p()}",
            lambda: f"Player.isIronMan {self.p()} {r.randint(-1, 5)}",
            lambda: f"Player.getIronMan {self.p()}",
            lambda: f"Player.isUsingClientBeforeQP {self.p()}",
            lambda: f"Player.getClientVersion {self.p()}",
            lambda: f"Player.isAdmin {self.p()}",
            lambda: f"Player.isSuperMod {self.p()}",
            lambda: f"Player.isMod {self.p()}",
            lambda: f"Player.isDev {self.p()}",
            lambda: f"Player.isDefaultUser {self.p()}",
            lambda: f"Player.hasElevatedPriveledges {self.p()}",
            lambda: f"Player.isRemoved {self.p()}",
            lambda: f"Player.isMale {self.p()}",
            lambda: f"Player.isPlayer {self.p()}",
            lambda: f"Player.getQuestPoints {self.p()}",
            lambda: f"Player.getCombatTimer {self.p()}",
            lambda: f"Player.isUnregistering {self.p()}",
            lambda: f"Player.getLastMoved {self.p()}",
            lambda: f"Player.getQolOptOut {self.p()}",
            lambda: f"Player.getCertOptOut {self.p()}",
            lambda: f"Player.playSound {self.p()} {text(r.choice(['click', 'combat1a', '', 'victory']))}",
            lambda: f"Player.getLevel {self.p()} {self.skill()}",
            lambda: f"Player.face {self.p()} {self.entity()}",
            lambda: f"Player.face2 {self.p()} {x} {y}",
            lambda: f"Player.withinRangeEntity {self.p()} {self.entity()} {radius()}",
            lambda: f"Player.withinRangePoint {self.p()} {self.point()} {radius()}",
            lambda: f"Player.withinRange90Deg {self.p()} {self.entity(0)} {radius()}",
            lambda: f"Player.resetPath {self.p()}",
            lambda: f"Player.resetCombatEvent {self.p()}",
            lambda: f"Player.isEvent {self.p()}",
            lambda: f"Player.isPlayerMod {self.p()}",
            lambda: f"Player.isInBank {self.p()}",
            lambda: f"Player.isLoggedIn {self.p()}",
            lambda: f"Player.getOpenPkPoints {self.p()}",
            lambda: f"Player.getNpcKills {self.p()}",
            lambda: f"Player.getDeaths {self.p()}",
            lambda: f"Player.getCombatStyle {self.p()}",
            lambda: f"Player.isUsingCustomClient {self.p()}",
            lambda: f"Player.isSkulled {self.p()}",
            lambda: f"Player.getTotalLevel {self.p()}",
            lambda: f"Player.stateIsInvisible {self.p()}",
            lambda: f"Player.getCombatLevel {self.p()}",
            lambda: f"Player.setAccessingBank {self.p()} {flag()}",
            lambda: f"Player.isInvisibleTo {self.p()} {self.entity()}",
            lambda: f"Npc.getCombatLevel {self.n()}",
            lambda: f"Npc.getSkills {self.n()}",
            lambda: f"Npc.getConfig {self.n()}",
            lambda: f"Npc.getDef {self.n()}",
            lambda: self.hurt("Npc.damage", self.n(), damage()),
            lambda: f"Npc.startCombat {self.n()} {self.mob()}",
            lambda: f"Npc.remove {self.n()}",
            lambda: f"Npc.teleport {self.n()} {x} {y}",
            lambda: f"Npc.setLocation {self.n()} {self.point()} {flag()}",
            lambda: f"Npc.face {self.n()} {self.entity()}",
            lambda: f"Npc.isBusy {self.n()}",
            lambda: f"Npc.setBusy {self.n()} {flag()}",
            lambda: f"Npc.inCombat {self.n()}",
            lambda: f"Npc.getCombatStyle {self.n()}",
            lambda: f"Npc.setCombatStyle {self.n()} {r.randint(0, 3)}",
            lambda: f"Npc.setCombatTimer {self.n()} {r.choice([0, 600, 3000, -1])}",
            lambda: f"Npc.resetPath {self.n()}",
            lambda: f"Npc.resetCombatEvent {self.n()}",
            lambda: f"Npc.withinRange {self.n()} {self.entity()}",
            lambda: f"Npc.withinRangeEntity {self.n()} {self.entity()} {radius()}",
            lambda: f"Npc.withinRangePoint {self.n()} {self.point()} {radius()}",
            lambda: f"Npc.setShouldRespawn {self.n()} {flag()}",
            lambda: f"Npc.setChasing {self.n()} {self.p() if r.random() < 0.9 else '-'}",
            lambda: f"Npc.isChasing {self.n()}",
            lambda: f"Npc.setUnregistering {self.n()} {flag()}",
            lambda: f"Npc.setInteractingPlayer {self.n()} {self.p() if r.random() < 0.8 else '-'}",
            lambda: f"Mob.getIndex {self.mob(0)}",
            lambda: f"Mob.getLocation {self.mob(0)}",
            lambda: f"Mob.isNpc {self.mob(0)}",
            lambda: f"Mob.resetPath {self.mob(0)}",
            lambda: f"Mob.setLocation {self.n()} {self.point()} {flag()}",
            lambda: f"CarriedItems.remove {self.p()} {self.item()}",
            lambda: f"CarriedItems.remove {self.p()} {self.item()}",
            lambda: f"CarriedItems.remove2 {self.p()} {self.item()} {flag()}",
            lambda: f"CarriedItems.removeItems {self.p()}" + "".join(f" {self.item(0)}" for _ in range(r.randint(0, 3))),
            lambda: f"CarriedItems.shatter {self.p()} {self.item(0)}",
            lambda: f"Inventory.contains {self.p()} {self.item(0)}",
            lambda: f"Inventory.full {self.p()}",
            lambda: f"Inventory.getFreeSlots {self.p()}",
            lambda: f"Inventory.getLastIndexById {self.p()} {self.catalog()}",
            lambda: f"Inventory.hasInInventory {self.p()} {self.catalog()}",
            lambda: f"Inventory.getItems {self.p()}",
            lambda: f"Equipment.hasEquipped {self.p()} {self.catalog()}",
            lambda: f"Equipment.searchEquipmentForItem {self.p()} {self.catalog()}",
            lambda: f"Equipment.hasCatalogID {self.p()} {self.catalog()}",
            lambda: f"Equipment.get {self.p()} {r.randint(-2, 15)}",
            lambda: f"Equipment.remove {self.p()} {self.item()} {r.choice([1, 1, 2, 30, 0, -1])}",
            lambda: f"Bank.countId {self.p()} {self.catalog()}",
            lambda: f"Bank.hasItemId {self.p()} {self.catalog()}",
            lambda: f"Bank.size {self.p()}",
            lambda: f"Bank.get {self.p()} {r.randint(-1, 5)}",
            lambda: f"Item.getDef {self.item()}",
            lambda: self.made("objects", f"GameObject.new {self.point()} {r.choice([1, 5, 97, 1200, -1])} {r.randint(0, 7)} {r.randint(0, 1)}"),
            lambda: f"GameObject.getID {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.getX {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.getY {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.getLocation {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.getDirection {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.getType {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.isRemoved {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.getConfig {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: self.made("grounds", f"GroundItem.new {self.catalog()} {x} {y} {r.choice([1, 5, 0])} {self.p() if r.random() < 0.7 else '-'}"),
            lambda: self.made("grounds", f"GroundItem.new7 {self.catalog()} {x} {y} {r.choice([1, 5, 0])} {self.p() if r.random() < 0.7 else '-'} {flag()}"),
            lambda: f"GroundItem.getID {r.randrange(self.grounds)}" if self.grounds else "Skill.id kHITS",
            lambda: f"GroundItem.getX {r.randrange(self.grounds)}" if self.grounds else "Skill.id kHITS",
            lambda: f"GroundItem.getY {r.randrange(self.grounds)}" if self.grounds else "Skill.id kHITS",
            lambda: f"GroundItem.getLocation {r.randrange(self.grounds)}" if self.grounds else "Skill.id kHITS",
            lambda: f"GroundItem.getAmount {r.randrange(self.grounds)}" if self.grounds else "Skill.id kHITS",
            lambda: f"GroundItem.isRemoved {r.randrange(self.grounds)}" if self.grounds else "Skill.id kHITS",
            lambda: f"GroundItem.getDef {r.randrange(self.grounds)}" if self.grounds else "Skill.id kHITS",
            lambda: f"GroundItem.remove {r.randrange(self.grounds)}" if self.grounds else "Skill.id kHITS",
            lambda: f"Point.equals {self.point(0)} {self.point()}",
            lambda: f"Point.toString {self.point(0)}",
            lambda: f"Point.wildernessLevel {self.point(0)}",
            lambda: f"Point.inWilderness {self.point(0)}",
            lambda: f"Point.inFreeWild {self.point(0)}",
            lambda: f"Point.withinRange {self.point(0)} {self.point()} {radius()}",
            lambda: f"Point.is {r.choice(POINT_PREDICATES)} {self.place()}",
            lambda: f"Point.is {r.choice(POINT_PREDICATES)} {self.place()}",
            lambda: f"Point.is {r.choice(POINT_PREDICATES)} {self.place()}",
            lambda: f"Point.isInBank {self.place()} {r.choice([0, 23, 24, 27, 29, 64])}",
            lambda: f"Point.isInBank {self.place()} {r.choice([0, 23, 24, 27, 29, 64])}",
            lambda: f"Point.returnLocationName {self.place()}",
            lambda: f"Point.pointToJagexPoint {self.place()}",
            lambda: f"Point.jagexPointToPoint {r.choice(['-', text('05050'), text('0505012'), text('0505024242'), text('15050'), text('abcde'), text('3484912340'), text('0a0500000x'), text('0505099990'), text('')])}",
            lambda: f"Area.inBounds {r.choice([100, 120, 124])} {r.choice([122, 126, 130])} {r.choice([640, 650])} {r.choice([650, 655, 660])} {self.point()}",
            lambda: f"Areas.getArea {r.choice([text('ibans_room'), text('IBANS_ROOM'), text('nowhere')])} {r.choice(['797,3468', '796,3468', '798,3470', '799,3471', '10,10', '-'])}",
            lambda: self.made("objects", f"GameObject.newLoc {self.point(0)} {r.choice([1, 5, 97])} {r.randint(0, 7)} {r.randint(0, 1)}"),
            lambda: self.made("objects", f"GameObject.newOwned {self.point(0)} {r.choice([1, 5, 97])} {r.randint(0, 7)} {r.randint(0, 1)} {r.choice(['-', text('p0')])}"),
            lambda: f"GameObject.getLoc {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.getOwner {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.getGameObjectDef {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.getDoorDef {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.setAttribute {r.randrange(self.objects)} {key()} {value()}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.setAttribute {r.randrange(self.objects)} {key()} {value()}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.removeAttribute {r.randrange(self.objects)} {key()}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.getAttributeInt {r.randrange(self.objects)} {key()} {r.choice([-1, 0, 7])}" if self.objects else "Skill.id kHITS",
            lambda: f"GameObject.getAttribute {r.randrange(self.objects)} {key()}" if self.objects else "Skill.id kHITS",
            lambda: f"World.registerGameObject {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"World.unregisterGameObject {r.randrange(self.objects)}" if self.objects else "Skill.id kHITS",
            lambda: f"Player.withinRangeObject {self.p()} {r.randrange(self.objects)} {radius()}" if self.objects else "Skill.id kHITS",
            lambda: self.made("grounds", f"GroundItem.newLoc {self.catalog()} {x} {y} {r.choice([1, 5, 0])} {r.choice([0, 30])}"),
            lambda: f"GroundItem.setAttribute {r.randrange(self.grounds)} {key()} {value()}" if self.grounds else "Skill.id kHITS",
            lambda: f"GroundItem.getAttributeInt {r.randrange(self.grounds)} {key()} {r.choice([-1, 0, 7])}" if self.grounds else "Skill.id kHITS",
            lambda: f"GroundItem.getAttributeBool {r.randrange(self.grounds)} {key()} {flag()}" if self.grounds else "Skill.id kHITS",
            lambda: f"GroundItem.getLoc {r.randrange(self.grounds)}" if self.grounds else "Skill.id kHITS",
            lambda: f"Player.groundItemTake {self.p()} {r.randrange(self.grounds)}" if self.grounds else "Skill.id kHITS",
            lambda: f"ActionSender.sendBox {self.p() if r.random() < 0.95 else '-'} {text(r.choice(['Hello', 'a % b', '']))} {flag()}",
            lambda: f"ActionSender.sendTeleBubble {self.p() if r.random() < 0.95 else '-'} {x} {y} {flag()}",
            lambda: f"ActionSender.sendMessage {self.p() if r.random() < 0.95 else '-'} {self.p() if r.random() < 0.5 else '-'} {r.choice(['kGAME', 'kQUEST', 'kCHAT', 'kPRIVATE_RECIEVE', 'kTRADE', 'kINVENTORY', '-'])} {text(r.choice(['hi', 'a b @red@c', '']))} {r.choice([0, 1, 5])} {r.choice(['-', text(''), text('@gre@')])}",
            lambda: f"ActionSender.sendSound {self.p()} {r.choice([text('click'), text('victory')])}",
            lambda: f"ActionSender.sendInventory {self.p() if r.random() < 0.95 else '-'}",
            lambda: f"ActionSender.sendInventoryUpdateItem {self.p()} {r.randint(-1, 31)}",
            lambda: f"ActionSender.sendEquipmentStats {self.p()}",
            lambda: f"ActionSender.sendEquipmentStats2 {self.p()} {r.randint(-1, 14)}",
            lambda: f"ActionSender.sendAppearanceScreen {self.p()}",
            lambda: f"ActionSender.sendYoptinScreen {self.p()}",
            lambda: f"ActionSender.sendPlayerOnBlackHole {self.p()}",
            lambda: f"ActionSender.sendPlayerOnTutorial {self.p()}",
            lambda: f"ActionSender.showBank {self.p()}",
            lambda: f"ActionSender.showBankOther {self.p()} {self.p()}",
            lambda: f"ActionSender.sendOpenAuctionHouse {self.p()}",
            lambda: f"ActionSender.sendParty {self.p()}",
            lambda: f"ActionSender.showPointsToGp {self.p()}",
            lambda: f"ActionSender.sendRemoveProgressBar {self.p()}",
            lambda: f"ActionSender.hideFishingTrawlerInterface {self.p()}",
            lambda: f"ActionSender.sendIronManMode {self.p()}",
            lambda: f"ActionSender.sendIronManInterface {self.p()}",
            lambda: f"ActionSender.sendOnlineList {self.p()} {r.randint(0, self.players)} {r.choice([0, 3, 2000])} {flag()} {flag()}",
            lambda: f"Limits.read {self.p()}",
            lambda: f"Player.read {r.choice(PLAYER_READS)} {self.p()}",
            lambda: f"Player.read {r.choice(PLAYER_READS)} {self.p()}",
            lambda: f"Player.read {r.choice(PLAYER_READS)} {self.p()}",
            lambda: f"Player.read {r.choice(PLAYER_READS)} {self.p()}",
            lambda: f"Player.setFlag {r.choice(PLAYER_FLAGS)} {self.p()} {flag()}",
            lambda: f"Player.setFlag {r.choice(PLAYER_FLAGS)} {self.p()} {flag()}",
            lambda: f"Player.setInt {r.choice(PLAYER_INTS)} {self.p()} {r.choice([-1, 0, 1, 2, 3, 7, 8, 10, 1000, 150000])}",
            lambda: f"Player.setInt {r.choice(PLAYER_INTS)} {self.p()} {r.choice([-1, 0, 1, 2, 3, 7, 8, 10, 1000, 150000])}",
            lambda: f"Player.setLong {r.choice(PLAYER_LONGS)} {self.p()} {r.choice([-1, 0, 60000, 9000000000000, 5000])}",
            lambda: f"Player.setDo {r.choice(PLAYER_DOES)} {self.p()}",
            lambda: f"Player.setDo {r.choice(PLAYER_DOES)} {self.p()}",
            lambda: f"Player.addSkull {self.p()} {r.choice([0, 1000, 1200000, -5])}",
            lambda: f"Player.setLastTileClicked {self.p()} {self.point()}",
            lambda: f"Player.setLocation {self.p()} {self.point(0)}",
            lambda: f"Player.setLocation2 {self.p()} {self.point()} {flag()}",
            lambda: f"Mob.setLocation {self.p()} {self.point()} {flag()}",
            lambda: f"Player.walk {self.p()} {x} {y}",
            lambda: f"Player.summon {self.p()} {self.p()}",
            lambda: f"Player.summonPoint {self.p()} {self.point()}",
            lambda: f"Player.setInteractingNpc {self.p()} {self.n() if r.random() < 0.8 else '-'}",
            lambda: f"Player.setNpcInteraction {self.p()} {r.choice(INTERACTIONS)}",
            lambda: f"Player.killedBy {self.p()} {self.mob(0.3)}",
            lambda: f"Player.setPreferredLanguage {self.p()} {r.choice(['kENGLISH_UK_MALE', 'kENGLISH_UK_FEMALE'])}",
            lambda: f"Player.getStaffName {self.p()}",
            lambda: f"Player.getRegion {self.p()}",
            lambda: f"Player.walkingFinished {self.mob(0)}",
            lambda: f"Settings.getPrivacySetting {self.p()} {r.randint(-1, 5)} {flag()}",
            lambda: f"Settings.appearance {self.p()}",
            lambda: f"Settings.setAppearance {self.p()} {r.randint(0, 9)} {r.choice([0, 3, 14, 200])} {r.randint(0, 14)} {r.randint(0, 4)} {r.choice([1, 4, 6, 7, 8])} {r.choice([2, 5])} {r.choice([-1, 11, 19, 3])}",
            lambda: f"Social.isFriendsWith {self.p()} {r.choice([0, 1, 12345])}",
            lambda: f"Social.isIgnoring {self.p()} {r.choice([0, 1, 12345])}",
            lambda: f"Social.toggleGlobalFriend {self.p()} {self.p()}",
            lambda: f"Social.messageOffTutorial {self.p()} {self.p() if r.random() < 0.9 else '-'}",
            lambda: f"Group.names",
            lambda: f"Group.getStaffPrefix {r.choice([0, 1, 2, 3, 5, 7, 8, 9, 10, -1])}",
            lambda: f"BlockingMode.id {r.choice(['kNone', 'kNonFriends', 'kAll'])}",
            lambda: f"EquipmentSlot.getIndex {r.choice(['kSLOT_LARGE_HELMET', 'kSLOT_MAINHAND', 'kSLOT_NECK', 'kSLOT_RING', 'kSLOT_BOOTS'])}",
            lambda: f"Item.getItemStatus {self.item(0)}",
            lambda: f"Item.setNoted {self.item(0)} {flag()}",
            lambda: f"Item.setAmount {self.item(0)} {r.choice([1, 2, 7, 50])}",
            lambda: f"Item.setCatalogId {self.item(0)} {self.catalog()}",
            lambda: f"Item.isEdible {self.item(0)}",
            lambda: f"Item.isEdible {self.item(0)}",
            lambda: f"Item.eatingHeals {self.item(0)}",
            lambda: f"Item.canLevelDependentHeal {self.item(0)}",
            lambda: f"Item.getCookingDef {self.item(0)}",
            lambda: f"Item.getUnIdentHerbDef {self.item(0)}",
            lambda: f"Item.getItemId {self.item(0)}",
            lambda: f"Item.getItemId {self.item(0)}",
            lambda: f"Bank.add {self.p()} {self.item()}",
            lambda: f"Bank.add2 {self.p()} {self.item()} {flag()}",
            lambda: f"Bank.removeItem {self.p()} {self.item()}",
            lambda: f"Bank.removeItem2 {self.p()} {self.item()} {flag()}",
            lambda: f"Bank.remove2 {self.p()} {self.catalog()} {r.choice([1, 3, 7, 3000000000 % 2147483647, 0, -1])}",
            lambda: f"Bank.remove3 {self.p()} {self.catalog()} {r.choice([1, 3, 7, 0, -1])} {flag()}",
            lambda: f"Bank.canHold {self.p()} {self.item(0)}",
            lambda: f"Bank.contains {self.p()} {self.item(0.2)}",
            lambda: f"Bank.getItems {self.p()}",
            lambda: f"Equipment.getNeckItem {self.p()}",
            lambda: f"Equipment.add {self.p()} {self.item()}",
            lambda: f"Equipment.equipItem {self.p()} {self.item()} {r.choice(['kFROM_INVENTORY', 'kFROM_BANK'])} {flag()}",
            lambda: f"Equipment.unequipItem {self.p()} {self.p() if r.random() < 0.9 else '-'} {self.item(0.15)} {r.choice(['kFROM_INVENTORY', 'kFROM_EQUIPMENT', 'kFROM_BANK', 'kCHECK_IF_EQUIPMENT_TAB'])} {flag()}",
            lambda: f"Equipment.unequipItem2 {self.p()} {self.p()} {self.item(0.15)} {r.choice(['kFROM_INVENTORY', 'kFROM_EQUIPMENT', 'kFROM_BANK', 'kCHECK_IF_EQUIPMENT_TAB'])} {flag()} {flag()}",
            lambda: f"Inventory.add {self.p()} {self.item()}",
            lambda: f"HpUpdate.set {self.p()} {self.p()} {damage()}",
            lambda: f"Region.getPlayers {self.point(0)}",
            lambda: f"Region.getGameObject {self.point(0)} {r.choice(['128,658', self.point(0)])}",
            lambda: f"Region.getGameObject2 {self.point(0)} {r.choice(['128,658', self.point(0)])}",
            lambda: f"Region.at {r.choice([-1, 0, 100, 943, 944, 5000])} {r.choice([-1, 0, 600, 3775, 3776, 99999])}",
            lambda: f"TimePoint.new {r.choice([1, 120, 70000, -1])} {r.choice([2, 650, -5])} {r.choice([0, 9000000000])}",
            lambda: f"Npc.new {r.choice(NPCS)} {x} {y} {r.choice([0, 2, 5])}",
            lambda: f"Npc.new8 {r.choice(NPCS)} {x} {y} {x - 2} {x + 3} {y - 1} {y + 4}",
            lambda: f"Npc.getLoc {self.n()}",
            lambda: f"Npc.displayNpcTeleportBubble {self.n()} {x} {y}",
            lambda: f"Npc.setNpcInteraction {self.n()} {r.choice(INTERACTIONS)}",
            lambda: f"Npc.walk {self.n()} {x} {y}",
            lambda: f"Npc.path {self.n()} {x} {y} {r.randint(-4, 4)} {r.randint(-4, 4)}",
        ]
        writes = [m for m in members if m.__code__.co_consts and any(
            isinstance(c, str) and c.split(" ")[0].split(".")[-1].startswith(WRITES) for c in m.__code__.co_consts)]
        extra = [lambda: self.learnt(self.p(), self.skill(0), r.choice([0, 83, 4000, 14000000, 14000001, 2000000000])),
                 lambda: self.hurt("Player.damage", self.p(), damage()), lambda: self.hurt("Npc.damage", self.n(), damage()),
                 lambda: self.gain(self.p(), self.skill(0), r.choice([1, 25, 400, 5000]), flag())] * 2
        self.out.append("c " + r.choice(members + writes + writes + extra)())
        if r.random() < 0.15:
            self.new_item()

    def hurt(self, member, who, damage):
        """A hit: a player's sometimes its death; an NPC's leaves hits over, its death being its drops, the plugins' tables."""
        if who[0] == "p" and self.r.random() < 0.15:
            return f"{member} {who} {self.r.choice([60, 200])}"
        if who[0] == "p":
            self.out.append(f"stat {who[1:]} 3 50 99 4000")
        else:
            self.out.append(f"npcstat {who[1:]} 3 50")
        return f"{member} {who} {damage}"

    def gain(self, who, skill, xp, fatigue):
        """Experience, half the time at the level limit, where none is a level gained."""
        if self.r.random() < 0.5:
            self.out.append(f"stat {who[1:]} {skill} {self.r.choice([1, 50, 99])} 99 14000000")
        return f"Player.incExp {who} {skill} {xp} {fatigue}"

    def learnt(self, who, skill, xp):
        """Experience set, half the time within level 1, where the maximum stays."""
        if self.r.random() < 0.5:
            self.out.append(f"stat {who[1:]} {skill} {self.r.choice([0, 1, 3])} 1 {self.r.choice([0, 40])}")
            xp = self.r.choice([0, 1, 50, 82])
        return f"Skills.setExperience{self.r.choice(['', 'Long'])} {who} {skill} {xp}"

    def made(self, table, line):
        """A constructor's call: what it makes is named by its place, when it does not throw."""
        if table == "objects":
            if line.split(" ")[1] != "-":
                self.objects += 1
        elif table == "npcs":
            self.npcs.append(len(self.npcs))
        else:
            self.grounds += 1
        return line


def script(name, conf):
    r = random.Random(zlib.crc32(name.encode()))
    out = [f"# {name}: the model's facade members on {conf}"]
    for i in range(24):
        w = World(r, out, conf, wild=i % 6 == 5)
        for _ in range(240):
            w.call()
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    for name, conf in [("facade-model-cabbage", "rsccabbage.conf"), ("facade-model-uranium", "uranium.conf")]:
        with open(f"{sys.argv[1]}/{name}.script", "w") as f:
            f.write(script(name, conf))
