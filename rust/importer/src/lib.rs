//! `fastrsc.backbone.importer`: upstream's characters into the deployment's Postgres (design §9).

#![forbid(unsafe_code)]

pub mod import_cli;
pub mod import_policy;
pub mod import_report;
pub mod importer;
pub mod name_chooser;
pub mod upstream_account;
pub mod upstream_schema;
pub mod website_export;
mod zip_input;

pub use import_policy::{Candidate, GroupDecision, ImportPolicy, MarketDecision, Sanctions};
pub use import_report::{Entry, ImportReport, Outcome};
pub use importer::{ImportError, Importer, Realm, Source};
pub use name_chooser::NameChooser;
pub use upstream_schema::UpstreamSchema;
