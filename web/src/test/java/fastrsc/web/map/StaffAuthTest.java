package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/**
 * The map's sessions over a stand-in for the admin API's store: sign-ins, a session outliving the service, expiry,
 * revocation, the logout, and tokens it never handed out.
 */
class StaffAuthTest {

    private long now = 1_000_000;
    private final FakeSessions api = new FakeSessions(() -> now).staff("Kestrel", 3, "Moderator");
    private final List<String> ended = new ArrayList<>();
    private final List<String> rescoped = new ArrayList<>();
    private final StaffAuth auth = new StaffAuth(api, () -> now, ended::add);

    {
        auth.onRescope(rescoped::add);
    }

    private StaffAuth.Session login(StaffAuth a) {
        return Objects.requireNonNull(a.adopt(api.start("Kestrel", "Mozilla/5.0")));
    }

    @Test
    void aSignInStartsASessionOfANewTokenAndTheLogoutEndsIt() {
        StaffAuth.Session s = login(auth);
        assertTrue(s.token().matches("[A-Za-z0-9_-]{43}"), s.token());
        assertNotEquals(s.login().session(), s.token(), "the cookie names nothing the audit log does");
        assertEquals(List.of("Mozilla/5.0"), api.userAgents);
        assertNotEquals(s.token(), login(auth).token(), "every sign-in a new token");
        assertSame(s, auth.session(s.token()));
        auth.logout(s.token());
        assertNull(auth.session(s.token()));
        assertEquals(List.of("s1 logout"), api.ends);
        assertEquals(List.of(s.token()), ended);
        auth.logout(s.token());
        assertEquals(1, api.ends.size(), "a session ends once");
        assertEquals(1, api.live(), "the other login's session stays");
    }

    @Test
    void aSessionOutlivesTheServiceThatStartedIt() {
        StaffAuth.Session s = login(auth);
        auth.stop();
        assertEquals(List.of(), api.ends, "a stop ends no session");
        StaffAuth next = new StaffAuth(api, () -> now, t -> {});
        StaffAuth.Session again = next.session(s.token());
        assertNotNull(again, "the next service takes the cookie");
        assertEquals("Kestrel", again.login().username());
        assertTrue(again.login().staff());
        assertEquals(s.login().session(), again.login().session());
    }

    @Test
    void eachAskingRenewsTheSessionUntilItIsUnusedTooLong() {
        long t0 = now;
        StaffAuth.Session s = login(auth);
        assertEquals(t0 + FakeSessions.IDLE, s.expiresMs());
        now += StaffAuth.CHECKED_MS - 1;
        assertEquals(t0 + FakeSessions.IDLE, auth.session(s.token()).expiresMs(), "the last answer, for a while");
        now += Duration.ofDays(20).toMillis();
        assertEquals(now + FakeSessions.IDLE, auth.session(s.token()).expiresMs(), "asked again, and renewed");
        auth.mapped(s, Long.MAX_VALUE);
        now += FakeSessions.IDLE;
        auth.revalidate();
        assertNull(auth.session(s.token()), "unused past its end");
        assertEquals(List.of(s.token()), ended, "its map links are ended");
    }

    @Test
    void aSessionTheApiRevokedEndsAtTheNextTokenAndAtTheNextCheckOfALiveOne() {
        StaffAuth.Session watching = login(auth);
        auth.mapped(watching, Long.MAX_VALUE);
        api.revoke("Kestrel");
        assertSame(watching, auth.session(watching.token()), "believed for a while");
        assertNull(auth.checked(watching.token()), "a new map token asks the API");
        assertEquals(List.of(watching.token()), ended);

        StaffAuth.Session open = login(auth);
        auth.mapped(open, Long.MAX_VALUE);
        api.revoke("Kestrel");
        auth.revalidate();
        assertEquals(List.of(watching.token(), open.token()), ended, "a demoted moderator's map links end");
        assertNull(auth.session(open.token()));
    }

    @Test
    void aSessionAnsweredForInAnotherScopeStaysAndHasItsLinksRescoped() {
        StaffAuth.Session s = login(auth);
        auth.mapped(s, Long.MAX_VALUE);
        api.demote("Kestrel");
        auth.revalidate();
        assertEquals(List.of(s.token()), rescoped, "its map links open again in the new scope");
        assertEquals(List.of(), ended, "the session did not end");
        StaffAuth.Session after = auth.session(s.token());
        assertSame(s, after, "the session stays");
        assertFalse(after.login().staff(), "a player's now");
        auth.revalidate();
        assertEquals(1, rescoped.size(), "the same scope again rescopes nothing");
    }

