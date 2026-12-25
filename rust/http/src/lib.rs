//! The website's and the live map's HTTP server: answers byte for byte as the Java site's embedded Tomcat and Spring
//! MVC answer, apart from the times in them. The website's `tests/http_wire.rs` replays the Java site's recorded answers
//! against it.
//!
//! # Registering the site
//!
//! A [`Site`] is the servlet context and its `DispatcherServlet`; [`Server::bind`] serves it, a thread per
//! connection.
//!
//! - [`Site::filter`]`(order, url_patterns, filter)`: a `FilterRegistrationBean` (or `@Order`ed `@Component`
//!   filter). Lower orders run first; equal orders in the order added. URL patterns are servlet URL patterns (`/*`,
//!   `/api/*`, `/api/staff`), matched against the decoded servlet path. A filter is a [`Filter`] (any
//!   `Fn(&mut Request, &mut Response, Chain) -> Result<(), Thrown>`); `chain.next(req, res)` is `chain.doFilter`. A
//!   filter that wraps the response runs the rest inside [`Response::wrapped`] with a [`response::Wrapper`].
//! - [`Site::route`]`(methods, patterns, handler)`: a `@RequestMapping` method. `methods` are the mapping's (`&[]`
//!   for any); `patterns` Spring `PathPattern`s. The handler returns a [`Reply`]: `Body` for `@ResponseBody`,
//!   `Entity` for `ResponseEntity`, `Written` for a `void` handler that wrote the response, `Forward` and `Redirect`
//!   for views. It fails with a [`Failure`]: `Status` for what `DefaultHandlerExceptionResolver` answers (400 for a
//!   parameter or body that does not bind), `Entity` for an `@ExceptionHandler`'s entity, `Thrown` for an exception
//!   nothing resolves. Register routes in the order Spring registers them: a 405's `Allow` lists methods in that
//!   order.
//! - [`Site::view`]`(path, View)`: `ViewControllerRegistry.addViewController(path).setViewName(..)`.
//! - [`Site::resources`]`(pattern, Resources)`: `ResourceHandlerRegistry.addResourceHandler(pattern)
//!   .addResourceLocations(..)`, with [`Resources::cache_control`] and [`Resources::fallback`] (a
//!   `PathResourceResolver` that answers another path, as `HostPages.OrIndex`). Spring Boot's own `/webjars/**` and
//!   `/**` are registered as any other (the Java site serves nothing from them, but they answer 404 rather than no
//!   handler).
//! - [`Site::mime_type`]: the servlet context's `MimeMappings` beyond Spring Boot's.
//!
//! A connection another listener accepted is served by a [`SiteService`] ([`service`]): the listener hands it over
//! with the bytes it read of it.
//!
//! # How Tomcat and Spring behaviours map
//!
//! - [`connector`]: Tomcat's `Http11InputBuffer` (request line, headers, their limits), `Http11Processor`'s
//!   `prepareRequest` (Host, absolute targets, `Expect`, `Transfer-Encoding`, `Content-Length`) and
//!   `prepareResponse` (framing, `Date`, `Connection`, `Keep-Alive`), keep-alive (100 requests, 60 s), the
//!   chunked and identity body readers, swallowing an unread body, and Tomcat's own error page.
//! - [`uri`]: `CoyoteAdapter`'s path parameters, %-decoding and normalisation, Tomcat's parameter and cookie
//!   parsing, servlet URL patterns.
//! - [`response`]: Tomcat's `Response`, `MimeHeaders` and `OutputBuffer`: header order, the held-apart
//!   `Content-Type`/`Content-Language`/`Content-Length`, the 8 KiB buffer, `sendError`, `sendRedirect`, suspension.
//! - [`request`]: the servlet's `HttpServletRequest`, its parameters, cookies and body.
//! - [`site`]: `CoyoteAdapter`'s `OPTIONS *` and `TRACE`, the filter chain, `DispatcherServlet` (handler lookup over
//!   request mappings, view controllers and resource handlers; `handleNoMatch`'s 405 and `OPTIONS`; CORS pre-flight
//!   without a configuration; `processHandlerException`; return value handling; content negotiation and the message
//!   converters; `Content-Disposition` for unsafe extensions; forwards and redirects; `FrameworkServlet`'s `OPTIONS`
//!   `Allow`).
//! - [`errors`]: the container's error page dispatch to Spring Boot's `BasicErrorController`, JSON or whitelabel.
//! - [`resources`]: `ResourceHttpRequestHandler`: path checks, conditional requests, ranges.
//! - [`pattern`]: `PathPattern` and `PathContainer`; [`media`]: `MediaType`; [`mime`]: the type of a file's name;
//!   [`date`]: HTTP dates.

#![forbid(unsafe_code)]

pub mod bind;
pub mod connector;
pub mod date;
pub mod errors;
pub mod media;
pub mod mime;
pub mod pattern;
pub mod request;
pub mod resources;
pub mod response;
pub mod service;
pub mod shared_cache;
pub mod site;
pub mod uri;
pub mod websocket;

pub use connector::{Server, Stopper};
pub use request::Request;
pub use resources::Resources;
pub use response::{Head, Response, Wrapper};
pub use service::SiteService;
pub use site::{Body, Chain, Entity, Failure, Filter, Get, Reply, Site, Thrown, View};
