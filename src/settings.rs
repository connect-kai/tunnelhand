//! The settings window: each tunnel with its health and log, the runtime keys, and the app itself.

use std::time::Duration;

use nsh_core::{
    desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes, WindowKind, WindowPosition},
    element::{
        desktop::{current_window, launch_at_login, set_launch_at_login, window},
        effect,
    },
    prelude::*,
};
use nsh_ui::{ButtonVariant, Size as ControlSize, button};

use crate::{
    client::{self, State},
    clock,
    config::{Key, Look, alias_of},
    engine::Order,
    finish::{
        self, BAD, BODY, GLAZE, MONO, NOTE, WELL, body, checks, chip, classes, dot, label, note,
        on_off, one_of, rest, row, strip, title,
    },
    form::{self, Draft, Form, text_field},
    icons::{self, icon},
    logs,
    model::{Model, Place, Step, Tab, add_key, tail},
    updates::{self, Update},
    vault, words,
};

const SIDE: f32 = 206.0;

pub fn settings_window(model: Model) -> impl IntoElement {
    let mut a = WindowAttributes::default();
    a.min_size = Some(Some(size(px(700.0), px(480.0))));
    let mut bar = TitleBarOptions::default();
    bar.style = TitleBarStyle::Hidden;
    a.title_bar = Some(bar);
    window()
        .id("settings")
        .kind(WindowKind::Normal)
        .title("Tunnelhand Settings")
        .default_size(size(px(790.0), px(620.0)))
        .default_position(WindowPosition::Center)
        .attributes(a)
        .open(move || model.settings.get())
        .on_open_change(move |e| model.settings.set(e.open))
        .content(move || {
            let this = current_window();
            effect(move || {
                model.calls.get();
                let this = this.clone();
                spawn(async move { this.focus() });
            });
            crate::panel_key(model);
            on_key("mod+w", move |_: &_| model.settings.set(false));
            settings(model)
        })
}

fn settings(model: Model) -> impl IntoElement {
    let place = computed(move || {
        let place = model.place.get();
        match &place {
            // Removed, here or in the panel.
            Place::Tunnel(id) if model.tunnel(id).is_none() => Place::General,
            _ => place,
        }
    });
    view()
        .flex_1()
        .flex_row()
        .app_class(Some("bg-background".into()))
        .child(side(model, place))
        .child(rest().child(dynamic(move || match place.get() {
            Place::Tunnel(id) => tunnel_page(model, id).into_element(),
            Place::Keys => keys_page(model).into_element(),
            Place::General => general_page(model).into_element(),
        })))
}

// --- The list on the left ----------------------------------------------------

fn side_item(
    drawn: impl IntoElement,
    name: impl IntoReactive<SharedString>,
    here: Memo<bool>,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .variant(ButtonVariant::Ghost)
        .app_class(move || {
            let shape = "w-full h-[34px] px-2.5 rounded-[9px] justify-start gap-2.5";
            classes(&[shape, if here.get() { GLAZE } else { "bg-transparent" }])
        })
        .on_press(move |_: &_| press())
        .child(
            view()
                .w(px(16.0))
                .items_center()
                .flex_shrink_0()
                .child(drawn),
        )
        .child(text(name).flex_1().truncate().app_class(move || {
            classes(&[
                BODY,
                if here.get() {
                    "font-medium text-foreground"
                } else {
                    "font-normal text-secondary-ink"
                },
            ])
        }))
}

