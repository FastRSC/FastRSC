package fastrsc.web;

import java.util.Map;
import org.springframework.boot.web.server.MimeMappings;
import org.springframework.boot.web.server.WebServerFactoryCustomizer;
import org.springframework.boot.web.server.servlet.ConfigurableServletWebServerFactory;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.web.servlet.config.annotation.ResourceHandlerRegistry;
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer;
import org.springframework.web.servlet.resource.PathResourceResolver;

/**
 * The site's icons and its web app manifest, from the jar's {@code fastrsc/web/icons/} (tools/brand/generate writes
 * the icons): each at {@code /icons/<name>}, and {@code /favicon.ico} and {@code /manifest.webmanifest} at the root as
 * well, where a browser asks for a site's icon without being told and a manifest's scope is the whole site. None is a
 * route of the home page's ({@link Home#ROUTES}), so its page never answers for them; each is revalidated
 * ({@code CachePolicy}), as it keeps its name when it changes. The manifest is sent as {@code application/manifest+json},
 * a type the servlet container does not know by itself.
 */
@Configuration(proxyBeanMethods = false)
class SiteIcons implements WebMvcConfigurer {

    private static final String LOCATION = "classpath:/fastrsc/web/icons/";

    @Bean
    WebServerFactoryCustomizer<ConfigurableServletWebServerFactory> manifestType() {
        return factory -> factory.addMimeMappings(new MimeMappings(Map.of("webmanifest", "application/manifest+json")));
    }

    @Override
    public void addResourceHandlers(ResourceHandlerRegistry registry) {
        registry.addResourceHandler("/icons/**")
                .addResourceLocations(LOCATION)
                .resourceChain(false)
                .addResolver(new PathResourceResolver());
        // A pattern with a variable, so the path within it is the file's name (an exact pattern leaves it empty).
        registry.addResourceHandler("/{file:favicon\\.ico|manifest\\.webmanifest}")
                .addResourceLocations(LOCATION)
                .resourceChain(false)
                .addResolver(new PathResourceResolver());
    }
}
