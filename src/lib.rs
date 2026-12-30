//! Tunnelhand keeps the MCP servers on a Mac connected to ChatGPT through OpenAI's own
//! `tunnel-client`. [`engine`] decides what should run, [`client`] talks to the tunnel client, and
//! the rest is what one sees.

mod add;
mod client;
mod clock;
mod config;
mod engine;
mod finish;
mod fonts;
mod form;
mod icons;
mod logs;
mod model;
mod panel;
mod settings;
mod updates;
mod vault;
mod words;

use std::{cell::Cell, collections::BTreeSet, path::PathBuf, sync::Arc};

use nsh_core::{
    desktop::QuitMode,
    element::{
        desktop::{on_quit_request, on_reopen, set_quit_mode},
        effect,
    },
    notifications::Notification,
    platform::Appearance,
    prelude::*,
};
use tokio::sync::mpsc;

use crate::{
    config::Look,
    engine::{News, Order, Phase},
    model::{Model, Place, Step, Tab},
};

/// Where the app keeps its settings, and what its Keychain item is called. Tests of the app give
/// it a folder of its own, so that they never meet the user's.
fn home() -> (PathBuf, String) {
    if let Some(folder) = std::env::var_os("TUNNELHAND_DATA") {
        return (folder.into(), "Tunnelhand (test)".to_owned());
    }
    let folder = data_dir().unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
            .join("Library/Application Support/Tunnelhand")
    });
    (folder, "Tunnelhand".to_owned())
}

/// `nsh test --headless` has no menu bar, so there a key opens the panel, and it is open from the
/// start.
fn under_test() -> bool {
    cfg!(debug_assertions) && std::env::var_os("TUNNELHAND_DATA").is_some()
}

/// The key that opens the panel in tests. For the content of a window.
fn panel_key(model: Model) {
    if under_test() {
        on_key("ctrl+alt+p", move |_: &_| model.panel.set(true));
    }
}

#[component]
pub fn App() -> impl IntoElement {
    // It lives in the menu bar, with or without a window.
    set_quit_mode(QuitMode::Explicit);
    fonts::load();
    let (folder, service) = home();
    let (news, mut told) = mpsc::unbounded_channel();
    let orders = engine::run(folder.clone(), Arc::new(vault::Vault::new(service)), news);
    let model = Model::new(folder.join("settings.json"), orders);
    let fresh = model.config.with_untracked(|c| c.tunnels.is_empty());

    spawn(async move {
        while let Some(news) = told.recv().await {
            match news {
                News::Live(live) => model.live.set(live),
                News::Client(client) => {
                    let found_first = model
                        .client
                        .with_untracked(|c| *c == client::State::Looking);
                    model.client.set(client);
                    // Someone who used the tunnel client by hand has tunnels already.
                    if found_first && model.config.with_untracked(|c| c.tunnels.is_empty()) {
                        model.order(Order::Find);
                    }
                }
                News::Found(mut found) => {
                    model.config.with_untracked(|c| {
                        found.retain(|f| c.twin("", &f.tunnel.tunnel_id).is_none());
                    });
                    model.found.set(found);
                    model.finds.update(|n| *n += 1);
                }
            }
        }
    });

    effect(move || {
        model.order(Order::Online(model.online.get()));
    });
    let woken = Cell::new(wake_count());
    effect(move || {
        let count = wake_count();
        if woken.replace(count) != count {
            model.order(Order::Woke);
        }
    });
    let look = computed(move || model.config.with(|c| c.look));
    effect(move || {
        set_color_scheme(match look.get() {
            Look::Automatic => Appearance::System,
            Look::Light => Appearance::Light,
            Look::Dark => Appearance::Dark,
        });
    });
    tell_failures(model);
    updates::watch(model);

    // Opened again while it runs, by someone who doesn't see it in the menu bar.
    on_reopen(move || {
        if model.config.with_untracked(|c| c.tunnels.is_empty()) {
            model.open_adding(Step::Hello);
        } else {
            model.open_settings(Place::General, Tab::Setup);
        }
    });
    on_quit_request(move || model.quit());
    if fresh {
        model.open_adding(Step::Hello);
    } else if under_test() {
        model.panel.set(true);
    }
    view()
        .child(panel::menu_bar_item(model))
        .child(settings::settings_window(model))
        .child(add::add_window(model))
}

/// Says once that a tunnel needs its user.
fn tell_failures(model: Model) {
    let known = stored(BTreeSet::<String>::new());
    effect(move || {
        let failed: Vec<(String, String)> = model.live.with(|live| {
            live.iter()
                .filter(|(_, l)| l.phase == Phase::Failed)
                .filter_map(|(id, l)| Some((id.clone(), words::problem(l.problem.as_ref()?).0)))
                .collect()
        });
        let now: BTreeSet<String> = failed.iter().map(|(id, _)| id.clone()).collect();
        let before = known.replace(now);
        for (id, why) in failed {
            let wanted = model.config.with_untracked(|c| c.notify);
            // Someone who has its window open sees it.
            let seen = model.settings.get_untracked() || model.adding.get_untracked();
            if before.contains(&id) || !wanted || seen {
                continue;
            }
            let name = untracked(|| model.tunnel(&id)).map_or(String::new(), |t| t.name);
            model.go(async move {
                let _ = request_notification_permission().await;
                let words =
                    Notification::new(id, format!("{name} can’t connect"), format!("{why}."));
                show_notification(words).await;
            });
        }
    });
    spawn(async move {
        loop {
            let id = next_notification_press().await;
            model.open_settings(Place::Tunnel(id), Tab::Health);
        }
    });
}

/// `nsh package` wants one, even with no TypeScript to import it.
#[native_module("tunnelhand/native")]
fn native(_: &mut Registry) {}