    @Test
    void aStaffMemberMovedToAnotherStaffGroupHasItsLinksRescoped() {
        StaffAuth.Session s = login(auth);
        auth.mapped(s, Long.MAX_VALUE);
        api.regroup("Kestrel", fastrsc.server.staff.StaffRules.PLAYER_MOD, "Player Moderator");
        auth.revalidate();
        assertEquals(List.of(s.token()), rescoped, "an Admin's view no more: its private lines and inventories");
        StaffAuth.Session after = auth.session(s.token());
        assertSame(s, after, "the session stays");
        assertTrue(after.login().staff(), "still staff's");
        assertFalse(after.login().reads().pms());
        assertFalse(after.login().reads().details());
        auth.revalidate();
        assertEquals(1, rescoped.size(), "the same scope again rescopes nothing");
    }

    @Test
    void aTokenItNeverHandedOutIsNoSessionAndIsAskedOfTheApiOnce() {
        assertNull(auth.session("garbage"));
        assertNull(auth.session(""));
        assertNull(auth.checked("not;a;token"));
        assertEquals(0, api.resolves, "a token that cannot be one is asked of no one");
        assertTrue(auth.refused("garbage"));
        String madeUp = "A".repeat(43);
        assertNull(auth.session(madeUp));
        assertNull(auth.session(madeUp));
        assertNull(auth.checked(madeUp));
        assertEquals(1, api.resolves, "remembered as no session's");
        assertTrue(auth.refused(madeUp));
        assertFalse(auth.refused(null));
    }

    @Test
    void whileTheApiIsAwayASessionIsKeptForAWhileAndNoCookieIsRefused() {
        StaffAuth.Session s = login(auth);
        auth.mapped(s, Long.MAX_VALUE);
        api.down = true;
        now += StaffAuth.CHECKED_MS;
        assertSame(s, auth.session(s.token()), "the last answer stands");
        assertSame(s, auth.checked(s.token()));
        now += api.heldWhileUnreachable().toMillis() - StaffAuth.CHECKED_MS;
        auth.revalidate();
        assertNull(auth.session(s.token()), "for a while only");
        assertEquals(List.of(s.token()), ended, "its map links are ended");
        String other = "B".repeat(43);
        assertNull(auth.session(other));
        assertFalse(auth.refused(other), "the cookie is kept for when the API is back");
    }

    @Test
    void anIdleSessionAnsweredForJustBeforeTheApiWentAwayIsKeptWhileItIsHeld() {
        StaffAuth.Session s = login(auth);
        api.down = true;
        now += StaffAuth.CHECKED_MS;
        assertSame(s, auth.session(s.token()), "answered for as the API went away, no map token live: held");
        auth.sweep();
        assertSame(s, auth.session(s.token()), "and kept by the sweep while it is");
        now += api.heldWhileUnreachable().toMillis();
        auth.sweep();
        assertNull(auth.session(s.token()), "forgotten once it is held no more");
    }

    @Test
    void loginsThatHoldASessionToItsEndKeepItWhileTheyCannotBeAsked() {
        api.held = StaffLogins.UNTIL_ITS_END;
        StaffAuth held = new StaffAuth(api, () -> now, ended::add);
        StaffAuth.Session s = login(held);
        held.mapped(s, now + 15_001);
        api.down = true;
        now += 15_000;
        held.revalidate();
        now += Duration.ofDays(20).toMillis();
        held.sweep();
        held.revalidate();
        assertSame(s, held.session(s.token()), "days into the outage");
        assertSame(s, held.checked(s.token()), "and at a new map token");
        assertEquals(List.of(), ended);
        held.sweep();
        assertSame(s, held.session(s.token()), "with no map token live too");
        now = s.expiresMs();
        assertNull(held.session(s.token()), "until its end");
        assertEquals(List.of(s.token()), ended);
    }

