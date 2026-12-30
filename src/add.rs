//! The window that adds a tunnel, step by step, and greets someone who opens the app the first time.

use nsh_core::{
    desktop::{
        SizeToContent, TitleBarOptions, TitleBarStyle, WindowAttributes, WindowKind, WindowPosition,
    },
    element::{
        ImageSrc,
        desktop::{current_window, window},
        effect,
    },
    prelude::*,
};
use nsh_ui::{Size as ControlSize, checkbox};

use crate::{
    client::{self, State},
    config,
    engine::{Order, Phase},
    finish::{
        self, BAD, BODY, MONO, body, checks, chip, classes, dot, note, rest, row, strip, title,
    },
    form::{self, Draft, Form, NEW_KEY},
    icons::{self, icon},
    model::{Model, Step, add_key},
    settings::login_switch,
    words,
};

const WIDTH: f32 = 460.0;
const CONNECTORS: &str = "https://chatgpt.com/#settings/Connectors";

pub fn add_window(model: Model) -> impl IntoElement {
    let mut a = WindowAttributes::default();
    a.resizable = Some(false);
    a.minimizable = Some(false);
    a.maximizable = Some(false);
    a.size_to_content = Some(SizeToContent::Height);
    let mut bar = TitleBarOptions::default();
    bar.style = TitleBarStyle::Hidden;
    a.title_bar = Some(bar);
    window()
        .id("add")
        .kind(WindowKind::Normal)
        .title("Add a tunnel")
        .default_size(size(px(WIDTH), px(420.0)))
        .default_position(WindowPosition::Center)
        .attributes(a)
        .open(move || model.adding.get())
        .on_open_change(move |e| model.adding.set(e.open))
        .content(move || {
            let this = current_window();
            effect(move || {
                model.calls.get();
                let this = this.clone();
                spawn(async move { this.focus() });
            });
            crate::panel_key(model);
            on_key("mod+w", move |_: &_| model.adding.set(false));
            steps(model)
        })
}

/// The key to offer: the first one, or a new one.
fn usual_key(model: Model) -> String {
    let first = model
        .config
        .with_untracked(|c| c.keys.first().map(|k| k.id.clone()));
    first.unwrap_or_else(|| NEW_KEY.to_owned())
}

fn steps(model: Model) -> impl IntoElement {
    let mut draft = Draft::default();
    draft.tunnel.id = config::new_id();
    draft.tunnel.key = usual_key(model);
    let add = Add {
        model,
        form: Form {
            model,
            draft: signal(draft),
            names: 104.0,
        },
        first: model.config.with_untracked(|c| c.tunnels.is_empty()),
        trouble: signal(None),
        busy: signal(false),
    };
    view()
        .w_full()
        .window_drag(true)
        .app_class(Some("bg-background".into()))
        .px(px(32.0))
        .pt(px(46.0))
        .pb(px(26.0))
        .child(dynamic(move || match model.step.get() {
            Step::Hello => add.hello().into_element(),
            Step::Import => add.import().into_element(),
            Step::Tunnel => add.tunnel().into_element(),
            Step::Server => add.server().into_element(),
            Step::Connect => add.connect().into_element(),
            Step::Done => add.done().into_element(),
        }))
}

fn head(heading: impl IntoReactive<SharedString>, more: impl IntoReactive<SharedString>) -> View {
    view()
        .items_center()
        .gap(px(5.0))
        .mb(px(22.0))
        .child(title(heading, 19.0).text_center())
        .child(
            body(more)
                .text_center()
                .app_class(classes(&[BODY, "text-muted-foreground"])),
        )
}

fn mark() -> View {
    view()
        .items_center()
        .mb(px(16.0))
        .child(svg(ImageSrc::svg_markup(icons::APP)).size(px(64.0)))
}

fn foot() -> View {
    row().justify_end().gap(px(8.0)).mt(px(20.0))
}

#[derive(Clone, Copy)]
struct Add {
    model: Model,
    form: Form,
    /// There was no tunnel before.
    first: bool,
    trouble: Signal<Option<String>>,
    busy: Signal<bool>,
}

impl Add {
    fn close(self) {
        self.model.adding.set(false);
    }

    fn troubled(self) -> impl IntoElement {
        dynamic(move || {
            self.trouble
                .get()
                .map(|why| form::trouble(format!("Keychain didn’t save the key: {why}")))
        })
    }

