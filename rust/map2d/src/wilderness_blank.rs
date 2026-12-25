//! `WildernessBlank`: a floor's GeoJSON without the features that reach into the rectangle the public map hides.

use fastrsc_game_data::geometry::hidden_area::DRAWN;
use fastrsc_map::json::Value;

/// `fc` without each feature a coordinate of which lies in the hidden rectangle, edges included.
pub fn features(fc: &Value) -> Value {
    let Value::Object(props) = fc else { return fc.clone() };
    let kept = match fc.get("features") {
        Some(Value::Array(fs)) => fs
            .iter()
            .filter(|f| !f.get("geometry").and_then(|g| g.get("coordinates")).is_some_and(reaches))
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    let mut out = props.clone();
    match out.iter_mut().find(|(k, _)| k == "features") {
        Some((_, v)) => *v = Value::Array(kept),
        None => out.push(("features".to_string(), Value::Array(kept))),
    }
    Value::Object(out)
}

fn reaches(coords: &Value) -> bool {
    let Value::Array(items) = coords else { return false };
    if items.len() >= 2
        && let Some(x) = number(&items[0])
    {
        let z = number(&items[1]).unwrap_or(0.0);
        return x >= f64::from(DRAWN.x0)
            && x <= f64::from(DRAWN.x1 + 1)
            && z >= f64::from(DRAWN.z0)
            && z <= f64::from(DRAWN.z1 + 1);
    }
    items.iter().any(reaches)
}

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Int(i) => Some(*i as f64),
        Value::Double(d) => Some(*d),
        _ => None,
    }
}
