//! `orsc.graphics.three.ModelFileManager`: the names of the model files a model was read from. Its one caller in the
//! scene (`RSModel.removeFacesAndOrVerts`, RSModel.java:904) is behind a guard its callers never take.

use std::sync::Mutex;

use fastrsc_java::string::equals_ignore_case;

static MODEL_FILES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// `getModelFileIndex` (ModelFileManager.java:9): `model` noted once, unless it is `na`; a null name throws, as the
/// client's does.
pub fn get_model_file_index(model: Option<&str>) {
    let model = model.expect("ca.CA(dummy,null)");
    if equals_ignore_case(model, "na") {
        return;
    }
    let mut files = MODEL_FILES.lock().expect("the model files' lock");
    if files.iter().any(|f| equals_ignore_case(f, model)) {
        return;
    }
    assert!(files.len() < 5000, "ca.CA(dummy,{{...}})");
    files.push(model.to_string());
}
