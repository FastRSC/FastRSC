//! What the website's servlet container and Spring MVC do with a request the connector passed on: the container's
//! own answers (`OPTIONS *`, an undecodable path, `TRACE`; CoyoteAdapter.java:555), the filters in their order, then
//! `DispatcherServlet` (DispatcherServlet.java's `doDispatch`): the handler mappings in Spring's order (the
//! request mappings, the view controllers, the resource handlers), the handler, its answer written as Spring's return
//! value handlers and message converters write it, a failure resolved as `processHandlerException` resolves it, and
//! the container's error page (StandardHostValve.java:336) answered by Spring Boot's `BasicErrorController`
//! ([`super::errors`]).

use super::connector::tomcat_page;
use super::errors;
use super::media::{self, MediaType};
use super::pattern::{PathContainer, PathPattern, Variables};
use super::request::Request;
use super::resources::Resources;
use super::response::{Response, encode};
use super::uri;
use super::websocket::Endpoint;

/// A handler's answer: what its return value is.
pub enum Reply {
    /// A `@ResponseBody` value, written with the response's status.
    Body(Body),
    /// A `ResponseEntity`.
    Entity(Entity),
    /// Nothing returned: the handler wrote the response itself.
    Written,
    /// A view `forward:<path>`.
    Forward(String),
    /// A `RedirectView` to a path of the site's (`contextRelative`), sent as a 302 to the absolute URL.
    Redirect(String),
}

/// A value Spring's message converters write.
#[derive(Clone, Debug)]
pub enum Body {
    /// Jackson's: JSON already written, sent without a length when it fits the buffer, chunked when it does not.
    Json(String),
    /// `StringHttpMessageConverter`'s: `text/plain;charset=UTF-8` unless the request asks for another type.
    Text(String),
    /// `ByteArrayHttpMessageConverter`'s: `application/octet-stream` unless the request asks for another type.
    Bytes(Vec<u8>),
}

/// A `ResponseEntity`: its status, its headers in the order given, its body.
#[derive(Clone, Debug)]
pub struct Entity {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Option<Body>,
}

impl Entity {
    pub fn new(status: u16) -> Entity {
        Entity { status, headers: Vec::new(), body: None }
    }

    pub fn header(mut self, name: &str, value: &str) -> Entity {
        self.headers.push((name.to_string(), value.to_string()));
        self
    }

    pub fn body(mut self, body: Body) -> Entity {
        self.body = Some(body);
        self
    }
}

/// Why a handler did not answer.
#[derive(Clone, Debug)]
pub enum Failure {
    /// An exception Spring's `DefaultHandlerExceptionResolver` answers: these headers added, then `sendError`
    /// (a 400 for a request it cannot bind, 404 for no handler, 405, 406, …).
    Status { status: u16, headers: Vec<(String, String)> },
    /// An exception an `@ExceptionHandler` answers with this entity (the website's `StaffErrors`).
    Entity(Entity),
    /// An exception nothing in Spring resolves: it leaves the filters, which do no more, and the container answers
    /// with this status (500, or 400 for a query Tomcat cannot read) and its error page.
    Thrown(u16),
}

impl Failure {
    pub fn status(status: u16) -> Failure {
        Failure::Status { status, headers: Vec::new() }
    }
}

/// An exception leaving a filter: the container answers with this status and its error page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thrown(pub u16);

/// A servlet filter (`OncePerRequestFilter`), run for requests whose servlet path its URL patterns match.
pub trait Filter: Send + Sync {
    fn filter(&self, req: &mut Request, res: &mut Response, chain: Chain<'_>) -> Result<(), Thrown>;
}

impl<F> Filter for F
where
    F: Fn(&mut Request, &mut Response, Chain<'_>) -> Result<(), Thrown> + Send + Sync,
{
    fn filter(&self, req: &mut Request, res: &mut Response, chain: Chain<'_>) -> Result<(), Thrown> {
        self(req, res, chain)
    }
}

/// The filters after this one, then the servlet.
pub struct Chain<'a> {
    site: &'a Site,
    rest: &'a [usize],
}

impl Chain<'_> {
    pub fn next(self, req: &mut Request, res: &mut Response) -> Result<(), Thrown> {
        match self.rest.split_first() {
            Some((&i, rest)) => self.site.filters[i].filter.filter(req, res, Chain { site: self.site, rest }),
            None => self.site.mapped(req, res),
        }
    }
}

/// A servlet's `doGet`.
pub type Get = Box<dyn Fn(&mut Request, &mut Response) -> Result<(), Thrown> + Send + Sync>;

