//! `CerterDef` (external/CerterDef.java) over the world image's record.

use crate::api::external::certer_def::CerterDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use crate::lang::Arr;
use fastrsc_world::defs::{CertDef, CerterDef as Record};

fn def<R>(cx: &Cx, this: CerterDef, f: impl FnOnce(&Record) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::CerterDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.certers.get(&id).map(f)).ok_or_else(Fault::null)
}

/// `def.certs()`, which a certer with none dereferences.
fn certs<R>(cx: &Cx, this: CerterDef, f: impl FnOnce(&[CertDef]) -> R) -> Result<R> {
    def(cx, this, |d| d.certs.as_deref().map(f))?.ok_or_else(Fault::null)
}

fn at(certs: &[CertDef], index: i32) -> Option<&CertDef> {
    usize::try_from(index).ok().and_then(|i| certs.get(i))
}

/// `getCertID` (CerterDef.java:14-19): -1 off the certer's list.
pub fn certer_def_get_cert_id(cx: &Cx, this: CerterDef, index: i32) -> Result<i32> {
    certs(cx, this, |c| at(c, index).map_or(-1, |c| c.cert_id))
}

/// `getItemID` (CerterDef.java:45-50): -1 off the certer's list.
pub fn certer_def_get_item_id(cx: &Cx, this: CerterDef, index: i32) -> Result<i32> {
    certs(cx, this, |c| at(c, index).map_or(-1, |c| c.item_id))
}

pub fn certer_def_get_cert_names(cx: &Cx, this: CerterDef) -> Result<Arr<Option<String>>> {
    certs(cx, this, |c| Arr::from_vec(c.iter().map(|c| c.name.clone()).collect()))
}

pub fn certer_def_get_from_cert_opts(cx: &Cx, this: CerterDef) -> Result<Arr<Option<String>>> {
    certs(cx, this, |c| Arr::from_vec(c.iter().map(|c| c.from_cert_opt.clone()).collect()))
}

pub fn certer_def_get_to_cert_opts(cx: &Cx, this: CerterDef) -> Result<Arr<Option<String>>> {
    certs(cx, this, |c| Arr::from_vec(c.iter().map(|c| c.to_cert_opt.clone()).collect()))
}

pub fn certer_def_get_type(cx: &Cx, this: CerterDef) -> Result<String> {
    def(cx, this, |d| d.r#type.clone())?.ok_or_else(Fault::null)
}
