package fastrsc.web.map;

import java.io.IOException;
import java.util.List;
import org.jspecify.annotations.Nullable;
import org.springframework.core.io.Resource;
import org.springframework.web.servlet.config.annotation.ResourceHandlerRegistry;
import org.springframework.web.servlet.config.annotation.ViewControllerRegistry;
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer;
import org.springframework.web.servlet.resource.PathResourceResolver;

/**
 * Serves each host page ({@link MapService.HostPage}): its files under its path, and its {@code index.html} at the
 * path itself and for any path below it that names no file and has no extension, so that each of the page's own routes
 * loads it. The root page serves its {@code index.html}, its {@code /assets/} and its routes, nothing more; its path,
 * {@code /}, is the host's. {@link CachePolicy} says how long each answer is kept.
 */
final class HostPages implements WebMvcConfigurer {

    private final List<MapService.HostPage> pages;

    HostPages(List<MapService.HostPage> pages) {
        this.pages = pages;
    }

    @Override
    public void addResourceHandlers(ResourceHandlerRegistry registry) {
        for (MapService.HostPage p : pages) {
            if (p.root()) {
                registry.addResourceHandler("/assets/**")
                        .addResourceLocations(p.location() + "assets/")
                        .resourceChain(false)
                        .addResolver(new PathResourceResolver());
                registry.addResourceHandler("/index.html")
                        .addResourceLocations(p.location())
                        .resourceChain(false)
                        .addResolver(new PathResourceResolver());
                continue;
            }
            registry.addResourceHandler(p.path() + "/**")
                    .addResourceLocations(p.location())
                    .resourceChain(false)
                    .addResolver(new OrIndex());
        }
    }

    @Override
    public void addViewControllers(ViewControllerRegistry registry) {
        for (MapService.HostPage p : pages) {
            if (p.root()) {
                for (String r : p.routes()) {
                    registry.addViewController(r).setViewName("forward:/index.html");
                }
                continue;
            }
            // The resource handler takes no empty path within it: the page's own path is its index's.
            registry.addViewController(p.path()).setViewName("forward:" + p.path() + "/index.html");
            registry.addViewController(p.path() + "/").setViewName("forward:" + p.path() + "/index.html");
        }
    }

    /**
     * A file of the location, or its {@code index.html} for a path outside {@code assets/} whose last segment has no
     * extension: a file missing from {@code assets/}, kept for good when found, is never the page.
     */
    private static final class OrIndex extends PathResourceResolver {

        @Override
        protected @Nullable Resource getResource(String resourcePath, Resource location) throws IOException {
            Resource r = super.getResource(resourcePath, location);
            if (r != null) {
                return r;
            }
            String last = resourcePath.substring(resourcePath.lastIndexOf('/') + 1);
            return last.contains(".") || resourcePath.startsWith("assets/")
                    ? null
                    : super.getResource("index.html", location);
        }
    }
}