/// A handler of a request mapping.
pub type Handler = Box<dyn Fn(&mut Request, &mut Response) -> Result<Reply, Failure> + Send + Sync>;

struct FilterEntry {
    order: i32,
    patterns: Vec<String>,
    filter: Box<dyn Filter>,
}

struct Route {
    methods: Vec<String>,
    patterns: Vec<PathPattern>,
    handler: Handler,
}

/// A view controller's view.
#[derive(Clone, Debug)]
pub enum View {
    Forward(String),
    Redirect(String),
}

struct Mapped<T> {
    pattern: PathPattern,
    /// A pattern without variables or wildcards: matched first, by the lookup path as it is.
    direct: bool,
    target: T,
}

/// The website as the container and Spring MVC serve it: its filters, request mappings, view controllers and
/// resource handlers, registered in Spring's order of registration.
pub struct Site {
    filters: Vec<FilterEntry>,
    servlets: Vec<(String, Get)>,
    routes: Vec<Route>,
    views: Vec<Mapped<View>>,
    resources: Vec<Mapped<Resources>>,
    mime: Vec<(String, String)>,
    locale: String,
    websockets: Vec<(PathPattern, Endpoint)>,
    interceptors: Vec<(Vec<PathPattern>, AfterCompletion)>,
}

/// A `HandlerInterceptor`'s `afterCompletion`, run once the handler has answered or failed.
pub type AfterCompletion = Box<dyn Fn(&Request, &Response) + Send + Sync>;

impl Default for Site {
    fn default() -> Self {
        Site::new()
    }
}

const ALLOW_ALL: &str = "GET, HEAD, POST, PUT, DELETE, OPTIONS";
/// `HttpMethod.values()` without `TRACE`, HttpOptionsHandler's answer for a mapping of any method.
const ALL_METHODS: [&str; 7] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];

impl Site {
    pub fn new() -> Site {
        Site {
            filters: Vec::new(),
            servlets: Vec::new(),
            routes: Vec::new(),
            views: Vec::new(),
            resources: Vec::new(),
            mime: Vec::new(),
            locale: "en-US".into(),
            websockets: Vec::new(),
            interceptors: Vec::new(),
        }
    }

    /// A filter of `order` (lower first; equal orders in the order added) for the servlet URL `patterns` (`/*`,
    /// `/api/*`, `/api/staff`, `*.js`).
    pub fn filter(&mut self, order: i32, patterns: &[&str], filter: impl Filter + 'static) {
        let at = self.filters.iter().position(|f| f.order > order).unwrap_or(self.filters.len());
        self.filters.insert(
            at,
            FilterEntry { order, patterns: patterns.iter().map(|p| p.to_string()).collect(), filter: Box::new(filter) },
        );
    }

    /// A request mapping (`@RequestMapping`): `methods` (none for any) and `patterns`. The order of registration is
    /// the order of a 405's `Allow`.
    pub fn route(
        &mut self,
        methods: &[&str],
        patterns: &[&str],
        handler: impl Fn(&mut Request, &mut Response) -> Result<Reply, Failure> + Send + Sync + 'static,
    ) -> Result<(), String> {
        let patterns = patterns.iter().map(|p| PathPattern::parse(p)).collect::<Result<Vec<_>, _>>()?;
        self.routes.push(Route {
            methods: methods.iter().map(|m| m.to_string()).collect(),
            patterns,
            handler: Box::new(handler),
        });
        Ok(())
    }

    /// A view controller (`ViewControllerRegistry.addViewController`): `GET` and `HEAD` of `path` render `view`.
    pub fn view(&mut self, path: &str, view: View) -> Result<(), String> {
        let pattern = PathPattern::parse(path)?;
        let direct = !path.contains(['{', '*', '?']);
        self.views.push(Mapped { pattern, direct, target: view });
        Ok(())
    }

    /// A resource handler (`ResourceHandlerRegistry.addResourceHandler`), Spring Boot's `/**` among them.
    pub fn resources(&mut self, pattern: &str, resources: Resources) -> Result<(), String> {
        let direct = !pattern.contains(['{', '*', '?']);
        self.resources.push(Mapped { pattern: PathPattern::parse(pattern)?, direct, target: resources });
        Ok(())
    }

    /// A servlet beside `DispatcherServlet` (a `ServletRegistrationBean`) mapped by a path-prefix URL pattern
    /// (`/c/*`): an `HttpServlet` that overrides `doGet` alone, with `get`.
    pub fn servlet_at(
        &mut self,
        pattern: &str,
        get: impl Fn(&mut Request, &mut Response) -> Result<(), Thrown> + Send + Sync + 'static,
    ) {
        self.servlets.push((pattern.to_string(), Box::new(get)));
    }