fn side(model: Model, place: Memo<Place>) -> impl IntoElement {
    let ids = computed(move || {
        model
            .config
            .with(|c| c.tunnels.iter().map(|t| t.id.clone()).collect::<Vec<_>>())
    });
    let at = move |to: Place| computed(move || place.with(|p| *p == to));
    let ink = |markup| icon(markup, 16.0).app_class(Some("text-secondary-ink".into()));
    let never = computed(|| false);
    row()
        .w(px(SIDE + 1.0))
        .flex_shrink_0()
        .items_stretch()
        .child(
            view()
                .w(px(SIDE))
                .app_class(Some("bg-side".into()))
                .child(view().h(px(50.0)).flex_shrink_0().window_drag(true))
                .child(label("Tunnels").px(px(20.0)).pb(px(4.0)))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(10.0))
                            .pb(px(8.0))
                            .child(each(ids, Clone::clone, move |id, _| {
                                let id = id.get_untracked();
                                let live = model.live_of(id.clone());
                                let named = id.clone();
                                side_item(
                                    dot(move || live.with(|l| l.phase)),
                                    move || {
                                        SharedString::from(
                                            model.tunnel(&named).map_or(String::new(), |t| t.name),
                                        )
                                    },
                                    at(Place::Tunnel(id.clone())),
                                    move || model.place.set(Place::Tunnel(id.clone())),
                                )
                            }))
                            .child(side_item(
                                ink(icons::ADD),
                                "Add a tunnel",
                                never,
                                move || {
                                    model.open_adding(Step::Tunnel);
                                },
                            )),
                    ),
                )
                .child(
                    view()
                        .p(px(10.0))
                        .child(side_item(
                            ink(icons::KEY),
                            "Runtime keys",
                            at(Place::Keys),
                            move || {
                                model.place.set(Place::Keys);
                            },
                        ))
                        .child(side_item(
                            ink(icons::SETTINGS),
                            "General",
                            at(Place::General),
                            move || {
                                model.place.set(Place::General);
                            },
                        )),
                ),
        )
        .child(view().w(px(1.0)).app_class(Some("bg-border".into())))
}

// --- Parts -----------------------------------------------------------------

fn head() -> View {
    row()
        .gap(px(10.0))
        .px(px(28.0))
        .pt(px(20.0))
        .pb(px(14.0))
        .window_drag(true)
}

fn page(name: &'static str, inside: Vec<AnyElement>) -> View {
    view()
        .flex_1()
        .child(head().child(title(name, 19.0)))
        .child(
            scroll().flex_1().child(
                view()
                    .px(px(28.0))
                    .pt(px(4.0))
                    .pb(px(24.0))
                    .children(inside),
            ),
        )
}

fn setting(
    name: impl IntoReactive<SharedString>,
    more: impl IntoElement,
    control: impl IntoElement,
) -> View {
    row()
        .gap(px(14.0))
        .min_h(px(52.0))
        .py(px(7.0))
        .child(rest().child(body(name)).child(more))
        .child(control)
}

fn section(name: &'static str) -> View {
    view().pt(px(16.0)).pb(px(8.0)).child(label(name))
}

// --- One tunnel --------------------------------------------------------------

fn tunnel_page(model: Model, id: String) -> impl IntoElement {
    let live = model.live_of(id.clone());
    let of = id.clone();
    let tunnel = computed(move || model.tunnel(&of).unwrap_or_default());
    let on = computed(move || tunnel.with(|t| t.on));
    let draft = signal(Draft::of(tunnel.get_untracked()));
    let id = stored(id);
    view()
        .flex_1()
        .child(
            head()
                .child(
                    title(
                        move || SharedString::from(tunnel.with(|t| t.name.clone())),
                        19.0,
                    )
                    .truncate()
                    .flex_shrink(1.0),
                )
                .child(chip(move || {
                    let phase = live.with(|l| l.phase);
                    (phase, words::phase(phase).to_owned())
                }))
                .child(view().flex_1())
                .child(note("Keep connected"))
                .child(on_off("Keep connected", on, move |on| {
                    model.turn(&id.get(), on)
                })),
        )
        .child(view().px(px(28.0)).pb(px(14.0)).child(one_of(
            "Section",
            [
                (Tab::Setup, "Setup"),
                (Tab::Health, "Health"),
                (Tab::Log, "Log"),
            ],
            move || model.tab.get(),
            move |tab| model.tab.set(tab),
        )))
        .child(dynamic(move || match model.tab.get() {
            Tab::Setup => setup(model, id.get(), draft).into_element(),
            Tab::Health => health(model, id.get()).into_element(),
            Tab::Log => log_page(model, id.get()).into_element(),
        }))
}

