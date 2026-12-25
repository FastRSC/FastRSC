//! rsc-map-renderer's `nav` (`openrsc.nav`), as far as the map's bake reads it: the transport registry
//! (`transports`), the gates and fares it is described by (`eligibility`), and the labels a map shows for it
//! (`probe::transport_labels`). Each module is the Java class or package of the same name; Java's enum constants keep
//! their names.

#![forbid(unsafe_code)]
#![allow(non_camel_case_types, clippy::upper_case_acronyms)]

pub mod bank_site;
pub mod berth_policy;
pub mod cache;
pub mod charge;
pub mod eligibility;
pub mod engine;
pub mod loadout_spec;
pub mod log;
pub mod nav_policy;
pub mod packs;
pub mod pathfinder;
pub mod planner;
pub mod planner_types;
pub mod probe;
pub mod route;
pub mod traced_route;
pub mod transport;
pub mod transport_ref;
pub mod transports;
pub mod travel_time;
pub mod walk;
pub mod walkfile;