    /// A WebSocket endpoint at `path` (`WebSocketHandlerRegistry.addHandler`), mapped after the request mappings
    /// and before the view controllers and resource handlers.
    pub fn websocket(&mut self, path: &str, endpoint: Endpoint) -> Result<(), String> {
        self.websockets.push((PathPattern::parse(path)?, endpoint));
        Ok(())
    }

    /// A handler interceptor's `afterCompletion` for the paths `patterns` match (`InterceptorRegistry.addInterceptor`
    /// with `addPathPatterns`): run after any handler of those paths, whether it answered or failed.
    pub fn interceptor(
        &mut self,
        patterns: &[&str],
        after_completion: impl Fn(&Request, &Response) + Send + Sync + 'static,
    ) -> Result<(), String> {
        let patterns = patterns.iter().map(|p| PathPattern::parse(p)).collect::<Result<Vec<_>, _>>()?;
        self.interceptors.push((patterns, Box::new(after_completion)));
        Ok(())
    }

    /// A mapping of the servlet context's (`MimeMappings`), before Spring Boot's own.
    pub fn mime_type(&mut self, extension: &str, media_type: &str) {
        self.mime.push((extension.to_string(), media_type.to_string()));
    }

    /// The JVM's locale, which a view's response says in `Content-Language` when the request names none.
    pub fn default_locale(&mut self, tag: &str) {
        self.locale = tag.to_string();
    }

    /// The container: its own answers, the filters, the servlet, the error page.
    pub(crate) fn serve(&self, req: &mut Request, res: &mut Response) {
        if req.uri == "*" && req.method() == "OPTIONS" {
            res.set_header("Allow", Some(ALLOW_ALL));
            return;
        }
        let Some(path) = uri::servlet_path(req.uri.as_bytes()) else {
            res.wire.x.error = true;
            tomcat_page(res, 400);
            return;
        };
        req.servlet_path = path;
        if req.method() == "TRACE" {
            res.add_header("Allow", "HEAD, DELETE, POST, GET, OPTIONS, PUT");
            res.send_error(405);
            self.error_page(req, res);
            return;
        }
        res.wire.ack(res.is_committed());
        let mine: Vec<usize> = (0..self.filters.len())
            .filter(|&i| self.filters[i].patterns.iter().any(|p| uri::url_pattern_matches(p, &req.servlet_path)))
            .collect();
        if let Err(Thrown(status)) = (Chain { site: self, rest: &mine }).next(req, res)
            && !res.is_sent()
        {
            res.thrown(status);
        }
        if res.is_error() {
            self.error_page(req, res);
        }
    }

    /// The servlet the container maps the request's path to: a path-prefix servlet's, else `DispatcherServlet`, the
    /// default servlet.
    fn mapped(&self, req: &mut Request, res: &mut Response) -> Result<(), Thrown> {
        let path = req.servlet_path.clone();
        for (pattern, get) in &self.servlets {
            let prefix = pattern.strip_suffix("/*").unwrap_or(pattern);
            if path == prefix || path.strip_prefix(prefix).is_some_and(|r| r.starts_with('/')) {
                return http_servlet(req, res, get);
            }
        }
        self.servlet(req, res)
    }

    /// `FrameworkServlet.service`, its `doOptions` included.
    fn servlet(&self, req: &mut Request, res: &mut Response) -> Result<(), Thrown> {
        self.dispatch(req, res)?;
        if req.method() == "OPTIONS" && !res.head().contains("Allow") {
            res.set_header("Allow", Some(&format!("{ALLOW_ALL}, PATCH")));
        }
        Ok(())
    }

    /// `DispatcherServlet.doDispatch`.
    fn dispatch(&self, req: &mut Request, res: &mut Response) -> Result<(), Thrown> {
        let r = match self.handle(req, res) {
            Ok(()) => Ok(()),
            Err(f) => self.resolve(req, res, f),
        };
        if req.best_pattern.is_some() && !self.interceptors.is_empty() {
            let path = PathContainer::parse(&req.uri);
            for (patterns, after) in &self.interceptors {
                if patterns.iter().any(|p| p.match_and_extract(&path).is_some()) {
                    after(req, res);
                }
            }
        }
        r
    }

