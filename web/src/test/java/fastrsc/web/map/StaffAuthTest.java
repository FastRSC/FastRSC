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
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicInteger;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/**
 * The map's sessions over a stand-in for the admin API's store: logins, guesses, a session outliving the service,
 * expiry, revocation, the logout, and tokens it never handed out.
 */
class StaffAuthTest {

    private long now = 1_000_000;
    private final FakeSessions api = new FakeSessions(() -> now).staff("Kestrel", "hunter22", 3, "Moderator");
    private final List<String> ended = new ArrayList<>();
    private final StaffAuth auth = new StaffAuth(api, () -> now, ended::add);

    private StaffAuth.Session login(StaffAuth a) {
        return Objects.requireNonNull(
                a.login("Kestrel", "hunter22", "10.0.0.1", "Mozilla/5.0").session());
    }

    @Test
    void aLoginStartsASessionOfANewTokenAndTheLogoutEndsIt() {
        StaffAuth.Session s = login(auth);
        assertTrue(s.token().matches("[A-Za-z0-9_-]{43}"), s.token());
        assertNotEquals(s.login().session(), s.token(), "the cookie names nothing the audit log does");
        assertEquals(List.of("Mozilla/5.0"), api.userAgents);
        assertNotEquals(s.token(), login(auth).token(), "every login a new token");
        assertSame(s, auth.session(s.token()));
        assertEquals(
                StaffAuth.Outcome.DENIED,
                auth.login("Kestrel", "wrong", "10.0.0.1", null).outcome());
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
        auth.opened(s);
        now += FakeSessions.IDLE;
        auth.revalidate();
        assertNull(auth.session(s.token()), "unused past its end");
        assertEquals(List.of(s.token()), ended, "its sockets are closed");
    }

    @Test
    void aSessionTheApiRevokedEndsAtTheNextSocketAndAtTheNextCheckOfAnOpenOne() {
        StaffAuth.Session watching = login(auth);
        auth.opened(watching);
        api.revoke("Kestrel");
        assertSame(watching, auth.session(watching.token()), "believed for a while");
        assertNull(auth.checked(watching.token()), "a new socket asks the API");
        assertEquals(List.of(watching.token()), ended);

        StaffAuth.Session open = login(auth);
        auth.opened(open);
        api.revoke("Kestrel");
        auth.revalidate();
        assertEquals(List.of(watching.token(), open.token()), ended, "a demoted moderator's socket closes");
        assertNull(auth.session(open.token()));
    }

    @Test
    void aSessionAnsweredForInAnotherScopeStaysAndHasItsSocketsReopened() {
        StaffAuth.Session s = login(auth);
        auth.opened(s);
        api.demote("Kestrel");
        auth.revalidate();
        assertEquals(List.of(s.token()), ended, "its sockets are closed, to open again in the new scope");
        StaffAuth.Session after = auth.session(s.token());
        assertSame(s, after, "the session stays");
        assertFalse(after.login().staff(), "a player's now");
        auth.revalidate();
        assertEquals(1, ended.size(), "the same scope again closes nothing");
    }

    @Test
    void aStaffMemberMovedToAnotherStaffGroupHasItsSocketsReopenedInItsScope() {
        StaffAuth.Session s = login(auth);
        auth.opened(s);
        api.regroup("Kestrel", fastrsc.server.staff.StaffRules.PLAYER_MOD, "Player Moderator");
        auth.revalidate();
        assertEquals(List.of(s.token()), ended, "an Admin's view no more: its private lines and inventories");
        StaffAuth.Session after = auth.session(s.token());
        assertSame(s, after, "the session stays");
        assertTrue(after.login().staff(), "still staff's");
        assertFalse(after.login().reads().pms());
        assertFalse(after.login().reads().details());
        auth.revalidate();
        assertEquals(1, ended.size(), "the same scope again closes nothing");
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
        auth.opened(s);
        api.down = true;
        now += StaffAuth.CHECKED_MS;
        assertSame(s, auth.session(s.token()), "the last answer stands");
        assertSame(s, auth.checked(s.token()));
        now += api.heldWhileUnreachable().toMillis() - StaffAuth.CHECKED_MS;
        auth.revalidate();
        assertNull(auth.session(s.token()), "for a while only");
        assertEquals(List.of(s.token()), ended, "its sockets are closed");
        String other = "B".repeat(43);
        assertNull(auth.session(other));
        assertFalse(auth.refused(other), "the cookie is kept for when the API is back");
        assertEquals(
                StaffAuth.Outcome.UNREACHABLE,
                auth.login("Kestrel", "hunter22", "10.0.0.4", null).outcome());
    }

