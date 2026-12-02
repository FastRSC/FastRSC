package openrsc.nav.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.Map;
import openrsc.bot.api.container.BankSlot;
import openrsc.bot.api.container.MutableBank;
import openrsc.bot.api.container.MutableInventory;
import openrsc.bot.api.eligibility.AccountFacts;
import openrsc.bot.api.quest.MutableQuests;
import openrsc.bot.api.stats.MutableStats;
import openrsc.bot.api.stats.Skill;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.data.ItemId;
import openrsc.gamedata.data.Location;
import openrsc.gamedata.geometry.Dest;
import openrsc.gamedata.geometry.Point;
import openrsc.nav.LoadoutSpec;
import openrsc.nav.NavPolicy;
import openrsc.nav.Pathfinder;
import openrsc.nav.PlanRequest;
import openrsc.nav.PlanResult;
import openrsc.nav.RealDefs;
import openrsc.nav.Route;
import openrsc.nav.transports.Banks;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;

class NoStopBankTest {

    private static final Point IN_THE_GUILD = Point.of(559, 459);
    private static final NavPolicy ON_FOOT =
            new NavPolicy(NavPolicy.DangerAvoidance.OFF, false, false, Map.of(), false);
    private static final LoadoutSpec SWORD =
            new LoadoutSpec(List.of(new LoadoutSpec.Item(ItemId.BRONZE_LONG_SWORD, 1, 1, 1, false)), false, true);

    private static ServerData coleslaw;
    private static Pathfinder pf;

    @BeforeAll
    static void load() {
        coleslaw = RealDefs.serverData(RealDefs.COLESLAW);
        pf = RealDefs.pathfinder(RealDefs.COLESLAW);
    }

    private static AccountFacts woodcutterBanking(ItemId item) {
        MutableStats stats = new MutableStats();
        for (Skill sk : Skill.values()) {
            stats.setSkill(sk.ordinal(), 99, 99, 0);
        }
        MutableBank bank = new MutableBank();
        bank.setSlot(0, new BankSlot(0, item.id(), 1));
        bank.setSlot(1, new BankSlot(1, ItemId.COINS.id(), 50_000));
        return new AccountFacts.Snapshot(
                coleslaw,
                new MutableInventory().snapshot(),
                bank.snapshot(),
                stats.snapshot(),
                new MutableQuests().snapshot(),
                IN_THE_GUILD);
    }

    private static Route plan(AccountFacts account, Dest goal) {
        PlanResult r = pf.nav().plan(new PlanRequest(account, account.pos(), goal, SWORD, ON_FOOT));
        return assertInstanceOf(PlanResult.Planned.class, r, "plans: " + r).route();
    }

    private static Point stopOf(Route route) {
        return route.steps().stream()
                .filter(Route.BankStop.class::isInstance)
                .map(s -> ((Route.BankStop) s).bank())
                .findFirst()
                .orElseThrow(() -> new AssertionError("no bank stop: " + route.steps()));
    }

    @Test
    void aWoodcutterInTheGuildBanksAtSeersNotAtMcGruborsChest() {
        assertTrue(Location.BANK_WOODCUTTING_GUILD.existsIn(coleslaw), "Coleslaw has the chest");
        Point seers = Location.BANK_SEERS.point();

        Route back = plan(woodcutterBanking(ItemId.BRONZE_LONG_SWORD), IN_THE_GUILD);
        assertEquals(seers, stopOf(back), "a trip from the guild back to it banks at Seers: " + back.steps());

        Route any = plan(woodcutterBanking(ItemId.BRONZE_LONG_SWORD), Banks.any(coleslaw));
        assertEquals(seers, stopOf(any), "the nearest bank from the guild is Seers: " + any.steps());
    }
}