    fn handle(&self, req: &mut Request, res: &mut Response) -> Result<(), Failure> {
        let path = PathContainer::parse(&req.uri);
        let lookup = String::from_utf8_lossy(&uri::cut_path_parameters(req.uri.as_bytes())).into_owned();
        let preflight = preflight(req);
        match self.lookup_route(req, &path, &lookup, preflight)? {
            RouteMatch::Found(i, pattern, vars) => {
                matched(req, pattern, vars);
                if preflight {
                    return Ok(());
                }
                let reply = (self.routes[i].handler)(req, res)?;
                return self.reply(req, res, reply);
            }
            RouteMatch::Options(allowed) => {
                if !preflight {
                    res.set_header("Allow", Some(&allowed.join(",")));
                    res.set_header("Accept-Patch", Some(""));
                }
                return Ok(());
            }
            RouteMatch::None => {}
        }
        for (pattern, endpoint) in &self.websockets {
            if let Some(vars) = pattern.match_and_extract(&path) {
                matched(req, pattern.text().to_string(), vars);
                if !preflight {
                    endpoint.handle(req, res);
                }
                return Ok(());
            }
        }
        if let Some((view, pattern, vars, _)) = lookup_url(&self.views, &path, &lookup) {
            matched(req, pattern, vars);
            if preflight {
                return Ok(());
            }
            let method = req.method();
            if method == "OPTIONS" {
                res.set_header("Allow", Some("GET,HEAD,OPTIONS"));
                return Ok(());
            }
            if method != "GET" && method != "HEAD" {
                return Err(Failure::Status { status: 405, headers: vec![("Allow".into(), "GET, HEAD".into())] });
            }
            let reply = match view {
                View::Forward(p) => Reply::Forward(p.clone()),
                View::Redirect(p) => Reply::Redirect(p.clone()),
            };
            return self.reply(req, res, reply);
        }
        if let Some((resources, pattern, vars, within)) = lookup_url(&self.resources, &path, &lookup) {
            matched(req, pattern, vars);
            if preflight {
                return Ok(());
            }
            return resources.handle(req, res, &within, &self.mime);
        }
        Err(Failure::status(404))
    }

    /// `AbstractHandlerMethodMapping.lookupHandlerMethod` and `RequestMappingInfoHandlerMapping.handleNoMatch`.
    fn lookup_route(
        &self,
        req: &Request,
        path: &PathContainer,
        lookup: &str,
        preflight: bool,
    ) -> Result<RouteMatch, Failure> {
        let method = if preflight {
            req.header("Access-Control-Request-Method").unwrap_or("").to_string()
        } else {
            req.method().to_string()
        };
        let matching = |r: &Route| -> Option<(usize, PathPattern, Variables, u8)> {
            let rank = method_rank(r, &method, preflight)?;
            let mut best: Option<(&PathPattern, Variables)> = None;
            for p in &r.patterns {
                if let Some(v) = p.match_and_extract(path)
                    && best.as_ref().is_none_or(|(b, _)| p.specificity() < b.specificity())
                {
                    best = Some((p, v));
                }
            }
            best.map(|(p, v)| (0, p.clone(), v, rank))
        };
        let direct: Vec<usize> = (0..self.routes.len())
            .filter(|&i| self.routes[i].patterns.iter().any(|p| is_literal(p.text()) && p.text() == lookup))
            .collect();
        let mut matches: Vec<(usize, PathPattern, Variables, u8)> =
            direct.iter().filter_map(|&i| matching(&self.routes[i]).map(|(_, p, v, r)| (i, p, v, r))).collect();
        if matches.is_empty() {
            matches = (0..self.routes.len())
                .filter_map(|i| matching(&self.routes[i]).map(|(_, p, v, r)| (i, p, v, r)))
                .collect();
        }
        if !matches.is_empty() {
            let head = method == "HEAD";
            let key = |m: &(usize, PathPattern, Variables, u8)| {
                let explicit = self.routes[m.0].methods.is_empty() as u8;
                (m.1.specificity(), if head { m.3 } else { 0 }, explicit)
            };
            let mut best = 0;
            for i in 1..matches.len() {
                if key(&matches[i]) < key(&matches[best]) {
                    best = i;
                }
            }
            if (0..matches.len()).any(|i| i != best && key(&matches[i]) == key(&matches[best])) {
                return Err(Failure::Thrown(500));
            }
            let (i, p, v, _) = matches.swap_remove(best);
            return Ok(RouteMatch::Found(i, p.text().to_string(), v));
        }
        let partial: Vec<&Route> =
            self.routes.iter().filter(|r| r.patterns.iter().any(|p| p.match_and_extract(path).is_some())).collect();
        if partial.is_empty() {
            return Ok(RouteMatch::None);
        }
        let mut declared: Vec<String> = Vec::new();
        for r in &partial {
            for m in &r.methods {
                if !declared.contains(m) {
                    declared.push(m.clone());
                }
            }
        }
        if req.method() == "OPTIONS" {
            let mut allowed: Vec<String> = Vec::new();
            if declared.is_empty() {
                allowed = ALL_METHODS.iter().map(|m| m.to_string()).collect();
            } else {
                for m in &declared {
                    let mut add = |m: &str| {
                        if !allowed.iter().any(|a| a == m) {
                            allowed.push(m.to_string());
                        }
                    };
                    add(m);
                    if m == "GET" {
                        add("HEAD");
                    }
                }
                if !allowed.iter().any(|a| a == "OPTIONS") {
                    allowed.push("OPTIONS".into());
                }
            }
            return Ok(RouteMatch::Options(allowed));
        }
        Err(Failure::Status { status: 405, headers: vec![("Allow".into(), declared.join(", "))] })
    }

