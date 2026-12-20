// How far a player's ranged attack reaches, as the server reckons it (fastrsc.server.player.Ranged): a bow's or a
// crossbow's projectile radius, else a thrown weapon's.

/** RangeUtils.BOWS, CROSSBOWS and SHORT_BOWS (RangeUtils.java:33-44). */
const BOWS = new Set([188, 189, 648, 649, 650, 651, 652, 653, 654, 655, 656, 657, 1454]);
const CROSSBOWS = new Set([59, 60, 1453]);
const SHORT_BOWS = new Set([189, 649, 651, 653, 655, 657]);
/** RangeUtils.THROWING_IDS and THROWING_DARTS (RangeUtils.java:46-105). */
const THROWING = new Set([
    1075, 1076, 1077, 1078, 1079, 1080, 1081, 1013, 1015, 1122, 1123, 1124, 1125, 1126, 1127, 1128, 1129, 1130, 1131,
    1132, 1133, 1134, 1070, 1069, 1068, 1024, 827, 1088, 1089, 1090, 1091, 1092, 1135, 1136, 1137, 1138, 1139, 1140,
]);
const DARTS = new Set([1013, 1015, 1024, 1068, 1069, 1070, 1122, 1123, 1124, 1125, 1126, 1127]);

/**
 * The tiles a ranged attack with what the player wears reaches, null when it wears no ranged weapon (the attack is then
 * melee, AttackHandler.java:92): a bow's projectile radius, a tile less for a crossbow or a short bow
 * (Player.java:3917-3921); else a thrown weapon's, four tiles for a dart and three for the rest (ThrowingEvent.java:64-72).
 * `worn` is what it wears, the first bow first (Player.java:1426-1471).
 */
export function rangedRadius(worn: readonly number[]): number | null {
    const bow = worn.find((id) => BOWS.has(id) || CROSSBOWS.has(id));
    if (bow !== undefined) return CROSSBOWS.has(bow) || SHORT_BOWS.has(bow) ? 4 : 5;
    const thrown = worn.find((id) => THROWING.has(id));
    if (thrown !== undefined) return DARTS.has(thrown) ? 4 : 3;
    return null;
}
