package fastrsc.content.api.model;

import fastrsc.content.api.model.world.World;
import fastrsc.content.runtime.Script;

/** Upstream's {@code Point} (model/Point.java): a tile, and the areas content tests it against. */
public class Point {

    protected short x;
    protected short y;

    protected Point() {
    }

    public Point(int x, int y) {
        this((short) x, (short) y);
    }

    public Point(short x, short y) {
        this.x = x;
        this.y = y;
    }

    /** Point.java:39-49: through {@code short}, and refusing negatives. */
    public static Point location(int x, int y) {
        short sx = (short) x;
        short sy = (short) y;
        if (sx < 0 || sy < 0) {
            throw new IllegalArgumentException("Point may not contain non negative values x:" + sx + " y:" + sy);
        }
        return new Point(sx, sy);
    }

    /** Point.java:498-522: the banks the quick-bank command and the custom features accept. */
    public boolean isInBank(int mapData) {
        return (inBounds(87, 689, 93, 700) && mapData >= 29) // Al Kharid
            || inBounds(437, 491, 443, 496) // Catherby
            || (inBounds(216, 634, 223, 638) && mapData >= 24) // Draynor
            || inBounds(577, 572, 585, 576) // East Ardougne North
            || inBounds(551, 609, 554, 616) // East Ardougne South
            || (inBounds(212, 448, 220, 453) && mapData >= 23) // Edgeville
            || (inBounds(280, 564, 286, 573) && mapData >= 27) // Falador East
            || inBounds(328, 549, 334, 557) // Falador West
            || inBounds(714, 1399, 718, 1403) // Grand Tree Second Floor
            || inBounds(508, 2421, 517, 2423) // Legend's Guild
            || inBounds(451, 3376, 457, 3380) // Mage Arena
            || inBounds(498, 447, 504, 453) // Seer's Village
            || inBounds(59, 731, 59, 731) // Shantay Pass (1 square)
            || inBounds(399, 848, 404, 854) // Shilo Village
            || inBounds(196, 746, 203, 754) // Tutorial Island
            || inBounds(712, 1440, 716, 1464) // Tree Gnome Stronghold (south, near spinning wheel)
            || (inBounds(98, 510, 106, 515) && mapData >= 24) // Varrock East
            || inBounds(147, 498, 153, 506) // Varrock West
            || inBounds(585, 750, 590, 758) // Yanille
            || inBounds(172, 3521, 176, 3528) // Zanaris Box 1
            || inBounds(172, 3529, 174, 3529) // Zanaris Box 2
            || inBounds(170, 3521, 171, 3525) // Zanaris Box 3
            ;
    }

    public int getX() {
        return x;
    }

    public int getY() {
        return y;
    }

    public boolean inBounds(int x1, int y1, int x2, int y2) {
        return x >= x1 && x <= x2 && y >= y1 && y <= y2;
    }

    /** Point.java:264-266. */
    public boolean inModRoom() {
        return inBounds(64, 1639, 80, 1643);
    }

    /** Point.java:340-342. */
    public boolean inKaramja() {
        return inBounds(323, 644, 679, 908);
    }

    /** Point.java:360-366. */
    public boolean isInFisherKingRealm() {
        return inBounds(388, 4, 427, 40) || inBounds(484, 4, 523, 40)
                || inBounds(411, 976, 519, 984)
                || inBounds(411, 1920, 518, 1925)
                || inBounds(511, 976, 519, 984)
                || inBounds(511, 1920, 518, 1925);
    }

    /** Point.java:368-370. */
    public boolean isInsideGrandTreeGround() {
        return inBounds(410, 158, 422, 170);
    }

    /** Point.java:372-381, with {@code Formulae.getHeight} (Formulae.java:472-481). */
    public int wildernessLevel() {
        int wild = 2203 - (y + (1776 - (944 * height())));
        if (x + 2304 >= 2640) {
            wild = -50;
        }
        if (wild > 0) {
            return 1 + wild / 6;
        }
        return 0;
    }

    public int height() {
        return y / 944;
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof Point p && p.x == x && p.y == y;
    }

    /** Point.java:236-238. */
    @Override
    public int hashCode() {
        return x << 16 | y;
    }

