package fastrsc.tools.content;

import java.util.List;
import java.util.Locale;
import java.util.regex.Pattern;

/**
 * Which part of the game an API element belongs to, by its declaring type and member name. The first
 * rule that matches wins; a type with no rule falls back on its package.
 */
final class Areas {

    static final List<String> ORDER = List.of(
            "dialogue", "inventory/bank", "movement/teleport", "combat", "skills", "npc control",
            "scenery/world mutation", "cache/quest state", "messaging", "timing", "player state",
            "definitions/config", "ids and constants", "util", "trigger");

    private record Rule(Pattern type, Pattern member, String area) {}

    private static Rule rule(String type, String member, String area) {
        return new Rule(Pattern.compile(type), Pattern.compile(member, Pattern.CASE_INSENSITIVE), area);
    }

    private static final List<Rule> RULES = List.of(
            rule("triggers\\..*|AbstractShop|QuestInterface|MiniGameInterface|AbstractRegistrar|DefaultHandler", ".*", "trigger"),
            // The waiting and batch helpers, wherever they are declared.
            rule("Functions|RuneScript", "delay|pause|modpause|.*batch.*|ifinterrupted|isfirstinbatch|end|jump|fork", "timing"),
            rule("Functions|RuneScript", "npcsay|say|qsay|multi|mes|mez|omes|npcYell|thinkbubble|calcDelay|nodefault", "dialogue"),
            rule("Functions|RuneScript", "give|remove|ifheld|ifworn|ifbank.*|.*bankpin.*|sellinv|delinv|canReceive|openshop|displaybalance|compareItemsIds", "inventory/bank"),
            rule("Functions|RuneScript", "teleport|.*coord.*|changelevel.*|upstairs|downstairs|boundaryteleport|displayTeleportBubble|canWalk|ifblocked|npcWalkFromPlayer|boundaryTeleport", "movement/teleport"),
            rule("Functions|RuneScript", "npcattack|shoot.*|npcretreat", "combat"),
            rule("Functions|RuneScript", "advancestat|addstat|substat|healstat|isstat.*|ifstat.*|changelevel|.*playstat.*|incStat|getCurrentLevel|getMaxLevel|setCurrentLevel|isNormalLevel", "skills"),
            rule("Functions|RuneScript", "addnpc|delnpc|changenpc|ifnearvisnpc|ifnearnpc|ifnpcvisible|npcbusy|npcunbusy|.*npcstat.*", "npc control"),
            rule("Functions|RuneScript", "addobject|addloc|changeloc|delloc|changebound|.*Door.*|.*Gate.*|.*Chest.*|.*Cupboard.*|.*GenericObject.*|takeobject|delobject|ifobjectvisible|isObject|createGroundItemDelayedRemove|doTentDoor|doWallMovePlayer", "scenery/world mutation"),
            rule("Functions|RuneScript", ".*Quest.*|.*var.*|giveqp|ifqp|incQP", "cache/quest state"),
            rule("Functions|RuneScript", "random|ifrandom|inArray|concat|startsWithVowel|patchObject|getAllFields|config|ifmale|showeffect|resetGnome.*", "util"),
            rule("Menu|Option|MenuOptionListener|ChatMessage|NpcInteraction|Bubble", ".*", "dialogue"),
            rule("Item|ItemStatus|CarriedItems|Inventory|Equipment|Bank|BankPreset|ItemContainer|Shop|ShopItem|Certer.*|ItemDefinition|ItemWieldableDef", ".*", "inventory/bank"),
            rule("Point|Path|PathValidation|Area|Areas|Region|RegionManager|ViewArea|WalkToAction|.*WalkTo.*", ".*", "movement/teleport"),
            rule("Skills|Formulae|SkillCapes|EnchantedCrowns|Skill", ".*", "skills"),
            rule("Cache|Quests?|PlayerSettings", ".*", "cache/quest state"),
            rule("ActionSender|MessageType|PlayerSocial|ClanManager|PartyManager|Clan|Party|GlobalMessage", ".*", "messaging"),
            rule("PluginTask|.*Event|GameEventHandler|DelayedEvent|SingleEvent|GameTickEvent|ScriptContext|Batch", ".*", "timing"),
            rule("GameObject|GameObjectLoc|GroundItem|ItemLoc|TileValue|World", "(?!get(Player|Npc)s?$).*(Object|Item|Loc|Scenery|Bound|register|unregister|replace|spawn|Tile).*", "scenery/world mutation"),
            rule("GameObject|GameObjectLoc|GroundItem|ItemLoc|TileValue", ".*", "scenery/world mutation"),
            rule("Npc|NpcBehavior|NpcDrops|NpcDef|NpcLoc", "(?!.*(Combat|Opponent|attack|damage|Chasing|Hits)).*", "npc control"),
            rule("Mob|Npc|Player|Entity", ".*(Combat|Opponent|attack|damage|Chasing|Prayer|Hits|Duel|Kill|Ranged|Poison|Skull|retreat|Fight).*", "combat"),
            rule("Mob|Npc|Player|Entity", ".*(CarriedItems|Bank|Inventory|Equipment|Shop|Trade|Item).*", "inventory/bank"),
            rule("Mob|Npc|Player|Entity", ".*(Skills|Exp|Fatigue|Level|Stat|QuestPoints).*", "skills"),
            rule("Mob|Npc|Player|Entity", ".*(Cache|Quest|Attribute|Mini|Odyssey).*", "cache/quest state"),
            rule("Mob|Npc|Player|Entity", "(message|playerServerMessage|.*Message.*|getSocial|getClan|getParty|send.*)", "messaging"),
            rule("Mob|Npc|Player|Entity", ".*(teleport|Location|getX|getY|Walk|walk|Path|face|Range|Follow|setLocation|withinRange|Region|getLoc|isOn|Tile|Area|Sprite|Direction).*", "movement/teleport"),
            rule("Mob|Npc|Player|Entity", ".*(Menu|Option|Interaction|Talk|Npc).*", "dialogue"),
            rule("Mob|Npc|Player|Entity", ".*(Busy|Plugin|Batch|Sleep|Timer|Time|Tick|Click|click).*", "timing"),
            rule("Mob|Npc|Player|Entity", ".*", "player state"),
            rule("ServerConfiguration|Server|EntityHandler|Constants|.*Def|.*Definition|World", ".*", "definitions/config"),
            rule(".*Id|.*Ids|.*Id38|Group|Gauntlets|Spells?|Prayers?|Skillcape.*|.*Options|.*Type", ".*", "ids and constants"),
            rule("DataConversions|StringUtil|Functions|RuneScript|Either|.*Util.*", ".*", "util"));