    @Test
    void anIdleSessionAnsweredForJustBeforeTheApiWentAwayIsKeptWhileItIsHeld() {
        StaffAuth.Session s = login(auth);
        api.down = true;
        now += StaffAuth.CHECKED_MS;
        assertSame(s, auth.session(s.token()), "answered for as the API went away, no socket open: held");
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
        held.opened(s);
        api.down = true;
        now += 15_000;
        held.revalidate();
        now += Duration.ofDays(20).toMillis();
        held.sweep();
        held.revalidate();
        assertSame(s, held.session(s.token()), "days into the outage");
        assertSame(s, held.checked(s.token()), "and at a new socket");
        assertEquals(List.of(), ended);
        held.closed(s);
        held.sweep();
        assertSame(s, held.session(s.token()), "with no socket open too");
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
    void anAddressWhoseWrongLoginsAllLapsedIsForgottenAndPastTheCapTheRestShareOneCount() {
        auth.login("Kestrel", "wrong", "10.0.0.5", null);
        auth.login("Kestrel", "wrong", "10.0.0.6", null);
        assertEquals(2, auth.guessers());
        now += StaffAuth.GUESS_WINDOW_MS / 2;
        auth.login("Kestrel", "wrong", "10.0.0.6", null);
        now += StaffAuth.GUESS_WINDOW_MS / 2 + 1;
        auth.sweep();
        assertEquals(1, auth.guessers(), "10.0.0.5's guess lapsed; 10.0.0.6 guessed since");
        now += StaffAuth.GUESS_WINDOW_MS;
        auth.sweep();
        assertEquals(0, auth.guessers());

        for (int i = 0; i < StaffAuth.GUESSES; i++) {
            auth.login("Kestrel", "wrong" + i, "10.0.0.7", null);
        }
        for (int i = 0; i < StaffAuth.MAX_GUESSERS; i++) {
            auth.login("Kestrel", "wrong", "10." + (1 + (i >> 16)) + "." + ((i >> 8) & 255) + "." + (i & 255), null);
        }
        assertEquals(StaffAuth.MAX_GUESSERS + 1, auth.guessers(), "every address past the cap counted as one");
        assertEquals(
                StaffAuth.Outcome.TOO_MANY_GUESSES,
                auth.login("Kestrel", "hunter22", "10.0.0.7", null).outcome(),
                "no address's count forgotten for the flood");
        for (int i = 1; i < StaffAuth.GUESSES; i++) {
            auth.login("Kestrel", "wrong", "10.200.0." + i, null);
        }
        assertEquals(
                StaffAuth.Outcome.TOO_MANY_GUESSES,
                auth.login("Kestrel", "hunter22", "10.201.0.1", null).outcome(),
                "the addresses past the cap share ten guesses");
        now += StaffAuth.GUESS_WINDOW_MS + 1;
        auth.sweep();
        assertEquals(0, auth.guessers(), "all lapsed");
        assertEquals(StaffAuth.Outcome.IN, auth.login("Kestrel", "hunter22", "10.201.0.1", null).outcome());
    }

    @Test
    void tenWrongLoginsFromAnAddressStopItForFiveMinutes() {
        for (int i = 0; i < StaffAuth.GUESSES; i++) {
            assertEquals(
                    StaffAuth.Outcome.DENIED,
                    auth.login("Kestrel", "wrong" + i, "10.0.0.2", null).outcome());
        }
        int asked = api.logins;
        assertEquals(
                StaffAuth.Outcome.TOO_MANY_GUESSES,
                auth.login("Kestrel", "hunter22", "10.0.0.2", null).outcome());
        assertEquals(asked, api.logins, "the admin API is not asked");
        assertEquals(
                StaffAuth.Outcome.IN,
                auth.login("Kestrel", "hunter22", "10.0.0.3", null).outcome(),
                "another address");
        now += StaffAuth.GUESS_WINDOW_MS + 1;
        assertEquals(
                StaffAuth.Outcome.IN,
                auth.login("Kestrel", "hunter22", "10.0.0.2", null).outcome());
    }

    /** Every login of a burst counts before its check: the eleventh is refused while the first ten are still asked. */
    @Test
    void aBurstOfLoginsCannotOutrunTheCount() throws Exception {
        CountDownLatch release = new CountDownLatch(1);
        AtomicInteger asked = new AtomicInteger();
        StaffLogins slow = new StaffLogins() {
            @Override
            public @Nullable Started login(String name, String password, String peer, String userAgent) {
                asked.incrementAndGet();
                try {
                    release.await(10, TimeUnit.SECONDS);
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                }
                return null;
            }

            @Override
            public @Nullable Live resolve(String token) {
                return null;
            }

            @Override
            public void logout(String token) {}
        };
        StaffAuth burst = new StaffAuth(slow, () -> now, t -> {});
        try (ExecutorService pool = Executors.newVirtualThreadPerTaskExecutor()) {
            List<Future<StaffAuth.Outcome>> outcomes = new ArrayList<>();
            for (int i = 0; i < 15; i++) {
                outcomes.add(pool.submit(
                        () -> burst.login("Kestrel", "guess", "10.0.0.9", null).outcome()));
            }
            int refused = 0;
            for (Future<StaffAuth.Outcome> f : outcomes) {
                try {
                    if (f.get(200, TimeUnit.MILLISECONDS) == StaffAuth.Outcome.TOO_MANY_GUESSES) {
                        refused++;
                    }
                } catch (TimeoutException e) {
                    // still being asked
                }
            }
            assertEquals(5, refused);
            assertEquals(StaffAuth.GUESSES, asked.get());
            release.countDown();
        }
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
                    public @Nullable Started login(String name, String password, String peer, String userAgent) {
                        return null;
                    }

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
                    public @Nullable Started login(String name, String password, String peer, String userAgent) {
                        return null;
                    }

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
    void noLoginIsTakenOnceTheServiceStops() {
        auth.stop();
        assertEquals(
                StaffAuth.Outcome.UNREACHABLE,
                auth.login("Kestrel", "hunter22", "a", null).outcome());
        assertEquals(0, api.logins);
    }
}