    /** Point.java:51-165: the first area in upstream's order, else the coordinates. */
    public String returnLocationName() {
        if (inHeroQuestRangeRoom()) {
            return "Hero's Quest Range Room";
        } else if (inTutorialLanding()) {
            return "Tutorial Landing";
        } else if (aroundTutorialRatZone()) {
            return "Tutorial Rats";
        } else if (onTutorialIsland()) {
            return "Tutorial Island";
        } else if (onBlackHole()) {
            return "Black Hole";
        } else if (inModRoom()) {
            return "Mod Room";
        } else if (inFreeWild()) {
            return "F2P Wilderness";
        } else if (inWilderness()) {
            return "Wilderness";
        } else if (inVarrock()) {
            return "Varrock";
        } else if (inEdgeville()) {
            return "Edgeville";
        } else if (inBarbVillage()) {
            return "Barbarian Village";
        } else if (inDraynor()) {
            return "Draynor";
        } else if (inLumbridge()) {
            return "Lumbridge";
        } else if (inAlKharid()) {
            return "Al Kharid";
        } else if (inFalador()) {
            return "Falador";
        } else if (inPortSarim()) {
            return "Port Sarim";
        } else if (inTaverly()) {
            return "Taverly";
        } else if (inEntrana()) {
            return "Entrana";
        } else if (inCatherby()) {
            return "Catherby";
        } else if (isInSeersPartyHall()) {
            return "Seers Party Hall";
        } else if (inSeers()) {
            return "Seers";
        } else if (inGnomeStronghold()) {
            return "Gnome Stronghold";
        } else if (inArdougne()) {
            return "Ardougne";
        } else if (inYanille()) {
            return "Yanille";
        } else if (inBrimhaven()) {
            return "Brimhaven";
        } else if (inShiloVillage()) {
            return "Shilo Village";
        } else if (inKaramja()) {
            return "Karamja";
        } else if (isInFisherKingRealm()) {
            return "Fisher King Realm";
        } else if (isInsideGrandTreeGround()) {
            return "Grand Tree";
        }
        return getX() + "," + getY();
    }

    /** Point.java:256-258. */
    public boolean inTutorialLanding() {
        return inBounds(214, 739, 221, 747);
    }

    /** Point.java:280-282. */
    public boolean inEdgeville() {
        return inBounds(198, 427, 229, 450) || inBounds(208, 451, 227, 472);
    }

    /** Point.java:284-286. */
    public boolean inBarbVillage() {
        return inBounds(209, 491, 247, 529);
    }

    /** Point.java:288-290. */
    public boolean inDraynor() {
        return inBounds(210, 608, 233, 659);
    }

    /** Point.java:292-294. */
    public boolean inLumbridge() {
        return inBounds(108, 620, 147, 670);
    }

    /** Point.java:296-298. */
    public boolean inAlKharid() {
        return inBounds(48, 659, 96, 703);
    }

    /** Point.java:300-302. */
    public boolean inFalador() {
        return inBounds(245, 531, 341, 583);
    }

    /** Point.java:304-306. */
    public boolean inPortSarim() {
        return inBounds(246, 621, 286, 670);
    }

    /** Point.java:308-310. */
    public boolean inTaverly() {
        return inBounds(343, 454, 389, 512);
    }

    /** Point.java:312-314. */
    public boolean inEntrana() {
        return inBounds(395, 525, 441, 573);
    }

    /** Point.java:316-318. */
    public boolean inCatherby() {
        return inBounds(415, 475, 456, 508);
    }

    /** Point.java:320-322. */
    public boolean inSeers() {
        return inBounds(486, 438, 534, 482);
    }

    /** Point.java:324-326. */
    public boolean inGnomeStronghold() {
        return inBounds(673, 432, 751, 537);
    }

    /** Point.java:332-334. */
    public boolean inYanille() {
        return inBounds(577, 741, 647, 767);
    }

    /** Point.java:336-338. */
    public boolean inBrimhaven() {
        return inBounds(435, 644, 477, 709);
    }

    /** Point.java:344-346. */
    public boolean inShiloVillage() {
        return inBounds(384, 817, 430, 860);
    }

    /** Point.java:248-250. */
    public boolean onTutorialIsland() {
        return inBounds(190, 720, 240, 770);
    }

