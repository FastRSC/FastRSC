package fastrsc.content.api.model;

import java.util.List;

/**
 * Each authentic shop's restock periods on Jagex's shop cycle, a deliberate deviation (design §2, U243): per base item,
 * in cycles of {@code fastrsc.server.model.Shop.CYCLE_TICKS}, where upstream steps every item of a shop at once on the
 * shop's own rate (Shop.java:72-100, ShopRestockEvent.java:11-14). The recordings show a world-wide 10-tick cycle and a
 * period per item: 10 ticks for the rune shops, Lowe's arrows and bolts, Gerrant's bait and feathers and the Entrana
 * eye of newt, 20 for the general stores and Zambo's beer and rum, 80 for a steel axe over Bob's stock. Each row is
 * one upstream shop definition, by its header and its base stock (id and amount) in order, each item's period after
 * its amount, taken in this order: the period the recordings measured; the 2001 config's raw count for the item as
 * raw / 50 cycles, at least one (the config's raw / 5 ticks on the cycle), which every measured item of a 2001 shop
 * fits; for a shop the config lacks, the one period the recordings measured for its other items; in a general store,
 * 2 cycles, every 2001 general store's; the fewest cycles above a recording's longest wait for the item's first step,
 * where the next choice would be shorter than that wait; else upstream's rate in whole cycles, rounded up. The comment
 * above each row names its plugins and counts its items by that choice (the lead's {@code table.py} and
 * {@code genjava.py}, under {@code scratch/lead-shop/work}).
 */
final class ShopCycles {

    private record Row(boolean general, int rate, int buy, int sell, int price, int[] stock) {

        boolean header(boolean general, int rate, int buy, int sell, int price) {
            return this.general == general && this.rate == rate && this.buy == buy && this.sell == sell
                && this.price == price;
        }

        int count() {
            return stock.length / 3;
        }

        /** The item's period in this row, or 0 when the row does not stock it. */
        int cycles(int id) {
            for (int i = 0; i < stock.length; i += 3) {
                if (stock[i] == id) {
                    return stock[i + 2];
                }
            }
            return 0;
        }
    }

    private ShopCycles() {
    }

    private static Row row(boolean general, int rate, int buy, int sell, int price, int... stock) {
        return new Row(general, rate, buy, sell, price, stock);
    }