    /// `processHandlerException` (DispatcherServlet.java:1211), then the resolvers.
    fn resolve(&self, req: &mut Request, res: &mut Response, f: Failure) -> Result<(), Thrown> {
        if !res.is_committed() {
            res.set_header("Content-Type", None);
            res.set_header("Content-Disposition", None);
            res.reset_buffer();
        }
        match f {
            Failure::Thrown(status) => Err(Thrown(status)),
            Failure::Status { status, headers } => {
                if !res.is_committed() {
                    for (n, v) in &headers {
                        res.add_header(n, v);
                    }
                    res.send_error(status);
                }
                Ok(())
            }
            Failure::Entity(e) => self.entity(req, res, e).map_err(|_| Thrown(500)),
        }
    }

    fn reply(&self, req: &mut Request, res: &mut Response, reply: Reply) -> Result<(), Failure> {
        match reply {
            Reply::Body(b) => self.body(req, res, b).map(|_| ()),
            Reply::Entity(e) => self.entity(req, res, e),
            Reply::Written => Ok(()),
            Reply::Forward(p) => {
                res.set_locale(&locale(req, &self.locale));
                self.forward(req, res, &p).map_err(|Thrown(s)| Failure::Thrown(s))
            }
            Reply::Redirect(p) => {
                res.set_locale(&locale(req, &self.locale));
                let url = absolute(req, &p);
                res.send_redirect(&url);
                Ok(())
            }
        }
    }

    /// ApplicationDispatcher's `doForward`: the response's buffer dropped, `path` dispatched without the filters, the
    /// response closed to the code after it.
    fn forward(&self, req: &mut Request, res: &mut Response, path: &str) -> Result<(), Thrown> {
        if res.is_committed() {
            return Err(Thrown(500));
        }
        res.reset_buffer();
        let (target, _query) = path.split_once('?').unwrap_or((path, ""));
        let saved = (
            std::mem::replace(&mut req.uri, target.to_string()),
            std::mem::replace(&mut req.servlet_path, uri::servlet_path(target.as_bytes()).unwrap_or_default()),
            std::mem::take(&mut req.vars),
            req.best_pattern.take(),
        );
        let r = self.mapped(req, res);
        (req.uri, req.servlet_path, req.vars, req.best_pattern) = saved;
        r?;
        res.suspend();
        Ok(())
    }

    /// `HttpEntityMethodProcessor.handleReturnValue` (HttpEntityMethodProcessor.java:225): the status, each header
    /// put in place of the response's of its name (ServletResponseHeadersAdapter.java:141), the body, and a flush once
    /// a body was written.
    pub(crate) fn entity(&self, req: &mut Request, res: &mut Response, e: Entity) -> Result<(), Failure> {
        res.set_status(e.status);
        let mut names: Vec<&str> = Vec::new();
        for (n, _) in &e.headers {
            if !names.iter().any(|m| m.eq_ignore_ascii_case(n)) {
                names.push(n);
            }
        }
        for name in names {
            if res.header(name).is_some() {
                res.set_header(name, None);
            }
            for (_, v) in e.headers.iter().filter(|(n, _)| n.eq_ignore_ascii_case(name)) {
                res.add_header(name, v);
            }
        }
        if let Some(b) = e.body
            && self.body(req, res, b)?
        {
            res.flush();
        }
        Ok(())
    }

