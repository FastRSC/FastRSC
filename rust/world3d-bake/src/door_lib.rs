//! `DoorLibExporter`: the boundary definitions the viewer builds doors and walls from (`doorlib.json`).

use std::io;
use std::path::Path;

use fastrsc_client_render::defs::EntityHandler;
use fastrsc_game_data::defs::boundary_locs;
use fastrsc_map::json::Value;

use crate::bake_json::{self, int, non_null, text};

pub fn export(
    defs: &EntityHandler,
    _boundaries: &[boundary_locs::Loc],
    out_dir: &Path,
    log: &mut dyn FnMut(&str),
) -> io::Result<()> {
    let mut doors = Vec::new();
    for id in 0..defs.door_count() {
        let Some(d) = defs.door_def(id) else {
            continue;
        };
        let cmd1 = d.command1.as_deref();
        let mut cmd2 = d.command2.as_deref();
        if cmd2.is_some_and(|c| fastrsc_java::string::equals_ignore_case(c, "Examine")) {
            cmd2 = None;
        }
        doors.push(non_null(vec![
            ("id", int(id)),
            ("height", int(d.wall_object_height)),
            ("texF", int(d.model_var2)),
            ("texB", int(d.model_var3)),
            ("doorType", int(d.door_type)),
            ("cmd1", text(bake_json::menu_cmd(cmd1).as_deref())),
            ("cmd2", text(bake_json::menu_cmd(cmd2).as_deref())),
            ("name", text(d.name.as_deref())),
        ]));
    }
    let n = doors.len();
    bake_json::write(&out_dir.join("doorlib.json"), &Value::object(vec![("doors", Value::Array(doors))]))?;
    log(&format!("door library: {n} defs"));
    Ok(())
}