    /** Point.java:268-270. */
    public boolean inWilderness() {
        return wildernessLevel() > 0;
    }

    /** Point.java:272-274. */
    public boolean inFreeWild() {
        return (wildernessLevel() >= 1 && wildernessLevel() <= 48);
    }

    /** Point.java:348-350. */
    public boolean isInSeersPartyHall() {
        return isInSeersPartyHallUpstairs() || isInSeersPartyHallDownstairs();
    }

    /** Point.java:352-354. */
    public boolean isInSeersPartyHallUpstairs() {
        return inBounds(490, 1408, 500, 1415);
    }

    /** Point.java:398-400. */
    @Override
    public String toString() {
        return "(" + getX() + ", " + getY() + ")";
    }

    /** Point.java:460-462. */
    public boolean inTouristTrapCave() {
        return inBounds(49, 3600, 95, 3647);
    }


    /**
     * Point.java:548-612: from the radius in, the four tiles straight out at it and then its four corners, from a side
     * drawn first; the first a straight line from reaches with nothing standing on it fully blocked, else this tile.
     */
    public Point furthestWalkableTile(Script script, World world, int radius) {
        Point candidatePoint;
        int xOffset;
        int yOffset;
        int initialDir = fastrsc.content.api.util.rsc.DataConversions.random(script, 0, 3);
        fastrsc.server.action.Reach reach = new fastrsc.server.action.Reach(world.engine());
        for (; radius > 0; radius--) {
            for (int attempt = 0; attempt < 8; attempt++) {
                switch ((initialDir + attempt) % 4) {
                    case 0 -> {
                        xOffset = radius;
                        yOffset = attempt < 4 ? 0 : radius;
                    }
                    case 1 -> {
                        xOffset = -radius;
                        yOffset = attempt < 4 ? 0 : radius;
                    }
                    case 2 -> {
                        xOffset = attempt < 4 ? 0 : radius;
                        yOffset = attempt < 4 ? radius : -radius;
                    }
                    default -> {
                        xOffset = attempt < 4 ? 0 : -radius;
                        yOffset = -radius;
                    }
                }
                candidatePoint = new Point(this.x + xOffset, this.y + yOffset);
                // PathValidation.checkPath (PathValidation.java:35-68), then checkPoint (:314-316): no full block.
                if (reach.path(candidatePoint.getX(), candidatePoint.getY(), getX(), getY())
                        && (world.engine().traversalMask(candidatePoint.getX(), candidatePoint.getY()) & 0x70) == 0) {
                    return candidatePoint;
                }
            }
        }
        return this;
    }

    /** Point.java:614-635: in the default locale, as upstream formats it. */
    @SuppressWarnings("DefaultLocale")
    public String pointToJagexPoint() {
        int height = y / 944;
        int yCalc = y - (height * 944);
        int sectorX = (x / 48) + 48;
        int sectorY = (yCalc / 48) + 37;
        int offsetX = x % 48;
        int offsetY = yCalc % 48;
        if (offsetX == 24 && offsetY == 24) {
            return String.format("%d%02d%02d", height, sectorX, sectorY);
        }
        return String.format("%d%02d%02d %02d%02d", height, sectorX, sectorY, offsetX, offsetY);
    }

    public static final int UNABLE_TO_CONVERT = -10000;

    public static final int BAD_COORDINATE_LENGTH = 0;

    public static final int NOT_A_NUMBER = 1;

    /**
     * Point.java:640-685: five characters are a sector's centre, ten a sector and an offset (the sixth
     * character skipped); offsets past 47 carry into the sector.
     */
    public static Point jagexPointToPoint(String jagexPoint) {
        int height = 0;
        int sectorX = 0;
        int sectorY = 0;
        int offsetX = 0;
        int offsetY = 0;
        try {
            switch (jagexPoint.length()) {
                case 10:
                    offsetX = Integer.parseInt(jagexPoint.substring(6, 8));
                    offsetY = Integer.parseInt(jagexPoint.substring(8, 10));
                    // fall through
                case 5:
                    height = Integer.parseInt(jagexPoint.substring(0, 1));
                    sectorX = Integer.parseInt(jagexPoint.substring(1, 3));
                    sectorY = Integer.parseInt(jagexPoint.substring(3, 5));
                    break;
                default:
                    return new Point(UNABLE_TO_CONVERT, BAD_COORDINATE_LENGTH);
            }
        } catch (NumberFormatException ex) {
            return new Point(UNABLE_TO_CONVERT, NOT_A_NUMBER);
        }
        if (jagexPoint.length() == 5) {
            offsetX = 24;
            offsetY = 24;
        }
        while (offsetX > 47) {
            sectorX += 1;
            offsetX -= 48;
        }
        while (offsetY > 47) {
            sectorY += 1;
            offsetY -= 48;
        }
        int x = ((sectorX - 48) * 48) + offsetX;
        int y = (height * 944) + ((sectorY - 37) * 48) + offsetY;
        return new Point(x, y);
    }