    /// `AbstractMessageConverterMethodProcessor.writeWithMessageConverters`: the type (the response's own if it has a
    /// concrete one, else the most specific acceptable one the converter produces), `Content-Disposition`, then the
    /// body. Whether a body was written.
    pub(crate) fn body(&self, req: &Request, res: &mut Response, body: Body) -> Result<bool, Failure> {
        let preset = res.head().content_type().and_then(|t| MediaType::parse(&t).ok()).filter(|m| m.is_concrete());
        let selected = match preset {
            Some(p) => p,
            None => {
                let acceptable = match acceptable(req) {
                    Ok(a) => a,
                    Err(()) => {
                        if matches!(res.status() / 100, 4 | 5) {
                            return Ok(false);
                        }
                        return Err(Failure::status(406));
                    }
                };
                let producible = producible(&body);
                let mut compatible = Vec::new();
                for a in &acceptable {
                    for p in &producible {
                        if a.is_compatible_with(p) {
                            compatible.push(most_specific(a, p));
                        }
                    }
                }
                if compatible.is_empty() {
                    return Err(not_acceptable(&producible));
                }
                media::sort_by_specificity(&mut compatible).map_err(|_| Failure::status(406))?;
                let mut selected = None;
                for m in compatible {
                    if m.is_concrete() {
                        selected = Some(m);
                        break;
                    }
                    if m.same_type(&MediaType::new("*", "*")) || m.same_type(&MediaType::new("application", "*")) {
                        selected = Some(MediaType::new("application", "octet-stream"));
                        break;
                    }
                }
                selected.ok_or_else(|| not_acceptable(&producible))?
            }
        }
        .without_quality();
        let json = MediaType::new("application", "json");
        if let Body::Json(_) = body
            && !json.is_compatible_with(&selected)
            && !MediaType::new("application", "*+json").is_compatible_with(&selected)
        {
            return Err(Failure::status(500));
        }
        content_disposition(req, res, &self.mime);
        match body {
            Body::Json(s) => {
                if res.head().content_type().is_none() {
                    res.set_content_type(Some(&selected.to_string()));
                }
                res.write(s.as_bytes());
            }
            Body::Text(s) => {
                let charset = if res.head().content_type().is_none() {
                    let t = if selected.is_compatible_with(&json) || selected.param("charset").is_some() {
                        selected.clone()
                    } else {
                        selected.clone().with_param("charset", "UTF-8")
                    };
                    res.set_content_type(Some(&t.to_string()));
                    t.param("charset").map(str::to_string)
                } else {
                    res.head().charset().map(str::to_string)
                };
                let bytes = encode(&s, charset.as_deref());
                res.set_content_length(bytes.len() as i64);
                res.write(&bytes);
            }
            Body::Bytes(b) => {
                if res.head().content_type().is_none() {
                    res.set_content_type(Some(&selected.to_string()));
                }
                res.set_content_length(b.len() as i64);
                res.write(&b);
            }
        }
        Ok(true)
    }

    /// The container's error page: the response's buffer dropped and the `/error` dispatch answered.
    fn error_page(&self, req: &mut Request, res: &mut Response) {
        if res.is_sent() {
            res.wire.x.error = true;
            return;
        }
        res.for_error_page();
        errors::error(self, req, res, &locale(req, &self.locale));
        if req.method() == "OPTIONS" && !res.head().contains("Allow") {
            res.set_header("Allow", Some(&format!("{ALLOW_ALL}, PATCH")));
        }
    }
}

/// `HttpServlet.service` for a servlet that overrides `doGet` alone: `HEAD` is its `GET` (HttpServlet.java's
/// `doHead`), `OPTIONS` names what it takes, a write is refused 405 (400 over HTTP/1.0 and 0.9), and any other
/// method 501.
fn http_servlet(req: &mut Request, res: &mut Response, get: &Get) -> Result<(), Thrown> {
    match req.method() {
        "GET" | "HEAD" => get(req, res),
        "POST" | "PUT" | "DELETE" | "PATCH" => {
            let p = req.protocol();
            res.send_error(if p.is_empty() || p.ends_with("0.9") || p.ends_with("1.0") { 400 } else { 405 });
            Ok(())
        }
        "OPTIONS" => {
            res.set_header("Allow", Some("GET, HEAD, OPTIONS"));
            Ok(())
        }
        _ => {
            res.send_error(501);
            Ok(())
        }
    }
}

/// The handler mapping's match: its variables and pattern on the request (`BEST_MATCHING_PATTERN_ATTRIBUTE`), which
/// names the request in progress (`SlowRequests.route`).
fn matched(req: &mut Request, pattern: String, vars: Variables) {
    req.vars = vars;
    req.best_pattern = Some(pattern);
    if let Some(hook) = MATCHED.get() {
        hook(req);
    }
}