    @Test
    void aSessionNotAnsweredForLatelyWhenTheLoginsWentAwayIsNotHeldWhateverTheirHold() {
        api.held = StaffLogins.UNTIL_ITS_END;
        StaffAuth held = new StaffAuth(api, () -> now, ended::add);
        StaffAuth.Session s = login(held);
        now += Duration.ofMinutes(10).toMillis();
        api.revoke("Kestrel");
        api.down = true;
        assertNull(held.session(s.token()), "it may have been revoked while no one asked: not served");
        assertTrue(held.check(s.token()).unknown(), "nor logged out: it cannot be told");
        assertFalse(held.refused(s.token()), "its cookie kept");
    }

    @Test
    void aLogoutTheApiCouldNotTakeIsOfferedAgain() {
        StaffAuth.Session s = login(auth);
        api.endsDown = true;
        auth.logout(s.token());
        assertNull(auth.session(s.token()), "ended here at once, though the API holds it still");
        assertEquals(List.of(), api.ends);
        auth.sweep();
        assertEquals(List.of(), api.ends);
        api.endsDown = false;
        auth.sweep();
        assertEquals(List.of("s1 logout"), api.ends);
        auth.sweep();
        assertEquals(1, api.ends.size(), "once");
    }

    @Test
    void aLogoutNeedsNoAnswerForTheTokenFirst() {
        StaffAuth.Session s = login(auth);
        StaffAuth next = new StaffAuth(api, () -> now, t -> {});
        api.endsDown = true;
        next.logout(s.token());
        assertTrue(next.refused(s.token()), "no session here while the API has not taken it");
        assertNull(next.checked(s.token()));
        api.endsDown = false;
        next.sweep();
        assertEquals(List.of("s1 logout"), api.ends);
        assertEquals(0, api.live());
    }

    /** A logout while the API's answer for the token is on its way: the answer does not bring the session back. */
    @Test
    void aSessionEndedWhileItsAnswerWasOnItsWayStaysEnded() {
        StaffAuth.Session s = login(auth);
        Runnable[] meanwhile = {() -> {}};
        StaffAuth racing = new StaffAuth(
                new StaffLogins() {
                    @Override
                    public @Nullable Live resolve(String token) throws java.io.IOException {
                        Live live = api.resolve(token);
                        meanwhile[0].run();
                        return live;
                    }

                    @Override
                    public void logout(String token) throws java.io.IOException {
                        api.logout(token);
                    }
                },
                () -> now,
                ended::add);
        meanwhile[0] = () -> racing.logout(s.token());
        assertNull(racing.checked(s.token()));
        assertTrue(racing.sessions().isEmpty());
        meanwhile[0] = () -> {};
        assertNull(racing.checked(s.token()));
        assertEquals(List.of("s1 logout"), api.ends);
    }

    /** Many askers of one token at once: one call to the API. */
    @Test
    void askersOfOneTokenShareOneCall() throws Exception {
        StaffAuth.Session s = login(auth);
        CountDownLatch release = new CountDownLatch(1);
        AtomicInteger calls = new AtomicInteger();
        StaffAuth shared = new StaffAuth(
                new StaffLogins() {
                    @Override
                    public @Nullable Live resolve(String token) throws java.io.IOException {
                        calls.incrementAndGet();
                        try {
                            release.await(10, TimeUnit.SECONDS);
                        } catch (InterruptedException e) {
                            Thread.currentThread().interrupt();
                        }
                        return api.resolve(token);
                    }

                    @Override
                    public void logout(String token) {}
                },
                () -> now,
                t -> {});
        try (ExecutorService pool = Executors.newVirtualThreadPerTaskExecutor()) {
            List<Future<StaffAuth.@Nullable Session>> got = new ArrayList<>();
            for (int i = 0; i < 8; i++) {
                got.add(pool.submit(() -> shared.checked(s.token())));
            }
            Thread.sleep(200);
            release.countDown();
            for (Future<StaffAuth.@Nullable Session> f : got) {
                assertNotNull(f.get(10, TimeUnit.SECONDS));
            }
        }
        assertTrue(calls.get() < 8, "asked " + calls.get() + " times");
    }

    @Test
    void noSignInIsKeptOnceTheServiceStops() {
        auth.stop();
        assertNull(auth.adopt(api.start("Kestrel", "")));
        assertTrue(auth.sessions().isEmpty());
    }
}