fn setup(model: Model, id: String, draft: Signal<Draft>) -> impl IntoElement {
    let live = model.live_of(id.clone());
    let form = Form {
        model,
        draft,
        names: 128.0,
    };
    let advanced = signal(false);
    let asking = signal(false);
    let busy = signal(false);
    let trouble = signal(None::<String>);
    let id = stored(id);
    let saved = computed(move || model.tunnel(&id.get()).map(Draft::of).unwrap_or_default());
    let dirty = computed(move || draft.with(|d| saved.with(|s| d != s)));
    let on = computed(move || model.tunnel(&id.get()).is_some_and(|t| t.on));
    let twin = form.twin();
    let alias_taken = computed(move || {
        let (id, alias) = draft.with(|d| (d.tunnel.id.clone(), d.tunnel.alias.trim().to_owned()));
        alias.is_empty()
            || alias != alias_of(&alias)
            || model
                .config
                .with(|c| c.tunnels.iter().any(|t| t.id != id && t.alias == alias))
    });
    let fine = computed(move || {
        twin.with(Option::is_none)
            && !alias_taken.get()
            && draft.with(|d| {
                !d.tunnel.name.trim().is_empty()
                    && crate::config::valid_tunnel_id(&d.tunnel.tunnel_id)
                    && d.has_key()
                    && d.has_server()
            })
    });
    let save = move || {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        model.go(async move {
            match form::save(model, draft.get_untracked(), None).await {
                Ok(tunnel) => {
                    draft.try_set(Draft::of(tunnel));
                    trouble.try_set(None);
                }
                Err(why) => {
                    trouble.try_set(Some(why));
                }
            }
            busy.try_set(false);
        });
    };
    view()
        .flex_1()
        .child(
            scroll().flex_1().child(
                view()
                    .px(px(28.0))
                    .pt(px(4.0))
                    .pb(px(24.0))
                    .child(dynamic(move || {
                        let problem = live.with(|l| l.problem.clone())?;
                        let (heading, more) = words::problem(&problem);
                        Some(strip(BAD, heading, more, Vec::new()).mb(px(14.0)))
                    }))
                    .child(form.named("Name", form.text("Name", "Project files", false, |t| &mut t.name)))
                    .child(form.tunnel_id())
                    .child(form.key())
                    .child(form.server())
                    .child(
                        view().flex_row().ml(px(-10.0)).child(
                            finish::quiet(ControlSize::Sm)
                                .on_press(move |_: &_| advanced.update(|a| *a = !*a))
                                .child(
                                    finish::lead(icons::OPEN).app_class(move || {
                                        classes(&[
                                            "text-secondary-ink transition-transform duration-150",
                                            if advanced.get() { "rotate-90" } else { "rotate-0" },
                                        ])
                                    }),
                                )
                                .child("Advanced settings"),
                        ),
                    )
                    .child(when(
                        move || advanced.get(),
                        move || {
                            view()
                                .pt(px(6.0))
                                .child(form.named(
                                    "Workspace ID",
                                    view()
                                        .child(form.text("Workspace ID", "Optional", true, |t| &mut t.workspace))
                                        .child(
                                            note("Only if your key can reach more than one ChatGPT workspace.")
                                                .pt(px(5.0)),
                                        ),
                                ))
                                .child(form.named(
                                    "Organisation ID",
                                    form.text("Organisation ID", "Optional", true, |t| &mut t.organisation),
                                ))
                                .child(form.named(
                                    "Runtime alias",
                                    view()
                                        .child(form.text("Runtime alias", "", true, |t| &mut t.alias))
                                        .child(dynamic(move || {
                                            if alias_taken.get() {
                                                form::trouble(
                                                    "Use small letters, digits and hyphens, and a name no other tunnel has."
                                                        .to_owned(),
                                                )
                                            } else {
                                                note("The name the tunnel client uses for this connection.")
                                                    .pt(px(5.0))
                                            }
                                        })),
                                ))
                        },
                    ))
                    .child(finish::line().mt(px(10.0)).mb(px(8.0)))
                    .child(dynamic(move || {
                        if !asking.get() {
                            return view()
                                .flex_row()
                                .ml(px(-10.0))
                                .child(
                                    finish::quiet(ControlSize::Sm)
                                        .label_class(Some("text-destructive".into()))
                                        .on_press(move |_: &_| asking.set(true))
                                        .child("Remove tunnel…"),
                                )
                                .into_element();
                        }
                        let name = model.tunnel(&id.get()).map_or(String::new(), |t| t.name);
                        strip(
                            None,
                            format!("Remove {name}?"),
                            "It disconnects now. The tunnel itself stays in your OpenAI account.",
                            vec![
                                finish::danger(ControlSize::Sm)
                                    .on_press(move |_: &_| {
                                        let next = model.config.with_untracked(|c| {
                                            c.tunnels.iter().find(|t| t.id != id.get()).map(|t| t.id.clone())
                                        });
                                        let gone = id.get();
                                        model.place.set(next.map_or(Place::General, Place::Tunnel));
                                        model.remove(&gone);
                                    })
                                    .child("Remove")
                                    .into_element(),
                                finish::glazed(ControlSize::Sm)
                                    .on_press(move |_: &_| asking.set(false))
                                    .child("Cancel")
                                    .into_element(),
                            ],
                        )
                        .into_element()
                    })),
            ),
        )
        .child(when(
            move || dirty.get(),
            move || {
                view().child(finish::line()).child(
                    row()
                        .gap(px(8.0))
                        .px(px(28.0))
                        .py(px(12.0))
                        .child(rest().child(dynamic(move || match trouble.get() {
                            Some(why) => text(format!("Keychain didn’t save it: {why}"))
                                .app_class(classes(&[NOTE, "text-destructive"])),
                            None if on.get() => note("Saving reconnects this tunnel."),
                            None => note(""),
                        })))
                        .child(
                            finish::quiet(ControlSize::Md)
                                .on_press(move |_: &_| draft.set(saved.get_untracked()))
                                .child("Discard"),
                        )
                        .child(
                            finish::sun(ControlSize::Md)
                                .disabled(move || !fine.get() || busy.get())
                                .on_press(move |_: &_| save())
                                .child(text(move || {
                                    let on = on.get()
                                        && !draft.with(|d| saved.with(|s| d.tunnel.connects_as(&s.tunnel) && d.secret == s.secret));
                                    SharedString::from(if on { "Save and reconnect" } else { "Save" })
                                })),
                        ),
                )
            },
        ))
}