/// What learns of each request's handler pattern once it is known ([`on_matched`]).
static MATCHED: std::sync::OnceLock<fn(&Request)> = std::sync::OnceLock::new();

/// Has `hook` called with each request once its handler's pattern is on it, on the request's thread: the website's
/// `SlowRequests` names the request in progress by it. The first hook given stays.
pub fn on_matched(hook: fn(&Request)) {
    let _ = MATCHED.set(hook);
}

enum RouteMatch {
    Found(usize, String, Variables),
    Options(Vec<String>),
    None,
}

fn is_literal(pattern: &str) -> bool {
    !pattern.contains(['{', '*', '?'])
}

/// `RequestMethodsRequestCondition.getMatchingCondition`, and its order for a `HEAD`: an explicit `HEAD` mapping
/// (0) before a `GET` one (1). None for no match.
fn method_rank(r: &Route, method: &str, preflight: bool) -> Option<u8> {
    if r.methods.is_empty() {
        return (method != "OPTIONS" || preflight).then_some(1);
    }
    if r.methods.iter().any(|m| m == method) {
        return Some(0);
    }
    (method == "HEAD" && r.methods.iter().any(|m| m == "GET")).then_some(1)
}

/// `CorsUtils.isPreFlightRequest`.
fn preflight(req: &Request) -> bool {
    req.method() == "OPTIONS" && req.header("Origin").is_some() && req.header("Access-Control-Request-Method").is_some()
}

/// `AbstractUrlHandlerMapping.lookupHandler` (AbstractUrlHandlerMapping.java:300): the target of a direct match of
/// the lookup path, else of the most specific pattern; its pattern, variables, and the path within it.
fn lookup_url<'a, T>(
    mapped: &'a [Mapped<T>],
    path: &PathContainer,
    lookup: &str,
) -> Option<(&'a T, String, Variables, String)> {
    if let Some(m) = mapped.iter().find(|m| m.direct && m.pattern.text() == lookup) {
        return Some((&m.target, m.pattern.text().to_string(), Vec::new(), lookup.to_string()));
    }
    let mut best: Option<(&Mapped<T>, Variables)> = None;
    for m in mapped {
        if let Some(v) = m.pattern.match_and_extract(path)
            && best.as_ref().is_none_or(|(b, _)| m.pattern.specificity() < b.pattern.specificity())
        {
            best = Some((m, v));
        }
    }
    let (m, vars) = best?;
    let within =
        String::from_utf8_lossy(&uri::cut_path_parameters(m.pattern.path_within(path).as_bytes())).into_owned();
    Some((&m.target, m.pattern.text().to_string(), vars, within))
}

/// The request's `Accept`, parsed and ordered (`HeaderContentNegotiationStrategy`); `*/*` for none.
pub(crate) fn acceptable(req: &Request) -> Result<Vec<MediaType>, ()> {
    let values = req.headers("Accept");
    if values.is_empty() {
        return Ok(vec![MediaType::new("*", "*")]);
    }
    let mut list = MediaType::parse_list(&values).map_err(|_| ())?;
    media::sort_by_specificity(&mut list).map_err(|_| ())?;
    if list.is_empty() {
        return Ok(vec![MediaType::new("*", "*")]);
    }
    Ok(list)
}

/// The types the converters that can write the value produce, in the converters' order (ByteArray, String,
/// Jackson).
fn producible(body: &Body) -> Vec<MediaType> {
    let json = [MediaType::new("application", "json"), MediaType::new("application", "*+json")];
    match body {
        Body::Json(_) => json.to_vec(),
        Body::Text(_) => [MediaType::new("text", "plain"), MediaType::new("*", "*")].into_iter().chain(json).collect(),
        Body::Bytes(_) => {
            [MediaType::new("application", "octet-stream"), MediaType::new("*", "*")].into_iter().chain(json).collect()
        }
    }
}

/// `getMostSpecificMediaType`: the produced type with the accepted one's quality where the accepted one is less
/// specific, else the accepted one.
fn most_specific(accept: &MediaType, produce: &MediaType) -> MediaType {
    let mut p = produce.without_quality();
    if let Some(q) = accept.param("q") {
        p = p.with_param("q", q);
    }
    if accept.is_less_specific(&p) { p } else { accept.clone() }
}