    fn hello(self) -> View {
        let model = self.model;
        // Found while the greeting is on screen.
        effect(move || {
            if model.found.with(|f| !f.is_empty()) {
                model.go(async move { model.step.set(Step::Import) });
            }
        });
        let asked = signal(false);
        effect(move || {
            if asked.get() && model.ready_client().is_some() {
                model.go(async move { model.step.set(Step::Tunnel) });
            }
        });
        view()
            .child(mark())
            .child(head(
                "Welcome to Tunnelhand",
                "It keeps the MCP servers on this Mac connected to ChatGPT, using OpenAI’s own tunnel client.",
            ))
            .child(dynamic(move || {
                let start = move |words: &'static str| {
                    finish::sun(ControlSize::Lg)
                        .on_press(move |_: &_| {
                            asked.set(true);
                            if model.ready_client().is_none() {
                                model.order(Order::Get);
                            }
                        })
                        .child(words)
                };
                let centred = |words: String| note(words).text_center().mt(px(12.0));
                match model.client.get() {
                    State::Getting(p) => view()
                        .child(
                            view()
                                .h(px(4.0))
                                .rounded(px(2.0))
                                .overflow_hidden()
                                .app_class(Some("bg-secondary".into()))
                                .child(
                                    view()
                                        .h(px(4.0))
                                        .w(relative(f32::from(p.max(2)) / 100.0))
                                        .app_class(Some("bg-cocoa".into())),
                                ),
                        )
                        .child(centred("Getting the tunnel client from OpenAI…".to_owned())),
                    State::Failed(why) => view().child(start("Try again")).child(centred(why)),
                    State::Missing => view()
                        .child(start("Get started"))
                        .child(centred("Downloads the tunnel client, about 30 MB.".to_owned())),
                    State::Old(c) => view().child(start("Get started")).child(centred(format!(
                        "Version {} of the tunnel client is too old. This downloads a new one, about 30 MB.",
                        c.version
                    ))),
                    State::Looking | State::Ready(_) => view().child(start("Get started")),
                }
            }))
    }

    /// Brings in what the tunnel client on this Mac was used for before.
    fn import(self) -> View {
        let Self {
            model,
            form,
            busy,
            trouble,
            ..
        } = self;
        let found = model.found.get_untracked();
        let picked = signal(vec![true; found.len()]);
        let one = found.len() == 1;
        let rows: Vec<View> = found
            .iter()
            .enumerate()
            .map(|(at, f)| {
                let (running, id) = (f.running, crate::panel::short(&f.tunnel.tunnel_id));
                row()
                    .gap(px(10.0))
                    .min_h(px(56.0))
                    .child(
                        checkbox()
                            .checked(move || picked.with(|p| p[at]))
                            .on_change(move |on: &bool| picked.update(|p| p[at] = *on))
                            .accessibility_label(format!("Bring in {}", f.tunnel.name)),
                    )
                    .child(
                        rest().child(body(f.tunnel.name.clone()).truncate()).child(
                            row()
                                .gap(px(7.0))
                                .child(dot(move || {
                                    if running {
                                        Phase::Connected
                                    } else {
                                        Phase::Disconnected
                                    }
                                }))
                                .child(note(format!(
                                    "{}, {id}",
                                    if running { "Running" } else { "Not running" }
                                ))),
                        ),
                    )
            })
            .collect();
        let found = stored(found);
        let bring = move || {
            if busy.get_untracked() {
                return;
            }
            busy.set(true);
            model.go(async move {
                let draft = form.draft.get_untracked();
                let key = if draft.tunnel.key == NEW_KEY {
                    match add_key(model, "This Mac", &draft.secret).await {
                        Ok(id) => id,
                        Err(why) => {
                            trouble.try_set(Some(why));
                            busy.try_set(false);
                            return;
                        }
                    }
                } else {
                    draft.tunnel.key
                };
                let picked = picked.get_untracked();
                model.config.update(|c| {
                    for (f, _) in found.get().into_iter().zip(picked).filter(|(_, p)| *p) {
                        let mut t = f.tunnel;
                        if c.twin("", &t.tunnel_id).is_some() {
                            continue;
                        }
                        t.id = config::new_id();
                        t.key.clone_from(&key);
                        // One that runs is taken as it is, without starting it again.
                        t.on = f.running;
                        c.tunnels.push(t);
                    }
                });
                model.found.set(Vec::new());
                model.adding.set(false);
            });
        };
        view()
            .child(mark())
            .child(head(
                if one {
                    "Bring in your tunnel"
                } else {
                    "Bring in your tunnels"
                },
                if one {
                    "Tunnelhand found one tunnel on this Mac."
                } else {
                    "Tunnelhand found these tunnels on this Mac."
                },
            ))
            .children(rows)
            .child(view().h(px(10.0)))
            .child(form.key())
            .child(
                note("Needed once, to reconnect later.")
                    .ml(px(104.0))
                    .mt(px(-4.0)),
            )
            .child(self.troubled())
            .child(
                foot()
                    .child(
                        finish::quiet(ControlSize::Md)
                            .on_press(move |_: &_| {
                                model.step.set(Step::Tunnel);
                                model.found.set(Vec::new());
                            })
                            .child("Start fresh"),
                    )
                    .child(
                        finish::sun(ControlSize::Md)
                            .disabled(move || {
                                busy.get()
                                    || !picked.with(|p| p.contains(&true))
                                    || !form.draft.with(Draft::has_key)
                            })
                            .on_press(move |_: &_| bring())
                            .child(if one { "Bring it in" } else { "Bring them in" }),
                    ),
            )
    }

    fn tunnel(self) -> View {
        let Self { model, form, .. } = self;
        let twin = form.twin();
        view()
            .child(
                view()
                    .items_center()
                    .mb(px(22.0))
                    .child(title("Add a tunnel", 19.0))
                    .child(
                        row()
                            .gap(px(5.0))
                            .mt(px(5.0))
                            .child(finish::muted(
                                "Create one at OpenAI, then paste its ID here.",
                            ))
                            .child(finish::link(
                                "Open tunnels",
                                "https://platform.openai.com/settings/organization/tunnels",
                            )),
                    ),
            )
            .child(form.named(
                "Name",
                form.text("Name", "Project files", false, |t| &mut t.name),
            ))
            .child(form.tunnel_id())
            .child(form.key())
            .child(
                foot()
                    .child(
                        finish::quiet(ControlSize::Md)
                            .on_press(move |_: &_| self.close())
                            .child("Cancel"),
                    )
                    .child(
                        finish::sun(ControlSize::Md)
                            .disabled(move || {
                                twin.with(Option::is_some)
                                    || form.draft.with(|d| {
                                        d.tunnel.name.trim().is_empty()
                                            || !config::valid_tunnel_id(&d.tunnel.tunnel_id)
                                            || !d.has_key()
                                    })
                            })
                            .on_press(move |_: &_| model.step.set(Step::Server))
                            .child("Continue"),
                    ),
            )
    }

    fn name(self) -> String {
        self.form.draft.with(|d| d.tunnel.name.trim().to_owned())
    }

    fn server(self) -> View {
        let Self {
            model,
            form,
            busy,
            trouble,
            ..
        } = self;
        let start = move || {
            if busy.get_untracked() {
                return;
            }
            busy.set(true);
            let mut draft = form.draft.get_untracked();
            if draft.tunnel.alias.is_empty() {
                draft.tunnel.alias = model.config.with_untracked(|c| {
                    c.free_alias(&draft.tunnel.id, &draft.tunnel.name, &client::aliases())
                });
            }
            model.go(async move {
                match form::save(model, draft, Some(true)).await {
                    Ok(tunnel) => {
                        form.draft.try_set(Draft::of(tunnel));
                        trouble.try_set(None);
                        model.step.set(Step::Connect);
                    }
                    Err(why) => drop(trouble.try_set(Some(why))),
                }
                busy.try_set(false);
            });
        };
        view()
            .child(head("Choose the MCP server", move || {
                SharedString::from(format!("What should {} connect to?", self.name()))
            }))
            .child(form.server())
            .child(self.troubled())
            .child(
                foot()
                    .child(
                        finish::quiet(ControlSize::Md)
                            .on_press(move |_: &_| model.step.set(Step::Tunnel))
                            .child("Back"),
                    )
                    .child(
                        finish::sun(ControlSize::Md)
                            .disabled(move || busy.get() || !form.draft.with(Draft::has_server))
                            .on_press(move |_: &_| start())
                            .child("Connect"),
                    ),
            )
    }

    fn connect(self) -> View {
        let Self { model, form, .. } = self;
        let id = form.draft.with_untracked(|d| d.tunnel.id.clone());
        let live = model.live_of(id.clone());
        effect(move || {
            if live.with(|l| l.phase == Phase::Connected) {
                model.go(async move { model.step.set(Step::Done) });
            }
        });
        let problem = computed(move || live.with(|l| l.problem.clone()));
        let id = stored(id);
        let back = move |to: Step| {
            // It waits, switched off, until it is right.
            model.turn(&id.get(), false);
            model.step.set(to);
        };
        view()
            .child(head(
                move || {
                    let name = self.name();
                    SharedString::from(if problem.with(Option::is_some) {
                        format!("{name} didn’t connect")
                    } else {
                        format!("Connecting {name}")
                    })
                },
                move || {
                    SharedString::from(if problem.with(Option::is_some) {
                        "Everything you filled in is kept."
                    } else {
                        "This takes a few seconds."
                    })
                },
            ))
            .child(checks(live, model.online).px(px(34.0)))
            .child(dynamic(move || {
                let (heading, more) = words::problem(&problem.get()?);
                Some(strip(BAD, heading, more, Vec::new()).mt(px(14.0)))
            }))
            .child(dynamic(move || {
                let Some(problem) = problem.get() else {
                    return foot().child(
                        finish::quiet(ControlSize::Md)
                            .on_press(move |_: &_| back(Step::Server))
                            .child("Cancel"),
                    );
                };
                use client::Trouble::{KeyRefused, Keychain, NoKey, NoTunnel};
                let to = match problem.trouble {
                    KeyRefused | NoKey | NoTunnel | Keychain => Step::Tunnel,
                    _ => Step::Server,
                };
                foot()
                    .child(
                        finish::quiet(ControlSize::Md)
                            .on_press(move |_: &_| model.order(Order::Reconnect(id.get())))
                            .child("Try again"),
                    )
                    .child(
                        finish::sun(ControlSize::Md)
                            .on_press(move |_: &_| back(to))
                            .child(match problem.trouble {
                                client::Trouble::NoClient
                                | client::Trouble::Unknown
                                | client::Trouble::InUse => "Go back",
                                other => words::fix(other),
                            }),
                    )
            }))
    }

    fn done(self) -> View {
        let Self {
            model, form, first, ..
        } = self;
        let copied = signal(false);
        let id = form.draft.with_untracked(|d| d.tunnel.tunnel_id.clone());
        let shown = id.clone();
        spawn(async {
            let _ = request_notification_permission().await;
        });
        view()
            .child(
                view()
                    .items_center()
                    .mb(px(12.0))
                    .child(chip(|| (Phase::Connected, "Connected".to_owned()))),
            )
            .child(head(
                move || SharedString::from(format!("{} is ready", self.name())),
                "Last step: add a connector for it in ChatGPT.",
            ))
            .child(
                row()
                    .min_h(px(44.0))
                    .gap(px(10.0))
                    .child(body("Tunnel ID"))
                    .child(
                        text(shown)
                            .flex_1()
                            .text_right()
                            .truncate()
                            .app_class(classes(&[MONO, "text-muted-foreground"])),
                    )
                    .child(
                        finish::quiet_icon(icons::COPY, "Copy tunnel ID")
                            .on_press(move |_: &_| finish::copy(id.clone(), copied)),
                    )
                    .child(when(
                        move || copied.get(),
                        || icon(icons::CHECK, 16.0).app_class(Some("text-ok-dot".into())),
                    )),
            )
            .child(when(first, move || {
                row()
                    .min_h(px(52.0))
                    .gap(px(14.0))
                    .child(
                        rest()
                            .child(body("Open at login"))
                            .child(note("Your tunnels connect again when you sign in.")),
                    )
                    .child(login_switch(model))
            }))
            .child(
                foot()
                    .child(
                        finish::quiet(ControlSize::Md)
                            .on_press(move |_: &_| self.close())
                            .child("Done"),
                    )
                    .child(
                        finish::sun(ControlSize::Md)
                            .on_press(move |_: &_| {
                                drop(open_url(CONNECTORS));
                                self.close();
                            })
                            .child("Open ChatGPT"),
                    ),
            )
    }
}
