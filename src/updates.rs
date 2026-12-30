//! New versions of the app. NSH's updater finds, checks and installs them; what is said about them
//! is in the app's own settings.

use std::time::Duration;

use nsh_core::{
    prelude::*,
    runtime::{UpdatePrompt, UpdatePromptOptions, prompt_for_update, set_update_presenter},
};

use crate::{
    engine::Order,
    model::{Model, Place, Tab},
};

const EVERY: Duration = Duration::from_secs(12 * 60 * 60);

#[derive(Clone, Default)]
pub enum Update {
    #[default]
    None,
    Ready(UpdatePrompt),
    /// Percent.
    Getting(u8),
    Failed(String),
}

impl PartialEq for Update {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::None, Self::None) => true,
            (Self::Ready(a), Self::Ready(b)) => a.version == b.version,
            (Self::Getting(a), Self::Getting(b)) => a == b,
            (Self::Failed(a), Self::Failed(b)) => a == b,
            _ => false,
        }
    }
}

/// Looks for new versions now and then while the app runs.
pub fn watch(model: Model) {
    set_update_presenter(move |found| {
        model.update.set(Update::Ready(found.clone()));
        true
    });
    spawn(async move {
        timer(Duration::from_secs(15)).await;
        loop {
            if model.config.with_untracked(|c| c.update) {
                prompt_for_update(UpdatePromptOptions::default().quiet(true)).await;
                // The tunnel client this app downloaded; Homebrew looks after its own.
                model.order(Order::Renew);
                if let Update::Ready(found) = model.update.get_untracked()
                    && found.can_install
                {
                    // Not under someone's hands.
                    while model.settings.get_untracked()
                        || model.adding.get_untracked()
                        || model.panel.get_untracked()
                    {
                        timer(Duration::from_secs(30)).await;
                    }
                    install(model);
                }
            }
            timer(EVERY).await;
        }
    });
}

/// The user asks.
pub fn check(model: Model) {
    model.go(async move {
        prompt_for_update(UpdatePromptOptions::default()).await;
        if matches!(model.update.get_untracked(), Update::Ready(_)) {
            model.open_settings(Place::General, Tab::Setup);
        }
    });
}

/// Installs what was found and starts it. Tunnels keep running meanwhile.
pub fn install(model: Model) {
    let Update::Ready(found) = model.update.get_untracked() else {
        return;
    };
    if !found.can_install {
        model.go(async move {
            let _ = found.open_url().await;
        });
        return;
    }
    model.update.set(Update::Getting(0));
    model.go(async move {
        let progress = move |now: u64, all: Option<u64>| {
            let percent = all.map_or(0, |all| (now * 100 / all.max(1)).min(100) as u8);
            model.update.set(Update::Getting(percent));
        };
        let done = async {
            found.download(progress).await?;
            found.install_and_restart().await
        };
        if let Err(why) = done.await {
            log::warn!("the update was not installed: {why}");
            model.update.set(Update::Failed(why));
        }
    });
}