    private static final List<Row> ROWS = List.of(
            // AlfonseTheWaiter:19; bound 1, upstream 4
            row(false, 10000, 110, 75, 2, 362, 5, 2, 551, 5, 2, 367, 5, 2, 373, 3, 21, 370, 2, 2),
            // ArdougneGeneralShop:17; bound 1, seen 4, shop 5
            row(true, 15000, 130, 40, 3, 464, 10, 2, 156, 2, 2, 12, 2, 2, 132, 2, 2, 166, 2, 2, 207, 2, 2, 11, 30, 2, 237, 1, 11, 982, 50, 2, 1263, 10, 2),
            // ArheinGeneralShop:18; general 9
            row(true, 15000, 130, 40, 3, 21, 10, 2, 156, 2, 2, 341, 2, 2, 338, 2, 2, 166, 2, 2, 167, 2, 2, 168, 5, 2, 237, 2, 2, 135, 2, 2),
            // AuburysRunes:22; 2001 1, seen 5
            row(false, 3000, 100, 70, 2, 31, 50, 1, 32, 50, 1, 33, 50, 1, 34, 50, 1, 35, 50, 1, 36, 50, 1),
            // BakerMerchant:17; upstream 3
            row(false, 15000, 100, 80, 2, 138, 10, 3, 330, 3, 3, 336, 8, 3),
            // BettysMagicEmporium:88; 2001 3, seen 6
            row(false, 6000, 100, 75, 2, 31, 30, 1, 32, 30, 1, 33, 30, 1, 34, 30, 1, 35, 30, 1, 36, 30, 1, 270, 30, 1, 185, 1, 2, 199, 1, 2),
            // BettysMagicEmporium:92; 2001 3, seen 6
            row(false, 6000, 100, 75, 2, 31, 30, 1, 32, 30, 1, 33, 30, 1, 34, 30, 1, 35, 30, 1, 36, 30, 1, 270, 2, 1, 185, 1, 2, 199, 1, 2),
            // BlurberryBarman:17; upstream 7
            row(false, 3000, 100, 25, 1, 937, 10, 1, 938, 10, 1, 939, 10, 1, 940, 10, 1, 941, 10, 1, 942, 10, 1, 943, 10, 1),
            // BobsAxes:21; 2001 6, seen 1
            row(false, 15000, 100, 60, 2, 156, 5, 2, 87, 10, 2, 12, 5, 4, 88, 3, 8, 89, 5, 2, 90, 2, 4, 91, 1, 60),
            // BolkoyGeneralStore:19; 2001 4, general 3, seen 3
            row(true, 15000, 130, 40, 3, 156, 5, 2, 135, 3, 2, 140, 2, 2, 144, 2, 2, 21, 2, 2, 166, 2, 2, 167, 2, 2, 168, 5, 2, 11, 30, 2, 132, 2, 2),
            // BriansBattleAxes:17; 2001 6
            row(false, 15000, 100, 55, 1, 205, 4, 4, 89, 3, 6, 90, 2, 10, 429, 1, 14, 91, 1, 20, 92, 1, 300),
            // CandleMakerShop:22; upstream 1
            row(false, 1000, 100, 80, 2, 599, 10, 1),
            // CassieShields:55; 2001 8
            row(false, 25000, 100, 60, 2, 4, 5, 2, 124, 3, 2, 128, 3, 6, 3, 2, 8, 2, 0, 30, 125, 0, 30, 129, 0, 30, 126, 0, 30),
            // CassieShields:59; 2001 6
            row(false, 25000, 100, 60, 2, 4, 5, 2, 124, 3, 2, 128, 3, 6, 3, 2, 8, 2, 0, 30, 125, 0, 30),
            // Chadwell:17; general 12, seen 2
            row(true, 3000, 130, 40, 3, 237, 7, 2, 156, 10, 2, 357, 2, 2, 21, 2, 2, 166, 10, 2, 259, 2, 2, 168, 5, 2, 138, 10, 2, 17, 10, 2, 135, 3, 2, 132, 2, 2, 188, 2, 2, 11, 200, 1, 1263, 10, 2),
            // Chamber_Guardian:19; general 3
            row(true, 300000, 100, 60, 2, 1216, 5, 2, 1218, 5, 2, 1217, 5, 2),
            // CraftingEquipmentShops:124; 2001 7
            row(false, 5000, 100, 65, 2, 167, 2, 2, 293, 4, 2, 295, 2, 2, 294, 2, 2, 39, 3, 2, 43, 100, 1, 386, 3, 2),
            // DavonShop:17; upstream 5
            row(false, 120000, 120, 90, 2, 44, 0, 19, 314, 1, 19, 315, 0, 19, 316, 0, 19, 317, 0, 19),
            // Drogo:17; 2001 9
            row(false, 30000, 100, 70, 2, 168, 4, 2, 156, 4, 2, 150, 0, 300, 202, 0, 300, 151, 0, 100, 155, 0, 100, 169, 0, 80, 170, 0, 80, 172, 0, 60),
            // DwarfCannon:38; bound 3, upstream 3
            row(false, 3000, 100, 70, 2, 1032, 3, 1, 1033, 3, 2, 1034, 3, 2, 1035, 3, 1, 1073, 7, 2, 1057, 7, 1),
            // FatTony:17; 2001 1
            row(false, 5000, 100, 60, 2, 321, 30, 2),
            // Fernahei:17; upstream 7
            row(false, 15000, 100, 70, 2, 377, 5, 3, 378, 5, 3, 380, 200, 3, 381, 200, 3, 358, 0, 3, 363, 0, 3, 356, 0, 3),
            // Fionella:17; general 5
            row(true, 20000, 155, 55, 13, 370, 2, 2, 257, 5, 2, 1263, 1, 2, 474, 3, 2, 640, 50, 2),
            // FishingGuildShop:16; upstream 13
            row(false, 15000, 100, 70, 2, 380, 200, 3, 381, 200, 3, 550, 0, 3, 552, 0, 3, 554, 0, 3, 366, 0, 3, 372, 0, 3, 369, 0, 3, 551, 0, 3, 553, 0, 3, 555, 0, 3, 367, 0, 3, 373, 0, 3),
            // FishingTrawlerGeneralStore:17; seen 2, shop 10
            row(true, 3000, 130, 40, 3, 156, 5, 2, 135, 3, 2, 140, 2, 2, 144, 2, 2, 21, 2, 2, 166, 2, 2, 167, 2, 2, 168, 5, 2, 237, 30, 2, 136, 30, 2, 1282, 30, 2, 785, 30, 2),
            // FlynnMaces:17; 2001 5
            row(false, 25000, 100, 60, 1, 94, 5, 2, 0, 4, 4, 95, 4, 8, 96, 3, 60, 97, 2, 240),
            // Frenita:17; upstream 10
            row(false, 3000, 100, 55, 1, 251, 5, 1, 252, 2, 1, 338, 2, 1, 341, 2, 1, 348, 5, 1, 166, 4, 1, 140, 1, 1, 135, 8, 1, 337, 2, 1, 136, 8, 1),
            // FrincosVialShopEntrana:17, GrudsHerblawStall:17; 2001 4, seen 2
            row(false, 3000, 100, 70, 2, 465, 50, 2, 468, 3, 2, 270, 50, 1),
            // FurMerchant:19; upstream 2
            row(false, 15000, 120, 95, 2, 146, 3, 3, 541, 3, 3),
            // GaiusTwoHandlerShop:17; 2001 6
            row(false, 30000, 100, 60, 2, 76, 4, 4, 77, 3, 6, 78, 2, 10, 426, 1, 14, 79, 1, 20, 80, 1, 300),
            // GemMerchant:19; upstream 4
            row(false, 300000, 150, 80, 3, 164, 2, 47, 163, 1, 47, 162, 1, 47, 161, 0, 47),
            // GemTrader:18; upstream 8
            row(false, 600000, 100, 70, 3, 160, 1, 94, 159, 1, 94, 158, 0, 94, 157, 0, 94, 164, 1, 94, 163, 1, 94, 162, 0, 94, 161, 0, 94),
            // GeneralStore:26; 2001 4, seen 3
            row(true, 12400, 130, 40, 3, 135, 3, 2, 140, 2, 2, 144, 2, 2, 21, 2, 2, 166, 2, 2, 167, 2, 2, 168, 5, 2),
            // GeneralStore:51; 2001 4, general 1, seen 3
            row(true, 12400, 130, 40, 3, 135, 3, 2, 140, 2, 2, 144, 2, 2, 21, 2, 2, 166, 2, 2, 167, 2, 2, 168, 5, 2, 1263, 10, 2),
            // GerrantsFishingGear:20; 2001 15, seen 2
            row(false, 12000, 100, 70, 3, 376, 5, 2, 377, 5, 2, 378, 5, 2, 379, 2, 8, 375, 2, 8, 380, 200, 1, 381, 200, 1, 349, 0, 6, 354, 0, 12, 361, 0, 18, 351, 0, 24, 358, 0, 30, 363, 0, 36, 356, 0, 42, 366, 0, 46, 372, 0, 52, 369, 0, 58),
            // GnomeWaiter:17; upstream 13
            row(false, 30000, 100, 25, 1, 944, 3, 5, 945, 3, 5, 947, 3, 5, 948, 3, 5, 949, 3, 5, 950, 3, 5, 951, 3, 5, 952, 3, 5, 953, 3, 5, 954, 4, 5, 955, 4, 5, 956, 4, 5, 957, 4, 5),
            // GrumsGoldShop:17; upstream 12
            row(false, 30000, 100, 70, 2, 283, 0, 5, 284, 0, 5, 285, 0, 5, 286, 0, 5, 287, 0, 5, 288, 0, 5, 289, 0, 5, 290, 0, 5, 291, 0, 5, 292, 0, 5, 301, 0, 5, 302, 0, 5),
            // Gulluck:17; upstream 21
            row(false, 3000, 100, 25, 1, 11, 200, 1, 190, 150, 1, 786, 1, 1, 189, 4, 1, 188, 2, 1, 60, 2, 1, 669, 200, 1, 670, 180, 1, 671, 160, 1, 672, 140, 1, 12, 5, 1, 88, 3, 1, 89, 5, 1, 90, 2, 1, 91, 1, 1, 76, 4, 1, 77, 3, 1, 78, 2, 1, 426, 1, 1, 79, 1, 1, 80, 1, 1),
            // HarrysFishingShack:17; upstream 17
            row(false, 3000, 100, 70, 2, 376, 3, 1, 377, 3, 1, 379, 2, 1, 375, 2, 1, 380, 200, 1, 548, 5, 1, 349, 0, 1, 354, 0, 1, 361, 0, 1, 552, 0, 1, 550, 0, 1, 351, 0, 1, 366, 0, 1, 372, 0, 1, 554, 0, 1, 369, 0, 1, 545, 0, 1),
            // HeckelFunchGroceries:17; upstream 17
            row(false, 30000, 100, 55, 1, 876, 5, 5, 870, 5, 5, 869, 5, 5, 868, 5, 5, 861, 5, 5, 873, 3, 5, 857, 5, 5, 855, 5, 5, 863, 5, 5, 765, 3, 5, 834, 5, 5, 337, 5, 5, 772, 5, 5, 871, 5, 5, 22, 5, 5, 13, 5, 5, 851, 5, 5),
            // HelemosShop:17; upstream 1
            row(false, 60000, 100, 55, 3, 594, 1, 10),
            // HerquinGems:56; 2001 8
            row(false, 600000, 100, 70, 3, 160, 1, 500, 159, 0, 10, 158, 0, 10, 157, 0, 10, 164, 1, 300, 163, 0, 20, 162, 0, 20, 161, 0, 20),
            // HerquinGems:60; 2001 8
            row(false, 600000, 100, 70, 3, 160, 0, 500, 159, 0, 10, 158, 0, 10, 157, 0, 10, 164, 0, 300, 163, 0, 20, 162, 0, 20, 161, 0, 20),
            // HicktonArcheryShop:21; seen 3, shop 15
            row(false, 10000, 100, 80, 1, 190, 200, 1, 11, 200, 1, 638, 200, 1, 640, 0, 1, 642, 0, 1, 644, 0, 1, 646, 0, 1, 669, 200, 1, 670, 180, 1, 671, 160, 1, 672, 140, 1, 673, 120, 1, 674, 100, 1, 189, 4, 1, 188, 2, 1, 60, 2, 1, 649, 4, 1, 648, 4, 1),
            // HorvikTheArmourer:17; 2001 10
            row(false, 30000, 100, 60, 2, 113, 5, 2, 7, 3, 4, 114, 3, 8, 115, 1, 60, 117, 3, 2, 8, 1, 4, 118, 1, 8, 196, 1, 60, 119, 1, 60, 9, 1, 2),
            // HudoGlenfadGroceries:17; upstream 21
            row(false, 30000, 100, 55, 1, 881, 8, 5, 873, 5, 5, 136, 5, 5, 898, 5, 5, 241, 5, 5, 348, 3, 5, 18, 3, 5, 320, 5, 5, 319, 5, 5, 863, 5, 5, 857, 5, 5, 855, 5, 5, 861, 5, 5, 765, 3, 5, 834, 5, 5, 337, 8, 5, 772, 5, 5, 871, 5, 5, 22, 5, 5, 13, 5, 5, 899, 5, 5),
            // Irksol:17; 2001 1
            row(false, 3000, 50, 30, 2, 286, 5, 10),
            // Jakut:17; upstream 1
            row(false, 3000, 100, 60, 2, 593, 2, 1),
            // JatixHerblawShop:17; 2001 2, seen 1
            row(false, 10000, 100, 70, 2, 465, 50, 2, 468, 3, 2, 270, 50, 1),
            // Jiminua:16; general 22
            row(true, 15000, 150, 50, 2, 166, 2, 2, 465, 10, 2, 468, 3, 2, 135, 3, 2, 87, 3, 2, 156, 2, 2, 12, 5, 2, 15, 12, 2, 16, 10, 2, 17, 10, 2, 132, 2, 2, 138, 10, 2, 169, 10, 2, 211, 10, 2, 599, 10, 2, 773, 10, 2, 167, 10, 2, 168, 10, 2, 982, 50, 2, 983, 50, 2, 464, 50, 2, 1172, 50, 2),
            // KingLathasKeeper:17; upstream 20
            row(false, 3000, 150, 50, 2, 11, 200, 1, 190, 150, 1, 189, 4, 1, 188, 2, 1, 60, 2, 1, 669, 200, 1, 670, 180, 1, 671, 160, 1, 672, 140, 1, 12, 5, 1, 88, 3, 1, 89, 5, 1, 90, 2, 1, 91, 1, 1, 76, 4, 1, 77, 3, 1, 78, 2, 1, 426, 1, 1, 79, 1, 1, 80, 1, 1),
            // LouieLegs:74; 2001 6
            row(false, 25000, 100, 65, 1, 206, 5, 2, 9, 3, 8, 121, 2, 18, 248, 1, 24, 122, 1, 40, 123, 1, 260),
            // LouieLegs:82; 2001 5
            row(false, 25000, 100, 65, 1, 206, 5, 2, 9, 3, 8, 121, 2, 18, 122, 1, 40, 123, 1, 260),
            // LowesArchery:21; 2001 3, seen 2
            row(false, 3000, 100, 55, 1, 11, 200, 1, 190, 150, 1, 189, 4, 2, 188, 2, 4, 60, 2, 8),
            // Lundail:17; upstream 6
            row(false, 6000, 190, 60, 10, 33, 100, 1, 31, 100, 1, 32, 100, 1, 34, 100, 1, 35, 100, 1, 36, 100, 1),
            // MagicStoreOwner:17; upstream 12
            row(false, 3000, 100, 75, 2, 31, 50, 1, 32, 50, 1, 33, 50, 1, 34, 50, 1, 35, 50, 1, 36, 50, 1, 825, 30, 1, 614, 5, 1, 101, 2, 1, 102, 2, 1, 103, 2, 1, 197, 2, 1),
            // Noterazzo:17; 2001 7
            row(true, 12400, 90, 60, 3, 135, 3, 2, 140, 2, 2, 166, 2, 2, 167, 2, 2, 168, 5, 2, 156, 5, 2, 87, 10, 2),
            // NurmofPickaxe:21; upstream 6
            row(false, 25000, 100, 60, 2, 156, 6, 4, 1258, 5, 4, 1259, 4, 4, 1260, 3, 4, 1261, 2, 4, 1262, 1, 4),
            // Obli:17; general 22
            row(true, 15000, 150, 50, 2, 166, 2, 2, 465, 20, 2, 468, 3, 2, 135, 3, 2, 87, 3, 2, 156, 2, 2, 12, 5, 2, 15, 12, 2, 16, 10, 2, 17, 10, 2, 132, 2, 2, 138, 10, 2, 169, 10, 2, 211, 10, 2, 599, 10, 2, 773, 10, 2, 167, 10, 2, 168, 10, 2, 982, 50, 2, 983, 50, 2, 1263, 10, 2, 1172, 50, 2),
            // OgreTrader:17; upstream 8
            row(false, 15000, 130, 40, 3, 135, 3, 3, 140, 2, 3, 13, 2, 3, 21, 2, 3, 166, 2, 3, 167, 2, 3, 168, 5, 3, 1263, 10, 3),
            // OziachsRunePlateShop:18; 2001 1
            row(false, 30000, 100, 60, 2, 401, 2, 10),
            // PeksaHelmets:17; 2001 10
            row(false, 25000, 100, 60, 1, 104, 5, 2, 5, 3, 4, 105, 3, 8, 106, 1, 60, 107, 1, 240, 108, 4, 2, 6, 3, 4, 109, 2, 8, 110, 1, 60, 111, 1, 240),
            // RanaelSkirt:18; 2001 6
            row(false, 25000, 100, 65, 1, 214, 5, 2, 215, 3, 8, 225, 2, 18, 434, 1, 24, 226, 1, 40, 227, 1, 260),
            // Rometti:17; upstream 20
            row(false, 3000, 100, 55, 1, 836, 5, 1, 837, 5, 1, 838, 5, 1, 839, 5, 1, 840, 5, 1, 841, 5, 1, 842, 5, 1, 843, 5, 1, 844, 5, 1, 845, 5, 1, 846, 5, 1, 847, 5, 1, 848, 5, 1, 849, 5, 1, 850, 5, 1, 966, 5, 1, 967, 5, 1, 968, 5, 1, 969, 5, 1, 970, 5, 1),
            // Scavvo:54, Scavvo:57; 2001 12
            row(false, 300000, 100, 60, 2, 406, 1, 240, 402, 1, 230, 98, 1, 140, 400, 1, 300, 75, 1, 280, 397, 1, 200),
            // ShantayPassNpcs:39; seen 3, shop 12
            row(false, 10000, 120, 70, 3, 141, 15, 2, 342, 15, 2, 50, 15, 2, 1085, 15, 2, 1016, 15, 2, 1019, 15, 2, 1020, 15, 2, 990, 15, 2, 166, 5, 2, 167, 5, 2, 168, 5, 2, 169, 5, 2, 381, 200, 2, 1030, 20, 2, 13, 20, 2),
            // SiegfriedErkel:18; seen 1, shop 5
            row(false, 60000, 150, 50, 2, 796, 6, 1, 596, 5, 1, 52, 4, 1, 421, 3, 1, 1276, 1, 1, 1288, 3, 1),
            // SilverMerchant:19; upstream 3
            row(false, 120000, 100, 70, 2, 44, 2, 19, 383, 1, 19, 384, 1, 19),
            // SpiceMerchant:19; upstream 1
            row(false, 15000, 100, 70, 2, 707, 1, 3),
            // Tailor:17; upstream 17
            row(false, 30000, 130, 40, 2, 192, 0, 5, 185, 3, 5, 512, 1, 5, 541, 3, 5, 146, 3, 5, 39, 3, 5, 43, 100, 5, 16, 10, 5, 17, 10, 5, 807, 3, 5, 808, 3, 5, 191, 1, 5, 194, 5, 5, 195, 3, 5, 187, 2, 5, 183, 4, 5, 609, 3, 5),
            // TeaSeller:19; seen 1
            row(false, 30000, 100, 60, 2, 739, 20, 1),
            // ThessaliasClothes:25; 2001 10, seen 1, upstream 1
            row(false, 30000, 100, 55, 3, 182, 3, 2, 15, 12, 2, 16, 10, 2, 17, 10, 2, 191, 1, 2, 194, 5, 2, 195, 3, 2, 187, 2, 2, 183, 4, 2, 200, 5, 2, 807, 3, 2, 808, 3, 5),
            // Valaine:17; 2001 4
            row(true, 60000, 130, 40, 3, 229, 2, 20, 230, 1, 20, 248, 1, 50, 120, 1, 200),
            // VarrockSwords:17; 2001 18
            row(false, 30000, 100, 60, 2, 66, 5, 2, 1, 4, 4, 67, 4, 8, 424, 3, 20, 68, 3, 60, 69, 2, 240, 70, 4, 2, 71, 3, 4, 72, 3, 8, 425, 2, 20, 73, 2, 60, 74, 1, 240, 62, 10, 2, 28, 6, 4, 63, 5, 8, 423, 4, 20, 64, 3, 60, 65, 2, 240),
            // WaynesChains:45, WaynesChains:50; 2001 12
            row(false, 25000, 100, 65, 1, 113, 3, 4, 7, 2, 6, 114, 1, 40, 431, 1, 50, 115, 1, 70, 116, 1, 180),
            // WydinsGrocery:101; 2001 10
            row(false, 12500, 100, 70, 1, 136, 3, 2, 133, 1, 2, 18, 3, 2, 249, 3, 2, 236, 1, 2, 138, 0, 2, 337, 1, 2, 319, 3, 2, 320, 3, 2, 348, 1, 2),
            // WydinsGrocery:105; 2001 10
            row(false, 12500, 100, 70, 1, 136, 1, 2, 133, 1, 2, 18, 3, 2, 249, 3, 2, 236, 1, 2, 138, 0, 2, 337, 1, 2, 319, 3, 2, 320, 3, 2, 348, 1, 2),
            // ZaffsStaffs:52; 2001 6, upstream 1
            row(false, 30000, 100, 55, 2, 614, 5, 5, 100, 5, 2, 198, 5, 4, 101, 2, 20, 102, 2, 20, 103, 2, 20, 197, 2, 20),
            // ZaffsStaffs:55; 2001 6
            row(false, 30000, 100, 55, 2, 100, 5, 2, 198, 5, 4, 101, 2, 20, 102, 2, 20, 103, 2, 20, 197, 2, 20),
            // ZamboRum:17; 2001 1, seen 2
            row(false, 25000, 100, 70, 2, 193, 3, 2, 318, 3, 2, 142, 1, 300),
            // ZekeScimitars:18; 2001 4
            row(false, 25000, 100, 55, 2, 82, 5, 2, 83, 3, 4, 84, 2, 12, 85, 1, 80),
            // Zenesha:17; upstream 5
            row(false, 30000, 100, 60, 2, 308, 3, 5, 312, 1, 5, 309, 1, 5, 313, 1, 5, 310, 1, 5)
    );

