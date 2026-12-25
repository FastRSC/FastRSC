//! `ObjectLibExporter`: every scenery model once, anchor-local, with a shade set for each of the eight directions
//! (`objlib.bin`, gzipped), and the object ids that use them (`objlib.json`). A model is baked placed at a fixed tile of
//! the loaded region, so its lighting is the scene's own.

use std::io;
use std::path::Path;

use fastrsc_client_render::defs::EntityHandler;
use fastrsc_client_render::render::world_renderer::WorldRenderer;
use fastrsc_client_render::three::mesh_exporter::{Group, MeshExporter};
use fastrsc_client_render::three::region_exporter;
use fastrsc_java::map::LinkedHashMap;
use fastrsc_java::number::round_float;
use fastrsc_map::json::Value;

use crate::bake_json::{self, int, ints, non_null, text};
use crate::mesh_bundles;

const TRANSLUCENT_MODELS: [&str; 1] = ["giantcrystal"];

/// `ANIM_FRAMES`: the animated objects' frame models, in their insertion order.
const ANIM_FRAMES: [(i32, &[&str]); 8] = [
    (97, &["firea1", "firea2", "firea3"]),
    (274, &["fireplacea1", "fireplacea2", "fireplacea3"]),
    (51, &["torcha1", "torcha2", "torcha3", "torcha4"]),
    (143, &["skulltorcha1", "skulltorcha2", "skulltorcha3", "skulltorcha4"]),
    (1031, &["lightning1", "lightning2", "lightning3"]),
    (1036, &["firespell1", "firespell2", "firespell3"]),
    (1147, &["spellcharge1", "spellcharge2", "spellcharge3"]),
    (1142, &["clawspell1", "clawspell2", "clawspell3", "clawspell4", "clawspell5"]),
];

/// `registerAnimModels`: the frame models added to the defs' list, before the renderer loads its models.
pub fn register_anim_models(defs: &EntityHandler) {
    for (_, frames) in ANIM_FRAMES {
        for name in frames {
            defs.store_model(name);
        }
    }
}

pub fn export(r: &mut WorldRenderer, out_dir: &Path, log: &mut dyn FnMut(&str)) -> io::Result<()> {
    let mut blob: Vec<u8> = Vec::with_capacity(8 << 20);
    let mut model_spans: LinkedHashMap<i32, Option<[i32; 2]>> = LinkedHashMap::new();
    let mut object_entries = Vec::new();
    let mut baked = 0;
    // `getObjectDef` gives the tree stump for an id it lacks, so every id of the range has a def.
    for id in 0..4000 {
        let defs = r.defs().clone();
        let def = defs.object_def(id);
        let model_id = def.model_id;
        if !model_spans.contains_key(&model_id) {
            match bake_model(r, id, model_id) {
                Some(entry) => {
                    model_spans.put(model_id, Some([blob.len() as i32, entry.len() as i32]));
                    blob.extend_from_slice(&entry);
                    baked += 1;
                }
                None => {
                    model_spans.put(model_id, None);
                }
            }
        }
        if model_spans.get(&model_id).copied().flatten().is_none() {
            continue;
        }
        let cmd1 = def.command1.as_deref();
        let mut cmd2 = def.command2.as_deref();
        if cmd2.is_some_and(|c| fastrsc_java::string::equals_ignore_case(c, "Examine")) {
            cmd2 = None;
        }
        object_entries.push(non_null(vec![
            ("id", int(id)),
            ("model", int(model_id)),
            ("w", int(def.width)),
            ("h", int(def.height)),
            // The client raises the windmill sails by 480.
            // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L14497
            ("lift", int(if id == 74 { 480 } else { 0 })),
            ("name", text(def.name.as_deref())),
            ("cmd1", text(bake_json::menu_cmd(cmd1).as_deref())),
            ("cmd2", text(bake_json::menu_cmd(cmd2).as_deref())),
        ]));
    }

    let mut anim_entries = Vec::new();
    for (id, frames) in ANIM_FRAMES {
        let mut frame_ids = Vec::new();
        let mut ok = true;
        for name in frames {
            let model_id = r.defs().store_model(name);
            if !model_spans.contains_key(&model_id) {
                let entry = bake_model(r, id, model_id);
                model_spans.put(model_id, entry.as_ref().map(|e| [blob.len() as i32, e.len() as i32]));
                if let Some(entry) = entry {
                    blob.extend_from_slice(&entry);
                    baked += 1;
                }
            }
            if model_spans.get(&model_id).copied().flatten().is_none() {
                ok = false;
                break;
            }
            frame_ids.push(model_id);
        }
        if ok {
            anim_entries.push(Value::object(vec![("id", int(id)), ("frames", ints(&frame_ids))]));
        }
    }

    let mut models = Vec::new();
    for (&model, span) in model_spans.iter() {
        if let Some([off, len]) = *span {
            models.push((model, off, len));
        }
    }
    let mut translucent = Vec::new();
    for &(model, _, _) in &models {
        if r.defs().model_name(model).is_some_and(|n| TRANSLUCENT_MODELS.contains(&n.as_str())) {
            translucent.push(model);
        }
    }

    std::fs::write(out_dir.join("objlib.bin"), mesh_bundles::gzip(&blob))?;
    bake_json::write(
        &out_dir.join("objlib.json"),
        &Value::object(vec![
            ("baked", Value::Int(bake_json::now_millis())),
            (
                "models",
                Value::Array(
                    models
                        .iter()
                        .map(|&(m, off, len)| {
                            Value::object(vec![("model", int(m)), ("off", int(off)), ("len", int(len))])
                        })
                        .collect(),
                ),
            ),
            ("objects", Value::Array(object_entries.clone())),
            ("anims", Value::Array(anim_entries)),
            ("translucent", ints(&translucent)),
        ]),
    )?;
    log(&format!(
        "object library: {} models, {} object ids, {} KB, {} translucent",
        baked,
        object_entries.len(),
        blob.len() / 1024,
        translucent.len()
    ));
    Ok(())
}