/// `HttpMediaTypeNotAcceptableException` with the types the value could be written as, which its 406 names in
/// `Accept`.
fn not_acceptable(producible: &[MediaType]) -> Failure {
    let accept = producible.iter().map(|m| m.to_string()).collect::<Vec<_>>().join(", ");
    Failure::Status { status: 406, headers: vec![("Accept".into(), accept)] }
}

/// AbstractMessageConverterMethodProcessor.java:84.
const SAFE_EXTENSIONS: [&str; 16] = [
    "txt",
    "text",
    "yml",
    "properties",
    "csv",
    "json",
    "xml",
    "atom",
    "rss",
    "png",
    "jpe",
    "jpeg",
    "jpg",
    "gif",
    "wbmp",
    "bmp",
];

/// AbstractMessageConverterMethodProcessor.java:490, `addContentDispositionHeader`: a 2xx or an error answer whose
/// URI's last segment has an extension a browser might run gets `Content-Disposition: inline;filename=f.txt`.
fn content_disposition(req: &Request, res: &mut Response, mime: &[(String, String)]) {
    if res.header("Content-Disposition").is_some() {
        return;
    }
    let status = res.status();
    if status < 200 || (300..400).contains(&status) {
        return;
    }
    let uri = req.original_uri();
    let mut filename = &uri[uri.rfind('/').map_or(0, |i| i + 1)..];
    let mut params = "";
    if let Some(i) = filename.find(';') {
        params = &filename[i..];
        filename = &filename[..i];
    }
    let decode = |s: &str| super::pattern::uri_decode(s);
    let ext = |s: &str| super::mime::extension(s).map(str::to_string);
    let safe = |e: Option<String>| -> bool {
        let Some(e) = e.filter(|e| !e.trim().is_empty()) else { return true };
        let e = e.to_lowercase();
        if SAFE_EXTENSIONS.contains(&e.as_str()) {
            return true;
        }
        if req.best_pattern().is_some_and(|p| p.ends_with(&format!(".{e}"))) {
            return true;
        }
        match super::mime::media_type(&format!("file.{e}"), mime) {
            Some(t) => {
                let (kind, sub) = t.split_once('/').unwrap_or((&t, ""));
                matches!(kind, "audio" | "image" | "video") || sub.split(';').next().unwrap_or("").ends_with("+xml")
            }
            None => false,
        }
    };
    if !safe(ext(&decode(filename))) || !safe(ext(&decode(params))) {
        res.add_header("Content-Disposition", "inline;filename=f.txt");
    }
}

/// The locale of the request (`getLocale`): the first of `Accept-Language` by quality, else the JVM's.
pub(crate) fn locale(req: &Request, default: &str) -> String {
    let mut tags: Vec<(String, f64)> = Vec::new();
    for v in req.headers("Accept-Language") {
        for part in v.split(',') {
            let mut bits = part.split(';');
            let tag = bits.next().unwrap_or("").trim();
            if tag.is_empty() || tag == "*" || !tag.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
                continue;
            }
            let mut q = 1.0;
            for b in bits {
                if let Some(v) = b.trim().strip_prefix("q=") {
                    q = v.trim().parse().unwrap_or(0.0);
                }
            }
            if q > 0.0 {
                tags.push((tag.to_string(), q));
            }
        }
    }
    let mut best: Option<&(String, f64)> = None;
    for t in &tags {
        if best.is_none_or(|b| t.1 > b.1) {
            best = Some(t);
        }
    }
    let Some((tag, _)) = best else { return default.to_string() };
    tag.split('-')
        .enumerate()
        .map(|(i, s)| {
            if i == 0 {
                s.to_ascii_lowercase()
            } else if s.len() == 2 || (s.len() == 3 && s.bytes().all(|c| c.is_ascii_digit())) {
                s.to_ascii_uppercase()
            } else if s.len() == 4 {
                let mut t = s.to_ascii_lowercase();
                t[..1].make_ascii_uppercase();
                t
            } else {
                s.to_ascii_lowercase()
            }
        })
        .collect::<Vec<_>>()
        .join("-")
}

/// Tomcat's `toAbsolute` for `sendRedirect`: a path made a URL of the request's host and port.
fn absolute(req: &Request, location: &str) -> String {
    if location.contains("://") {
        return location.to_string();
    }
    let port = if req.server_port == 80 { String::new() } else { format!(":{}", req.server_port) };
    let path = if location.starts_with('/') {
        location.to_string()
    } else {
        let dir = &req.uri[..req.uri.rfind('/').map_or(0, |i| i + 1)];
        format!("{dir}{location}")
    };
    format!("http://{}{port}{path}", req.server_name)
}
