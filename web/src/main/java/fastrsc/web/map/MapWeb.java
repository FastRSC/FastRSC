package fastrsc.web.map;

import openrsc.livemap.SameOrigin;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Import;
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer;
import org.springframework.web.socket.config.annotation.WebSocketConfigurer;

/**
 * The service's web wiring apart from the map's assets and the staff login: the write guard, the stream socket and
 * the Play now page. It needs the {@link MapSettings}, {@link SiteWorlds} and {@link PageSocket} as beans.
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
}