    /**
     * The periods of a shop defined with this header and base stock, in its order: from the row with the same stock
     * (ids and amounts), else the same ids, else the same first item, each item the row lacks at the rate's whole
     * cycles; null for a shop no row has, which stays on upstream's event.
     */
    static int[] of(boolean general, int rate, int buy, int sell, int price, int[] ids, int[] amounts) {
        Row match = null;
        for (int pass = 0; pass < 3 && match == null; pass++) {
            for (Row r : ROWS) {
                if (r.header(general, rate, buy, sell, price) && matches(r, ids, amounts, pass)) {
                    match = r;
                    break;
                }
            }
        }
        if (match == null) {
            return null;
        }
        int own = Math.max(1, (rate + 6399) / 6400);
        int[] cycles = new int[ids.length];
        for (int i = 0; i < ids.length; i++) {
            int c = match.cycles(ids[i]);
            cycles[i] = c > 0 ? c : own;
        }
        return cycles;
    }

    private static boolean matches(Row r, int[] ids, int[] amounts, int pass) {
        if (ids.length == 0) {
            return false;
        }
        if (pass == 2) {
            return r.stock[0] == ids[0];
        }
        if (r.count() != ids.length) {
            return false;
        }
        for (int i = 0; i < ids.length; i++) {
            if (r.stock[3 * i] != ids[i] || (pass == 0 && r.stock[3 * i + 1] != amounts[i])) {
                return false;
            }
        }
        return true;
    }
}