fn health(model: Model, id: String) -> impl IntoElement {
    let live = model.live_of(id.clone());
    let id = stored(id);
    let on = computed(move || model.tunnel(&id.get()).is_some_and(|t| t.on));
    let events =
        computed(move || live.with(|l| l.events.iter().take(12).cloned().collect::<Vec<_>>()));
    scroll().flex_1().child(
        view()
            .px(px(28.0))
            .pt(px(4.0))
            .pb(px(24.0))
            .child(dynamic(move || {
                let problem = live.with(|l| l.problem.clone())?;
                let (heading, more) = words::problem(&problem);
                Some(
                    strip(
                        BAD,
                        heading,
                        more,
                        vec![
                            finish::glazed(ControlSize::Sm)
                                .on_press(move |_: &_| model.fix(&id.get(), problem.trouble))
                                .child(words::fix(problem.trouble))
                                .into_element(),
                        ],
                    )
                    .mb(px(10.0)),
                )
            }))
            .child(checks(live, model.online))
            .child(
                row()
                    .gap(px(8.0))
                    .pt(px(10.0))
                    .pb(px(6.0))
                    .child(
                        finish::glazed(ControlSize::Sm)
                            .disabled(move || !on.get())
                            .on_press(move |_: &_| model.order(Order::Reconnect(id.get())))
                            .child(finish::lead(icons::REFRESH))
                            .child("Reconnect"),
                    )
                    .child(finish::copies("Copy a report", move || {
                        untracked(|| report(model, &id.get()))
                    })),
            )
            .child(section("Recent events"))
            .child(each(
                events,
                |e| (e.at, e.words.clone()),
                |event, _| {
                    let event = event.get_untracked();
                    view()
                        .flex_row()
                        .py(px(5.0))
                        .child(
                            body(clock::moment(event.at))
                                .w(px(82.0))
                                .flex_shrink_0()
                                .tabular_nums()
                                .app_class(classes(&[BODY, "text-muted-foreground"])),
                        )
                        .child(body(event.words).flex_1())
                },
            ))
            .child(when(
                move || events.with(Vec::is_empty),
                || note("Nothing happened yet."),
            )),
    )
}

