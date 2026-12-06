package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.ConnectException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpConnectTimeoutException;
import java.net.http.HttpHeaders;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import javax.net.ssl.SSLSession;
import org.junit.jupiter.api.Test;

/**
 * The website's calls through a restart: 502, 503, 504 and failed connections sent again after 0.5 s doubling to 4 s,
 * for up to 30 s, then the failure; a refusal at once; a call not safe to repeat sent again only when it never left.
 */
class SiteApiRetryTest {

    static final URI SITE = URI.create("https://site.example");
    static final String SITE_JSON = """
            {"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false}]}""";

    /** Time that passes only when a retry sleeps; each pause recorded. */
    static final class FakeClock implements SiteApi.Clock {
        long now = 1_000_000;
        final List<Long> pauses = new ArrayList<>();

        @Override
        public long millis() {
            return now;
        }

        @Override
        public void sleep(long millis) {
            pauses.add(millis);
            now += millis;
        }
    }

    /** An answer of {@code status} with {@code body}. */
    record Answer(int status, String body) {}

    /** Answers in order, the last one repeated; each request kept. */
    static final class FakeSite implements SiteApi.Transport {
        final Deque<Object> answers = new ArrayDeque<>();
        final List<HttpRequest> sent = new ArrayList<>();

        FakeSite then(Object answer) {
            answers.add(answer);
            return this;
        }

        @Override
        public HttpResponse<InputStream> send(HttpRequest request) throws IOException {
            sent.add(request);
            Object a = answers.size() > 1 ? answers.poll() : answers.peek();
            if (a instanceof IOException e) {
                throw e;
            }
            if (a instanceof Answer x) {
                return answer(request, x.status(), x.body());
            }
            if (a instanceof Integer status) {
                return answer(request, status, "<html>Bad gateway</html>");
            }
            return answer(request, 200, (String) a);
        }
    }

    final FakeClock clock = new FakeClock();
    final FakeSite site = new FakeSite();
    final SiteApi api = new SiteApi(SITE, SITE, site, clock);

    @Test
    void a_gateway_blip_is_ridden_out_with_doubling_pauses() throws Exception {
        site.then(502).then(503).then(504).then(new ConnectException("Connection refused")).then(502).then(SITE_JSON);

        List<SiteApi.Realm> realms = api.realms();

        assertEquals(List.of(new SiteApi.Realm("kimchi", "Kimchi", false)), realms);
        assertEquals(6, site.sent.size());
        assertEquals(List.of(500L, 1000L, 2000L, 4000L, 4000L), clock.pauses);
    }

    @Test
    void after_thirty_seconds_the_last_failure_is_said() {
        site.then(502);

        SiteApi.Failed f = assertThrows(SiteApi.Failed.class, api::worlds);

        assertEquals(502, f.status);
        assertEquals("HTTP 502", f.getMessage());
        assertEquals(List.of(500L, 1000L, 2000L, 4000L, 4000L, 4000L, 4000L, 4000L, 4000L), clock.pauses,
                "0.5 + 1 + 2 + 4 x 6 = 27.5 s; one more pause would pass 30 s");
        assertEquals(clock.pauses.size() + 1, site.sent.size());
        assertTrue(clock.pauses.stream().mapToLong(Long::longValue).sum() <= SiteApi.PATIENCE_MS);
    }

    @Test
    void a_connection_that_keeps_failing_is_said_after_the_same_time() {
        ConnectException refused = new ConnectException("Connection refused");
        site.then(refused);

        IOException e = assertThrows(IOException.class, () -> api.me("session"));

        assertSame(refused, e);
        assertEquals(10, site.sent.size());
    }

    @Test
    void a_refusal_is_said_at_once() {
        for (int status : new int[] {400, 401, 403, 404, 429, 500}) {
            FakeSite s = new FakeSite().then(status).then(SITE_JSON);
            FakeClock c = new FakeClock();
            SiteApi.Failed f = assertThrows(SiteApi.Failed.class, () -> new SiteApi(SITE, SITE, s, c).realms());
            assertEquals(status, f.status);
            assertEquals(1, s.sent.size(), status + " is not sent again");
            assertEquals(List.of(), c.pauses);
        }
    }

