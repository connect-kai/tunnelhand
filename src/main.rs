//! Runs the app without `nsh package`, for development.

use nsh_platform_macos::{ActivationPolicy, AppOptions, AppSource, Root, run_app};
use tunnelhand::App;

fn main() -> impl std::process::Termination {
    env_logger::init();
    run_app(
        AppSource::Rust(
            // Keep in step with `nsh.json`.
            Root::of::<App>()
                .capabilities_json(
                    r#"{"windows":{"kinds":["normal","popup"]},"application":true,"notifications":true}"#,
                )
                .tokens(
                    nsh_base::Theme::from_json(include_str!("theme.json"))
                        .expect("the app's own theme")
                        .into_tokens(),
                ),
        ),
        AppOptions {
            title: "Tunnelhand".to_owned(),
            app_id: "io.github.connect-kai.tunnelhand".to_owned(),
            activation_policy: ActivationPolicy::Accessory,
            ..Default::default()
        },
    )
}
