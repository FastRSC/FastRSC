package fastrsc.web.map;

import jakarta.servlet.Filter;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import java.util.Collections;
import java.util.Enumeration;
import openrsc.livemap.SameOrigin;
import org.jspecify.annotations.Nullable;
import org.springframework.boot.web.servlet.FilterRegistrationBean;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Import;
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer;
import org.springframework.web.socket.config.annotation.WebSocketConfigurer;

/**
 * The service's web wiring apart from the map's assets and the staff login: the write guard, the stream socket and
 * the Play now page. It needs the {@link MapSettings}, {@link WorldHub} and {@link PageSocket} as beans.
 */
@Configuration(proxyBeanMethods = false)
@Import(PlayEndpoints.class)
class MapWeb {

    @Bean
    WriteGuard writeGuard() {
        return new WriteGuard();
    }

    @Bean
    WebMvcConfigurer playClientFiles(MapSettings settings) {
        return PlayEndpoints.clientFiles(settings);
    }

    @Bean
    WebSocketConfigurer mapSocket(PageSocket stream) {
        return registry -> registry.addHandler(stream, "/api/ws")
                .setAllowedOriginPatterns("*")
                .addInterceptors(new SameOrigin(), stream.handshake());
    }

    /**
     * Hides the extensions a browser offers for the map's socket, so the server takes up none, permessage-deflate
     * among them: the map's frames are deflated once for all their viewers ({@link WorldHub}), and the socket's would
     * deflate each again for each viewer. The servlet container takes up its own extensions whatever the handshake
     * selects, so the offer is hidden from it.
     */
    @Bean
    FilterRegistrationBean<Filter> uncompressedSocket() {
        FilterRegistrationBean<Filter> f = new FilterRegistrationBean<>((request, response, chain) -> chain.doFilter(
                new HttpServletRequestWrapper((HttpServletRequest) request) {
                    @Override
                    public @Nullable String getHeader(String name) {
                        return EXTENSIONS.equalsIgnoreCase(name) ? null : super.getHeader(name);
                    }

                    @Override
                    public Enumeration<String> getHeaders(String name) {
                        return EXTENSIONS.equalsIgnoreCase(name)
                                ? Collections.emptyEnumeration()
                                : super.getHeaders(name);
                    }

                    @Override
                    public Enumeration<String> getHeaderNames() {
                        return Collections.enumeration(Collections.list(super.getHeaderNames()).stream()
                                .filter(n -> !EXTENSIONS.equalsIgnoreCase(n))
                                .toList());
                    }
                },
                response));
        f.addUrlPatterns("/api/ws");
        return f;
    }

    private static final String EXTENSIONS = "Sec-WebSocket-Extensions";
}
