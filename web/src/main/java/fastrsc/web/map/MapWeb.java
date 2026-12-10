package fastrsc.web.map;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Import;
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer;

/**
 * The service's web wiring apart from the map's assets and the staff login: the write guard, the build header and the
 * Play now page. It needs the {@link MapSettings}, {@link SiteWorlds} and {@link PageBuild} as beans.
 */
@Configuration(proxyBeanMethods = false)
@Import(PlayEndpoints.class)
class MapWeb {

    @Bean
    WriteGuard writeGuard() {
        return new WriteGuard();
    }

    @Bean
    BuildHeader buildHeader(PageBuild build) {
        return new BuildHeader(build);
    }

    @Bean
    WebMvcConfigurer playClientFiles(MapSettings settings) {
        return PlayEndpoints.clientFiles(settings);
    }
}
