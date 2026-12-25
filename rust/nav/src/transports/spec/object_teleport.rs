//! `openrsc.nav.transports.spec.ObjectTeleport`.

use std::sync::Arc;

use fastrsc_game_data::server_data::ServerData;

use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::prereq::Prereq;
use crate::transport::{self, Transport};
use crate::transports::object_menu_transport::ObjectMenuTransport;
use crate::transports::scripted_ladder_transport::ScriptedLadderTransport;

/// The `entry_x` of a menu object fired from the first walkable tile beside it.
pub const DERIVE_ENTRY: i32 = i32::MIN;

/// Operate one placed object and be moved to a fixed tile, fired from any walkable tile beside it. The menu forms
/// answer the dialogue the click opens, one keyword group per menu. A world that does not place the object, or walls
/// off every tile beside it, gets nothing.
#[derive(Clone, Debug)]
pub struct ObjectTeleport {
    pub object_id: i32,
    pub x: i32,
    pub z: i32,
    pub dest_x: i32,
    pub dest_z: i32,
    pub entry_x: i32,
    pub entry_z: i32,
    pub menu: Option<Vec<Vec<String>>>,
    pub gate: Prereq,
    pub cost: i32,
    pub note: Option<String>,
}

fn menu_of(menu: &[&[&str]]) -> Vec<Vec<String>> {
    menu.iter().map(|group| group.iter().map(|k| k.to_string()).collect()).collect()
}

pub fn object(object_id: i32, x: i32, z: i32, dest_x: i32, dest_z: i32, cost: i32) -> Spec {
    Arc::new(ObjectTeleport {
        object_id,
        x,
        z,
        dest_x,
        dest_z,
        entry_x: DERIVE_ENTRY,
        entry_z: DERIVE_ENTRY,
        menu: None,
        gate: Prereq::always(),
        cost,
        note: None,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn menu_object(
    object_id: i32,
    x: i32,
    z: i32,
    dest_x: i32,
    dest_z: i32,
    cost: i32,
    note: Option<&str>,
    menu: &[&[&str]],
) -> Spec {
    Arc::new(ObjectTeleport {
        object_id,
        x,
        z,
        dest_x,
        dest_z,
        entry_x: DERIVE_ENTRY,
        entry_z: DERIVE_ENTRY,
        menu: Some(menu_of(menu)),
        gate: Prereq::always(),
        cost,
        note: note.map(str::to_string),
    })
}

/// A menu object fired from `(entry_x, entry_z)` only, for one the server serves from one side.
#[allow(clippy::too_many_arguments)]
pub fn menu_object_from(
    object_id: i32,
    x: i32,
    z: i32,
    entry_x: i32,
    entry_z: i32,
    dest_x: i32,
    dest_z: i32,
    gate: Prereq,
    cost: i32,
    note: Option<&str>,
    menu: &[&[&str]],
) -> Spec {
    Arc::new(ObjectTeleport {
        object_id,
        x,
        z,
        dest_x,
        dest_z,
        entry_x,
        entry_z,
        menu: Some(menu_of(menu)),
        gate,
        cost,
        note: note.map(str::to_string),
    })
}

impl TransportSpec for ObjectTeleport {
    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let entries = transport::entries_for(env.collision_map(), self.x, self.z, 1, 1, 0);
        if entries.is_empty() {
            return Vec::new();
        }
        let Some(menu) = &self.menu else {
            let mut t = ScriptedLadderTransport::new(
                self.object_id,
                self.x,
                self.z,
                self.dest_x,
                self.dest_z,
                self.gate.clone(),
                self.cost,
                entries,
            );
            t.with_placement(id).with_note(self.note.clone());
            return vec![Box::new(t)];
        };
        let mut ex = self.entry_x;
        let mut ez = self.entry_z;
        if ex == DERIVE_ENTRY {
            let e = entries[0];
            ex = e.x;
            ez = e.y;
        }
        let mut t = ObjectMenuTransport::new(
            self.object_id,
            self.x,
            self.z,
            ex,
            ez,
            self.dest_x,
            self.dest_z,
            menu.clone(),
            self.gate.clone(),
            self.cost,
            self.note.clone(),
        );
        t.with_placement(id);
        vec![Box::new(t)]
    }
}
