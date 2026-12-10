package fastrsc.web.map;

import jakarta.servlet.FilterChain;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import org.springframework.web.filter.OncePerRequestFilter;

/** Names the build served now ({@link PageBuild}) on every answer under {@code /api/}, in {@link PageBuild#HEADER}. */
final class BuildHeader extends OncePerRequestFilter {

    private final PageBuild build;

    BuildHeader(PageBuild build) {
        this.build = build;
    }

    @Override
    protected boolean shouldNotFilter(HttpServletRequest request) {
        return build.value() == null
                || !request.getRequestURI().substring(request.getContextPath().length()).startsWith("/api/");
    }

    @Override
    protected void doFilterInternal(HttpServletRequest request, HttpServletResponse response, FilterChain chain)
            throws ServletException, IOException {
        response.setHeader(PageBuild.HEADER, build.value());
        chain.doFilter(request, response);
    }
}