/// What helps someone else to help: no key, no value of a variable.
fn report(model: Model, id: &str) -> String {
    let Some(tunnel) = model.tunnel(id) else {
        return String::new();
    };
    let live = model.live_of(id).get();
    let online = model.online.get();
    let version = |c: Option<client::Client>| c.map_or("missing".to_owned(), |c| c.version);
    let mut lines = vec![
        format!("Tunnelhand {}", version_of_app()),
        format!("Tunnel client {}", version(model.ready_client())),
        format!(
            "Tunnel {} ({})",
            tunnel.name,
            crate::panel::short(&tunnel.tunnel_id)
        ),
        format!("State: {}", words::phase(live.phase)),
    ];
    if let Some(problem) = &live.problem {
        let (heading, more) = words::problem(problem);
        lines.push(format!("Problem: {heading}. {more}"));
    }
    lines.extend(
        (0..3).map(|at| format!("{}: {}", words::CHECKS[at], words::check(at, &live, online))),
    );
    lines.push("Recent events:".to_owned());
    lines.extend(
        live.events
            .iter()
            .take(12)
            .map(|e| format!("  {}  {}", clock::moment(e.at), e.words)),
    );
    lines.join("\n")
}

fn log_page(model: Model, id: String) -> impl IntoElement {
    let alias = computed(move || model.tunnel(&id).map_or(String::new(), |t| t.alias));
    let problems = signal(false);
    let lines = signal(logs::read(&client::log_file(&alias.get_untracked())));
    set_interval(Duration::from_millis(1500), move || {
        let now = logs::read(&client::log_file(&alias.get_untracked()));
        if lines.with_untracked(|l| *l != now) {
            lines.set(now);
        }
    });
    let shown = computed(move || {
        let only = problems.get();
        // The newest first: what just happened is what one looks for.
        lines.with(|l| {
            let lines = l.iter().cloned().enumerate().rev();
            lines.filter(|(_, l)| l.bad || !only).collect::<Vec<_>>()
        })
    });
    view()
        .flex_1()
        .px(px(28.0))
        .pt(px(4.0))
        .pb(px(24.0))
        .child(
            row()
                .gap(px(8.0))
                .pb(px(12.0))
                .child(view().w(px(180.0)).child(one_of(
                    "Show",
                    [(false, "All"), (true, "Problems")],
                    move || problems.get(),
                    move |only| problems.set(only),
                )))
                .child(view().flex_1())
                .child(finish::copies("Copy", move || {
                    lines.with_untracked(|l| {
                        let lines = l.iter().map(|l| format!("{}  {}", l.time, l.words));
                        lines.collect::<Vec<_>>().join("\n")
                    })
                }))
                .child(
                    finish::quiet(ControlSize::Sm)
                        .on_press(move |_: &_| {
                            drop(reveal_path(client::log_file(&alias.get_untracked())))
                        })
                        .child(finish::lead(icons::FOLDER))
                        .child("Show in Finder"),
                ),
        )
        .child(
            view()
                .flex_1()
                .rounded(px(12.0))
                .overflow_hidden()
                .app_class(classes(&[WELL]))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(14.0))
                            .py(px(12.0))
                            .selectable(true)
                            .child(each(shown, Clone::clone, |line, _| {
                                let (_, line) = line.get_untracked();
                                view()
                                    .flex_row()
                                    .py(px(1.0))
                                    .child(
                                        text(line.time)
                                            .w(px(74.0))
                                            .flex_shrink_0()
                                            .app_class(classes(&[MONO, "text-faint"])),
                                    )
                                    .child(text(line.words).flex_1().app_class(classes(&[
                                        MONO,
                                        if line.bad {
                                            "text-destructive"
                                        } else {
                                            "text-secondary-ink"
                                        },
                                    ])))
                            }))
                            .child(when(
                                move || shown.with(Vec::is_empty),
                                move || {
                                    note(move || {
                                        SharedString::from(if problems.get() {
                                            "No problems."
                                        } else {
                                            "Nothing in the log yet."
                                        })
                                    })
                                },
                            )),
                    ),
                ),
        )
}