    private Areas() {}

    static String of(String qualifiedType, String memberOrSignature, String kind) {
        String simple = simple(qualifiedType);
        int paren = memberOrSignature.indexOf('(');
        String member = paren < 0 ? memberOrSignature : memberOrSignature.substring(0, paren);
        if (kind.equals("constant")) {
            return "ids and constants";
        }
        for (Rule r : RULES) {
            if (r.type().matcher(simple).matches() && r.member().matcher(member).matches()) {
                return r.area();
            }
        }
        String pkg = qualifiedType.toLowerCase(Locale.ROOT);
        if (pkg.contains(".triggers.")) {
            return "trigger";
        }
        if (pkg.contains(".event")) {
            return "timing";
        }
        if (pkg.contains(".external.") || pkg.contains(".constants.")) {
            return "definitions/config";
        }
        return "util";
    }

    /** The type's name after its package: {@code Outer.Inner} for a nested type. */
    static String simple(String qualifiedType) {
        String[] parts = qualifiedType.split("\\.");
        StringBuilder s = new StringBuilder();
        for (String p : parts) {
            if (!p.isEmpty() && Character.isUpperCase(p.charAt(0))) {
                if (!s.isEmpty()) {
                    s.append('.');
                }
                s.append(p);
            }
        }
        String out = s.toString();
        int dot = out.lastIndexOf('.');
        return dot < 0 ? out : out.substring(dot + 1);
    }
}
