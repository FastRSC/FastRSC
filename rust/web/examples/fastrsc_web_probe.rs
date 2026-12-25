//! `fastrsc-web-probe <web.properties>`: the website as `fastrsc-web` serves it, with the tests' `Probe` route beside
//! its own (web/src/test/java/fastrsc/web/Probe.java), for Java's tests that start the website with it
//! (`WebFixture.start(Probe.class)`) on the Rust site (`RustSite`). No program of the deployment's.

use fastrsc_map::json::Value;
use fastrsc_web::http::date;
use fastrsc_web::http::{Body, Entity, Reply};
use fastrsc_web::logger;
use fastrsc_web::staff_errors::{self, Error};
use fastrsc_web::web_main::{self, Routes};

/// `Probe`: a staff route of the tests' own, which reads the database as every staff route does.
fn probe() -> Routes {
    Box::new(|site, web| {
        let backend = web.backend.clone();
        let log = logger::console("fastrsc.web.StaffErrors");
        site.route(&["GET"], &["/api/staff/probe"], move |_, _| {
            match backend.call(|op| op.accounts().lookup("Kestrel")) {
                Ok(a) => Ok(Reply::Entity(
                    Entity::new(200).body(Body::Json(Value::object(vec![("name", Value::str(a.username))]).to_json())),
                )),
                Err(e) => Err(staff_errors::answer(&Error::from(e), date::now_ms(), &log)),
            }
        })
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let exe = std::env::current_exe().expect("the executable's path");
    let classpath = exe.parent().expect("the executable's directory").join("resources");
    std::process::exit(web_main::main(&args, vec![probe()], web_main::site_routes(), classpath));
}