// --- Runtime keys --------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Doing {
    Nothing,
    Adding,
    Replacing(String),
    Removing(String),
}

fn keys_page(model: Model) -> impl IntoElement {
    let doing = signal(Doing::Nothing);
    let keys = computed(move || model.config.with(|c| c.keys.clone()));
    page(
        "Runtime keys",
        vec![
            note("Kept in Keychain on this Mac. A tunnel uses a key to sign in to OpenAI.")
                .mb(px(8.0))
                .into_element(),
            each(keys, Key::clone, move |key, _| {
                key_row(model, key.get_untracked(), doing)
            }),
            dynamic(move || match doing.get() {
                Doing::Adding => key_form(model, None, doing).into_element(),
                _ => view()
                    .flex_row()
                    .mt(px(8.0))
                    .ml(px(-10.0))
                    .child(
                        finish::quiet(ControlSize::Sm)
                            .on_press(move |_: &_| doing.set(Doing::Adding))
                            .child(finish::lead(icons::ADD))
                            .child("Add a key"),
                    )
                    .into_element(),
            }),
        ],
    )
}

fn key_row(model: Model, key: Key, doing: Signal<Doing>) -> impl IntoElement {
    let id = key.id.clone();
    let used = computed(move || {
        model
            .config
            .with(|c| c.tunnels.iter().filter(|t| t.key == id).count())
    });
    dynamic(move || {
        let id = key.id.clone();
        match doing.get() {
            Doing::Removing(which) if which == key.id => strip(
                None,
                format!("Remove {}?", key.name),
                "It is deleted from Keychain.",
                vec![
                    finish::danger(ControlSize::Sm)
                        .on_press(move |_: &_| {
                            doing.set(Doing::Nothing);
                            model.remove_key(&id);
                        })
                        .child("Remove")
                        .into_element(),
                    finish::glazed(ControlSize::Sm)
                        .on_press(move |_: &_| doing.set(Doing::Nothing))
                        .child("Cancel")
                        .into_element(),
                ],
            )
            .my(px(6.0))
            .into_element(),
            Doing::Replacing(which) if which == key.id => {
                key_form(model, Some(key.clone()), doing).into_element()
            }
            _ => {
                let (replaced, removed) = (id.clone(), id);
                let uses = match used.get() {
                    0 => "not used".to_owned(),
                    1 => "used by 1 tunnel".to_owned(),
                    n => format!("used by {n} tunnels"),
                };
                setting(
                    key.name.clone(),
                    note(format!("••••{} · {uses}", key.tail)),
                    row()
                        .gap(px(6.0))
                        .child(
                            finish::glazed(ControlSize::Sm)
                                .on_press(move |_: &_| {
                                    doing.set(Doing::Replacing(replaced.clone()))
                                })
                                .child("Replace…"),
                        )
                        .child(
                            finish::quiet_icon(icons::TRASH, "Remove key")
                                .disabled(used.get() > 0)
                                .on_press(move |_: &_| doing.set(Doing::Removing(removed.clone()))),
                        ),
                )
                .into_element()
            }
        }
    })
}

