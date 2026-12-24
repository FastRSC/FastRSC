package fastrsc.web;

import jakarta.servlet.http.HttpServletRequest;
import java.util.List;
import org.springframework.stereotype.Controller;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.servlet.ModelAndView;
import org.springframework.web.servlet.view.RedirectView;

/**
 * The website's root, {@code /}: the home page (web/frontend's {@code home}, {@link WebMain#PAGES}), and its routes
 * ({@link #ROUTES}). A link to the map made when the map was at the root ({@code /?world=…}) is a 302 to the map's page
 * ({@link #MAP}) with its query kept; no other query is.
 */
@Controller
class Home {

    /** Where the world map's page is served (WebMain.PAGES). */
    static final String MAP = "/map";

    /** The home page's own routes below {@code /}, each of which loads it: the staff pages ({@code /staff}) among them. */
    static final List<String> ROUTES = List.of(
            "/worlds",
            "/worlds/{realm}",
            "/play/{world:[0-9]+}",
            "/characters",
            "/characters/{realm}/{name}",
            "/account",
            "/login",
            "/hiscores",
            "/hiscores/{realm}",
            "/hiscores/{realm}/{name}",
            "/auctions",
            "/auctions/{realm}",
            "/bots",
            "/bots/{realm}",
            "/bots/{realm}/{name}",
            "/news",
            "/welcome",
            "/faq",
            "/rules",
            "/staff",
            "/staff/p/{name}",
            "/staff/u/{user:[0-9a-z]+}",
            "/staff/characters",
            "/staff/logins",
            "/staff/audit",
            "/staff/ips",
            "/staff/c/{realm}/{name}");

    @GetMapping("/")
    ModelAndView root(HttpServletRequest request) {
        if (request.getParameter("world") != null) {
            RedirectView map = new RedirectView(MAP + "?" + request.getQueryString(), true);
            map.setExposeModelAttributes(false);
            return new ModelAndView(map);
        }
        return new ModelAndView("forward:/index.html");
    }
}