/// `bakeModel(r, objectId, modelId)`: the model placed in each direction, one geometry and eight shade sets; none
/// where a direction is missing or gives other groups.
fn bake_model(r: &mut WorldRenderer, object_id: i32, model_id: i32) -> Option<Vec<u8>> {
    let mut by_dir: Vec<Vec<Group>> = Vec::with_capacity(8);
    for dir in 0..8 {
        let m = r.place_object_client_with(object_id, 50, 50, dir, model_id)?;
        let mut ex = MeshExporter::new();
        region_exporter::export_anchor_local(&m.borrow(), &mut ex);
        r.remove_model(&m);
        by_dir.push(ex.groups().filter(|g| !g.positions.is_empty()).cloned().collect());
    }
    // One geometry serves all eight shade sets, so every direction must have the same groups.
    let d0 = &by_dir[0];
    if d0.is_empty() {
        return None;
    }
    for dir in 1..8 {
        if by_dir[dir].len() != d0.len() {
            return None;
        }
        for g in 0..d0.len() {
            if by_dir[dir][g].positions.len() != d0[g].positions.len() || by_dir[dir][g].texture != d0[g].texture {
                return None;
            }
        }
    }
    let mut out = Vec::with_capacity(1 << 16);
    out.extend_from_slice(&(d0.len() as u16).to_be_bytes());
    for g in 0..d0.len() {
        let g0 = &d0[g];
        let n = g0.positions.len();
        out.extend_from_slice(&(g0.texture as u16).to_be_bytes());
        out.extend_from_slice(&(n as i32).to_be_bytes());
        for p in &g0.positions {
            for c in p {
                out.extend_from_slice(&(clamp_i16(round_float(*c)) as u16).to_be_bytes());
            }
        }
        for c in &g0.bases {
            for v in c {
                out.push(round_float(*v * 255f32) as u8);
            }
        }
        if g0.texture >= 0 {
            for uv in &g0.uvs {
                for v in uv {
                    out.extend_from_slice(&(clamp_i16(round_float(*v * 512f32)) as u16).to_be_bytes());
                }
            }
        }
        for dir_groups in &by_dir {
            for s in &dir_groups[g].shades[..n] {
                out.push(*s as u8);
            }
        }
    }
    Some(out)
}

pub(crate) fn clamp_i16(v: i32) -> i32 {
    i32::from(i16::MIN).max(i32::from(i16::MAX).min(v))
}