/// Asks for a new key, or for another secret of `key`.
fn key_form(model: Model, key: Option<Key>, doing: Signal<Doing>) -> impl IntoElement {
    let name = signal(key.as_ref().map_or(String::new(), |k| k.name.clone()));
    let secret = signal(String::new());
    let trouble = signal(None::<String>);
    let heading = match &key {
        Some(key) => format!("Replace {}", key.name),
        None => "Add a key".to_owned(),
    };
    let fine = move || name.with(|n| !n.trim().is_empty()) && secret.with(|s| s.trim().len() >= 8);
    let save = move || {
        let key = key.clone();
        model.go(async move {
            let (name, secret) = (name.get_untracked(), secret.get_untracked());
            let done = match key {
                None => add_key(model, &name, &secret).await.map(drop),
                Some(key) => {
                    let secret = secret.trim().to_owned();
                    let end = tail(&secret);
                    let kept = model.keep(vec![(vault::key(&key.id), Some(secret))]).await;
                    kept.map(|()| {
                        model.config.update(|c| {
                            for k in c.keys.iter_mut().filter(|k| k.id == key.id) {
                                k.name = name.trim().to_owned();
                                k.tail.clone_from(&end);
                            }
                            // They reconnect with it.
                            for t in c.tunnels.iter_mut().filter(|t| t.key == key.id) {
                                t.secrets += 1;
                            }
                        });
                    })
                }
            };
            match done {
                Ok(()) => drop(doing.try_set(Doing::Nothing)),
                Err(why) => drop(trouble.try_set(Some(why))),
            }
        });
    };
    view()
        .my(px(6.0))
        .p(px(12.0))
        .gap(px(8.0))
        .rounded(px(12.0))
        .app_class(Some("bg-muted".into()))
        .child(body(heading).font_weight(FontWeight::SEMIBOLD))
        .child(text_field(
            "Name",
            "Name, such as Work",
            false,
            move || name.get(),
            move |t| name.set(t.to_owned()),
        ))
        .child(
            text_field(
                "Runtime key",
                "sk-…",
                true,
                move || secret.get(),
                move |t| secret.set(t.to_owned()),
            )
            .masked(true),
        )
        .child(dynamic(move || {
            trouble
                .get()
                .map(|why| form::trouble(format!("Keychain didn’t save it: {why}")))
        }))
        .child(
            row()
                .gap(px(8.0))
                .child(
                    finish::sun(ControlSize::Sm)
                        .disabled(move || !fine())
                        .on_press(move |_: &_| save())
                        .child("Save"),
                )
                .child(
                    finish::glazed(ControlSize::Sm)
                        .on_press(move |_: &_| doing.set(Doing::Nothing))
                        .child("Cancel"),
                )
                .child(view().flex_1())
                .child(finish::link(
                    "Create a key",
                    "https://platform.openai.com/settings/organization/api-keys",
                )),
        )
}

// --- The app -------------------------------------------------------------------

pub fn version_of_app() -> String {
    app_info()
        .and_then(|i| i.version)
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned())
}

/// Whether the app opens at login, as macOS has it now.
pub fn login_switch(model: Model) -> impl IntoElement {
    let login = signal(false);
    spawn(async move {
        let now = launch_at_login().await;
        login.try_set(now);
    });
    on_off("Open at login", computed(move || login.get()), move |on| {
        login.set(on);
        model.go(async move {
            if let Err(why) = set_launch_at_login(on).await {
                log::warn!("opening at login could not be changed: {why:?}");
            }
            let now = launch_at_login().await;
            login.try_set(now);
        });
    })
}

fn general_page(model: Model) -> impl IntoElement {
    let config = model.config;
    page(
        "General",
        vec![
            setting(
                "Open at login",
                note("Your tunnels connect again when you sign in."),
                login_switch(model),
            ),
            setting(
                "Tell me when a tunnel fails",
                note("Only when it can’t reconnect by itself."),
                on_off(
                    "Tell me when a tunnel fails",
                    computed(move || config.with(|c| c.notify)),
                    move |on| config.update(|c| c.notify = on),
                ),
            ),
            setting(
                "Appearance",
                view(),
                view().w(px(250.0)).child(one_of(
                    "Appearance",
                    [
                        (Look::Automatic, "Automatic"),
                        (Look::Light, "Light"),
                        (Look::Dark, "Dark"),
                    ],
                    move || config.with(|c| c.look),
                    move |look| config.update(|c| c.look = look),
                )),
            ),
            section("Updates"),
            update_setting(model),
            section("Tunnel client"),
            client_setting(model),
            found_setting(model),
        ]
        .into_iter()
        .map(IntoElement::into_element)
        .collect(),
    )
}

