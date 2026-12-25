//! `BuildHeader`: names the build served now ([`PageBuild`]) on every answer under `/api/`, in
//! [`page_build::HEADER`].

use std::sync::Arc;

use crate::http::{Chain, Filter, Request, Response, Thrown};
use crate::map::page_build::{self, PageBuild};

pub struct BuildHeader {
    build: Arc<PageBuild>,
}

impl BuildHeader {
    pub fn new(build: Arc<PageBuild>) -> BuildHeader {
        BuildHeader { build }
    }
}

impl Filter for BuildHeader {
    fn filter(&self, req: &mut Request, res: &mut Response, chain: Chain<'_>) -> Result<(), Thrown> {
        match self.build.value.as_deref() {
            Some(v) if req.uri().starts_with("/api/") => {
                res.set_header(page_build::HEADER, Some(v));
                chain.next(req, res)
            }
            _ => chain.next(req, res),
        }
    }
}
