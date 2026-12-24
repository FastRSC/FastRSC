//! The world's content: the translated plugins, installed over the engine's own plugin classes once a world has
//! booted, as the Java engine finds its content module at boot (`ContentModule.triggers`).

use fastrsc_content_api::exec::{self, Listed};
use fastrsc_server::host::world_thread::ContentInstaller;
use std::sync::Arc;

pub fn installer() -> ContentInstaller {
    Arc::new(|server| {
        let plugins = Listed::of(&server.plugins);
        let flag = server.settings.test_capability;
        exec::install(&mut server.world, &plugins, fastrsc_content::table::make, flag).map(|_| ())
    })
}