fn update_setting(model: Model) -> View {
    let config = model.config;
    setting(
        "Update automatically",
        note(move || {
            let version = version_of_app();
            SharedString::from(model.update.with(|u| match u {
                Update::None => format!("Tunnelhand {version}."),
                Update::Ready(found) => {
                    format!("Tunnelhand {} is ready. You have {version}.", found.version)
                }
                Update::Getting(p) => format!("Getting the new version, {p}%."),
                Update::Failed(why) => format!("The update didn’t work: {why}"),
            }))
        }),
        row()
            .gap(px(14.0))
            .child(dynamic(move || {
                let ready = model.update.with(|u| match u {
                    Update::Getting(_) => None,
                    Update::Ready(_) => Some(true),
                    _ => Some(false),
                })?;
                Some(if ready {
                    finish::sun(ControlSize::Sm)
                        .on_press(move |_: &_| updates::install(model))
                        .child("Update now")
                } else {
                    finish::glazed(ControlSize::Sm)
                        .on_press(move |_: &_| updates::check(model))
                        .child("Check now")
                })
            }))
            .child(on_off(
                "Update automatically",
                computed(move || config.with(|c| c.update)),
                move |on| config.update(|c| c.update = on),
            )),
    )
}

fn client_setting(model: Model) -> View {
    let get = move |words: &'static str| {
        finish::glazed(ControlSize::Sm)
            .on_press(move |_: &_| model.order(Order::Get))
            .child(words)
    };
    setting(
        move || {
            SharedString::from(model.client.with(|c| match c {
                State::Looking => "Looking for it…".to_owned(),
                State::Missing => "Not on this Mac".to_owned(),
                State::Old(c) => format!("Version {} is too old", c.version),
                State::Getting(p) => format!("Getting it from OpenAI, {p}%"),
                State::Failed(_) => "It could not be downloaded".to_owned(),
                State::Ready(c) => format!("Version {}", c.version),
            }))
        },
        text(move || {
            SharedString::from(model.client.with(|c| match c {
                State::Old(c) | State::Ready(c) => c.path.to_string_lossy().into_owned(),
                State::Failed(why) => why.clone(),
                _ => "OpenAI’s own program, which carries the traffic.".to_owned(),
            }))
        })
        .app_class(move || {
            let path = model
                .client
                .with(|c| matches!(c, State::Old(_) | State::Ready(_)));
            classes(&[if path { MONO } else { NOTE }, "text-muted-foreground"])
        }),
        row()
            .gap(px(8.0))
            .child(dynamic(move || {
                model.client.with(|c| match c {
                    State::Missing | State::Old(_) => Some(get("Download")),
                    State::Failed(_) => Some(get("Try again")),
                    _ => None,
                })
            }))
            .child(
                finish::glazed(ControlSize::Sm)
                    .on_press(move |_: &_| {
                        model.go(async move {
                            let chosen = file_dialog()
                                .title("Choose the tunnel client")
                                .open_file()
                                .await;
                            if let Ok(Some(path)) = chosen {
                                let path = path.to_string_lossy().into_owned();
                                model.config.update(|c| c.client = path);
                            }
                        });
                    })
                    .child("Choose…"),
            ),
    )
}

fn found_setting(model: Model) -> View {
    let asked = signal(None::<u32>);
    effect(move || {
        let answers = model.finds.get();
        if asked.get_untracked().is_some_and(|n| n < answers)
            && model.found.with_untracked(|f| !f.is_empty())
        {
            asked.set(None);
            model.open_adding(Step::Import);
        }
    });
    setting(
        "Tunnels started elsewhere",
        note(move || {
            let none = asked.get().is_some_and(|n| n < model.finds.get());
            SharedString::from(if none {
                "No other tunnels found."
            } else {
                "Looks for tunnels already set up on this Mac."
            })
        }),
        finish::glazed(ControlSize::Sm)
            .on_press(move |_: &_| {
                asked.set(Some(model.finds.get_untracked()));
                model.order(Order::Find);
            })
            .child("Look now"),
    )
}