    /** Point.java:210-217: the truncated Euclidean distance, not the square. */
    public boolean withinRange(Point point, int radius) {
        return getDistancePythagoras(point) <= radius;
    }

    /** Point.java:219-225: the 8-tile cells within {@code gridSize}. */
    public boolean withinGridRange(Point point, int gridSize) {
        int xDiff = (this.x >> 3) - (point.x >> 3);
        int yDiff = (this.y >> 3) - (point.y >> 3);
        return xDiff <= gridSize && xDiff >= -gridSize && yDiff <= gridSize && yDiff >= -gridSize;
    }

    /** Point.java:408-410. */
    public int getDistancePythagoras(Point o2) {
        return (int) Math.sqrt(Math.pow(getX() - o2.getX(), 2) + Math.pow(getY() - o2.getY(), 2));
    }

    /** Point.java:244-246. */
    public boolean inHeroQuestRangeRoom() {
        return inBounds(459, 672, 460, 673);
    }

    /** Point.java:260-262. */
    public boolean aroundTutorialRatZone() {
        return inBounds(226, 728, 234, 738);
    }

    /** Point.java:276-278. */
    public boolean inVarrock() {
        return inBounds(78, 490, 175, 537) || inBounds(92, 444, 150, 490);
    }

    /** Point.java:328-330. */
    public boolean inArdougne() {
        return inBounds(500, 537, 600, 708);
    }

    /** Point.java:412-414. */
    public boolean inDwarfArea() {
        return inBounds(240, 432, 309, 527);
    }

    /** Point.java:416-418. */
    public boolean inPlatformArea() {
        return inBounds(492, 614, 498, 620);
    }

    /** Point.java:422-424. */
    public boolean inMageArena() {
        return inBounds(217, 119, 239, 141);
    }

    /** Point.java:476-478. */
    public boolean isInsideFlameWall() {
        return inBounds(450, 3704, 455, 3711);
    }

    /** Point.java:480-484. */
    public boolean isAroundBoulderRock() {
        return inBounds(404, 3730, 418, 3744)
                || inBounds(407, 3718, 421, 3732)
                || inBounds(417, 3716, 431, 3730);
    }

    /** Point.java:486-490. */
    public boolean isAroundTotemPole() {
        return inBounds(360, 881, 374, 895)
                || inBounds(388, 889, 402, 903)
                || inBounds(456, 882, 470, 896);
    }

    /** Point.java:252-254. */
    public boolean onBlackHole() {
        return inBounds(303, 3298, 307, 3302);
    }

    /** Point.java:356-358. */
    public boolean isInSeersPartyHallDownstairs() {
        return inBounds(490, 464, 500, 471);
    }

    /** Point.java:492-495. */
    public boolean isInWatchtowerPedestal() {
        return (x == 490 && y == 3520) || (x == 495 && y == 3520)
                || (x == 490 && y == 3525) || (x == 495 && y == 3525);
    }

    /** Point.java:524-526. */
    public boolean isInSaradominMonksPlace() {
        return inBounds(249, 452, 265, 468);
    }

    /** Point.java:527-529. */
    public boolean isInZamorakMonksPlace() {
        return inBounds(679, 634, 704, 659);
    }

    /** Point.java:536-541. */
    public boolean fromHopper() {
        return this.equals(new Point(166, 599)) // lumbridge chute
                || this.equals(new Point(179, 481)) // cooks guild chute
                || this.equals(new Point(565, 532)) // ardougne chute
                || this.equals(new Point(162, 3533)); // zanaris chute;
    }
}