    @Test
    void the_websites_own_error_is_kept() {
        FakeSite s = new FakeSite().then(new Answer(400, """
                {"error":"expired_token","message":"the code lapsed"}"""));
        SiteApi.Failed f = assertThrows(SiteApi.Failed.class, () -> new SiteApi(SITE, SITE, s, clock).poll("dc"));
        assertEquals("expired_token", f.code);
        assertEquals("the code lapsed", f.getMessage());
        assertEquals(1, s.sent.size());
    }

    @Test
    void a_device_code_or_its_poll_is_not_sent_again_once_the_website_may_have_seen_it() {
        FakeSite gateway = new FakeSite().then(502).then("""
                {"deviceCode":"dc","userCode":"ABCD-EFGH","interval":1,"expiresIn":600}""");
        assertThrows(SiteApi.Failed.class, () -> new SiteApi(SITE, SITE, gateway, clock).device("pc"));
        assertEquals(1, gateway.sent.size(), "a 502 may come after the website issued a code");

        FakeSite reset = new FakeSite().then(new IOException("Connection reset")).then("""
                {"token":"t","session":{"label":"pc"}}""");
        assertThrows(IOException.class, () -> new SiteApi(SITE, SITE, reset, clock).poll("dc"));
        assertEquals(1, reset.sent.size(), "a reset may come after the website spent the code");
        assertEquals(List.of(), clock.pauses);
    }

    @Test
    void a_device_code_or_its_poll_is_sent_again_when_it_never_left() throws Exception {
        FakeSite refused = new FakeSite().then(new ConnectException("Connection refused")).then("""
                {"deviceCode":"dc","userCode":"ABCD-EFGH","interval":1,"expiresIn":600}""");
        assertEquals("ABCD-EFGH", new SiteApi(SITE, SITE, refused, clock).device("pc").userCode());
        assertEquals(2, refused.sent.size());

        FakeSite timedOut = new FakeSite().then(new HttpConnectTimeoutException("connect timed out")).then("""
                {"token":"t","session":{"label":"pc"}}""");
        assertEquals("t", new SiteApi(SITE, SITE, timedOut, clock).poll("dc").token());
        assertEquals(2, timedOut.sent.size());
        assertEquals(List.of(500L, 500L), clock.pauses);
    }

    @Test
    void a_read_whose_connection_broke_is_sent_again() throws Exception {
        site.then(new IOException("HTTP/1.1 header parser received no bytes")).then(SITE_JSON);
        assertEquals(1, api.realms().size());
        assertEquals(2, site.sent.size());
    }

    @Test
    void sign_out_is_sent_again_through_a_restart() throws Exception {
        site.then(503).then("{}");
        api.signOut("session");
        assertEquals(2, site.sent.size());
        assertEquals(List.of("Bearer session"), site.sent.get(1).headers().allValues("Authorization"));
    }

    static HttpResponse<InputStream> answer(HttpRequest request, int status, String body) {
        return new HttpResponse<>() {
            @Override
            public int statusCode() {
                return status;
            }

            @Override
            public HttpRequest request() {
                return request;
            }

            @Override
            public Optional<HttpResponse<InputStream>> previousResponse() {
                return Optional.empty();
            }

            @Override
            public HttpHeaders headers() {
                return HttpHeaders.of(Map.of(), (a, b) -> true);
            }

            @Override
            public InputStream body() {
                return new ByteArrayInputStream(body.getBytes(StandardCharsets.UTF_8));
            }

            @Override
            public Optional<SSLSession> sslSession() {
                return Optional.empty();
            }

            @Override
            public URI uri() {
                return request.uri();
            }

            @Override
            public HttpClient.Version version() {
                return HttpClient.Version.HTTP_1_1;
            }
        };
    }
}
