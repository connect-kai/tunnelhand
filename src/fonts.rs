use nsh_core::prelude::*;

/// Inter and Geist, for the app's own words. `theme.json` names them.
pub fn load() {
    const FILES: [&[u8]; 2] = [
        include_bytes!("fonts/inter.woff2"),
        include_bytes!("fonts/geist.woff2"),
    ];
    for file in FILES {
        spawn(async move {
            if let Err(why) = register_font(file).await {
                log::warn!("a font could not be loaded: {why}");
            }
        });
    }
}
