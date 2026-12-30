//! The menu bar item and the panel it opens: how the tunnels are, and everyday controls.

use std::time::{Duration, Instant};

use nsh_core::{
    desktop::{SizeToContent, WindowAttributes, WindowKind, WindowPosition},
    element::{
        ImageSrc,
        desktop::{MenuItem, displays, set_tray, tray, window},
        effect,
    },
    prelude::{Align as MenuAlign, *},
};
use nsh_ui::{
    ButtonVariant, Size as ControlSize, button, dropdown_menu, dropdown_menu_item,
    dropdown_menu_separator,
};

use crate::{
    engine::{Order, Phase},
    finish::{
        self, BAD, CALM, MENU, MONO, body, checks, chip, classes, dot, muted, note, on_off, rest,
        row, strip, title,
    },
    icons::{self, icon},
    model::{Model, Place, Step, Tab, overall},
    updates, words,
};

const WIDTH: f32 = 376.0;
/// From the edge to the words. Rows light up 10 points further out on both sides.
const PAD: f32 = 18.0;
const ROW_PAD: f32 = 10.0;

// --- The menu bar item -----------------------------------------------------

/// Sets the menu bar item and returns the panel it opens.
pub fn menu_bar_item(model: Model) -> impl IntoElement {
    let open = model.panel;
    let at = signal(None::<Bounds<Points>>);
    let closed = stored(None::<Instant>);
    let now = computed(move || {
        model
            .config
            .with(|c| model.live.with(|l| overall(c, l, model.online.get())))
    });
    effect(move || {
        let (phase, words) = now.get();
        let drawn = match phase {
            Phase::Connected => icons::tray::ON,
            Phase::Connecting | Phase::Reconnecting => icons::tray::WORKING,
            Phase::Failed => icons::tray::FAILED,
            Phase::Disconnected => icons::tray::OFF,
        };
        let any = phase != Phase::Disconnected;
        let mut items = Vec::new();
        if any {
            items.push(
                MenuItem::new("Reconnect all").on_select(move || model.order(Order::ReconnectAll)),
            );
        }
        items.push(
            MenuItem::new("Settings…")
                .on_select(move || model.open_settings(Place::General, Tab::Setup)),
        );
        items.push(MenuItem::separator());
        items.push(MenuItem::new("Quit Tunnelhand").on_select(move || model.quit()));
        set_tray(
            tray()
                .icon(ImageSrc::svg_markup(drawn))
                .tooltip(format!("Tunnelhand, {}", words.to_lowercase()))
                .on_click(move |e| {
                    // The press that closed it by taking the focus away ends as this click.
                    let just_closed = closed
                        .get()
                        .is_some_and(|c: Instant| c.elapsed() < Duration::from_millis(300));
                    if open.get_untracked() || just_closed {
                        open.set(false);
                        return;
                    }
                    at.set(e.bounds);
                    open.set(true);
                })
                .menu(items),
        );
    });
    dynamic(move || {
        open.get().then(|| {
            panel_window(model, at.get_untracked(), move || {
                closed.replace(Some(Instant::now()));
                open.set(false);
            })
        })
    })
}

#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

impl From<Bounds<Points>> for Area {
    fn from(b: Bounds<Points>) -> Self {
        Self {
            x: b.origin.x.0,
            y: b.origin.y.0,
            width: b.size.width.0,
            height: b.size.height.0,
        }
    }
}

fn panel_window(
    model: Model,
    under: Option<Bounds<Points>>,
    close: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let all: Vec<Area> = untracked(|| displays().iter().map(|d| d.bounds.into()).collect());
    let main = all.first().copied().unwrap_or(Area {
        x: 0.0,
        y: 0.0,
        width: 1440.0,
        height: 900.0,
    });
    // Without a place for the menu bar item, the top right corner, where it is.
    let (middle, top) = under
        .map(Area::from)
        .map_or((main.x + main.width, main.y + 30.0), |b| {
            (b.x + b.width / 2.0, b.y + b.height)
        });
    let display = all
        .into_iter()
        .find(|d| (d.x..=d.x + d.width).contains(&middle) && (d.y..d.y + d.height).contains(&top))
        .unwrap_or(main);
    // Whole on the display of its menu bar item, which can be close to the edge.
    let left = (middle - WIDTH / 2.0)
        .min(display.x + display.width - WIDTH - 8.0)
        .max(display.x + 8.0);
    let most = px(display.y + display.height - top - 24.0);
    let mut a = WindowAttributes::default();
    a.transparent = Some(true);
    a.shadow = Some(true);
    a.size_to_content = Some(SizeToContent::Height);
    window()
        .id("panel")
        .kind(WindowKind::Popup)
        .title("Tunnelhand")
        .default_size(size(px(WIDTH), px(320.0)))
        .default_position(WindowPosition::At(point(px(left), px(top + 6.0))))
        .attributes(a)
        .open(true)
        .on_open_change(move |_| close())
        .content(move || {
            on_key("mod+,", move |_: &_| {
                model.open_settings(Place::General, Tab::Setup)
            });
            on_key("mod+q", move |_: &_| model.quit());
            let page = signal(None::<String>);
            let any = computed(move || model.config.with(|c| !c.tunnels.is_empty()));
            view()
                .w_full()
                .max_h(most)
                .rounded(px(14.0))
                .overflow_hidden()
                .border(px(1.0))
                .app_class(Some("bg-popover border-border".into()))
                .child(dynamic(move || {
                    let page_of = page
                        .get()
                        .filter(|id| untracked(|| model.tunnel(id)).is_some());
                    match page_of {
                        _ if !any.get() => empty_page(model).into_element(),
                        Some(id) => tunnel_page(model, id, page).into_element(),
                        None => main_page(model, page).into_element(),
                    }
                }))
        })
}

// --- Parts -----------------------------------------------------------------

/// What is between the rows, in line with their words.
fn inset() -> View {
    view().mx(px(ROW_PAD))
}

/// A whole row to press.
fn pressed(drawn: Vec<AnyElement>, press: impl Fn() + 'static) -> impl IntoElement {
    button()
        .variant(ButtonVariant::Ghost)
        .app_class(Some(
            "w-full h-11 px-2.5 rounded-[10px] justify-start font-normal".into(),
        ))
        .on_press(move |_: &_| press())
        .child(
            rest()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .children(drawn),
        )
}

fn page() -> View {
    view().px(px(PAD - ROW_PAD)).pt(px(10.0)).pb(px(8.0))
}

fn empty_page(model: Model) -> impl IntoElement {
    let found = computed(move || model.found.with(|f| !f.is_empty()));
    view()
        .p(px(PAD))
        .child(dynamic(move || {
            let (heading, more, act, step) = if found.get() {
                (
                    "Tunnels found on this Mac",
                    "Bring them in, and they stay connected from here.",
                    "Bring them in",
                    Step::Import,
                )
            } else {
                (
                    "No tunnels yet",
                    "A tunnel lets ChatGPT use an MCP server on this Mac, without opening it to the internet.",
                    "Set up a tunnel",
                    if model.ready_client().is_some() { Step::Tunnel } else { Step::Hello },
                )
            };
            view()
                .child(title(heading, 15.0))
                .child(muted(more).mt(px(4.0)).mb(px(16.0)))
                .child(
                    finish::sun(ControlSize::Md)
                        .on_press(move |_: &_| model.open_adding(step))
                        .child(act),
                )
        }))
        .child(
            view().mt(px(6.0)).child(
                finish::quiet(ControlSize::Md)
                    .on_press(move |_: &_| model.quit())
                    .child("Quit Tunnelhand"),
            ),
        )
}

// --- The main page ---------------------------------------------------------

fn main_page(model: Model, page_now: Signal<Option<String>>) -> impl IntoElement {
    let ids = computed(move || {
        model
            .config
            .with(|c| c.tunnels.iter().map(|t| t.id.clone()).collect::<Vec<_>>())
    });
    scroll().w_full().child(
        page()
            .child(header(model))
            .child(notice(model, page_now))
            .child(
                view()
                    .pt(px(2.0))
                    .pb(px(6.0))
                    .child(each(ids, Clone::clone, move |id, _| {
                        tunnel_row(model, id.get_untracked(), page_now)
                    })),
            )
            .child(finish::line().mx(px(ROW_PAD)))
            .child(
                row()
                    .pt(px(6.0))
                    .gap(px(4.0))
                    .child(rest().child(pressed(
                        vec![
                            finish::lead(icons::ADD).into_element(),
                            body("Add a tunnel").into_element(),
                        ],
                        move || {
                            let ready = untracked(|| model.ready_client()).is_some();
                            model.open_adding(if ready { Step::Tunnel } else { Step::Hello });
                        },
                    )))
                    .child(
                        button()
                            .variant(ButtonVariant::Ghost)
                            .app_class(Some("w-11 h-11 px-0 rounded-[10px]".into()))
                            .accessibility_label("Settings")
                            .on_press(move |_: &_| model.open_settings(Place::General, Tab::Setup))
                            .child(
                                icon(icons::SETTINGS, 16.0)
                                    .app_class(Some("text-secondary-ink".into())),
                            ),
                    ),
            ),
    )
}

fn header(model: Model) -> impl IntoElement {
    let item = |words: &'static str| {
        dropdown_menu_item()
            .app_class(Some("h-9 rounded-[8px] px-2.5".into()))
            .label_class(Some("text-[13.5px]".into()))
            .child(words)
    };
    inset()
        .mr(px(2.0))
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .min_h(px(40.0))
        .child(title("Tunnels", 15.0).flex_1())
        .child(chip(move || {
            model
                .config
                .with(|c| model.live.with(|l| overall(c, l, model.online.get())))
        }))
        .child(
            dropdown_menu()
                .align(MenuAlign::End)
                .content_class(classes(&["w-[212px]", MENU]))
                .trigger(finish::quiet_icon(icons::MORE, "More"))
                .child(
                    item("Reconnect all").on_select(move |_: &_| model.order(Order::ReconnectAll)),
                )
                .child(item("Disconnect all").on_select(move |_: &_| model.turn_all_off()))
                .child(dropdown_menu_separator())
                .child(item("Check for updates…").on_select(move |_: &_| updates::check(model)))
                .child(item("Quit Tunnelhand").on_select(move |_: &_| model.quit())),
        )
}

/// What needs the user, above the tunnels.
fn notice(model: Model, page: Signal<Option<String>>) -> impl IntoElement {
    let failed = computed(move || {
        let live = model.live.get();
        model.config.with(|c| {
            c.tunnels.iter().find_map(|t| {
                let l = live
                    .get(&t.id)
                    .filter(|l| t.on && l.phase == Phase::Failed)?;
                Some((t.id.clone(), t.name.clone(), l.problem.clone()?))
            })
        })
    });
    let offline = computed(move || {
        !model.online.get() && model.config.with(|c| c.tunnels.iter().any(|t| t.on))
    });
    dynamic(move || {
        let shown = if offline.get() {
            strip(
                CALM,
                "This Mac is offline",
                "Tunnels reconnect when the network is back.",
                Vec::new(),
            )
        } else {
            let (id, name, problem) = failed.get()?;
            let to = id.clone();
            strip(
                BAD,
                format!("{name} can’t connect"),
                format!("{}.", words::problem(&problem).0),
                vec![
                    finish::glazed(ControlSize::Sm)
                        .on_press(move |_: &_| model.fix(&to, problem.trouble))
                        .child(words::fix(problem.trouble))
                        .into_element(),
                    finish::quiet(ControlSize::Sm)
                        .on_press(move |_: &_| page.set(Some(id.clone())))
                        .child("Details")
                        .into_element(),
                ],
            )
        };
        Some(shown.mx(px(ROW_PAD)).mt(px(6.0)).mb(px(8.0)))
    })
}

fn tunnel_row(model: Model, id: String, page: Signal<Option<String>>) -> impl IntoElement {
    let live = model.live_of(id.clone());
    let (named, shown) = (id.clone(), id.clone());
    let tunnel = computed(move || model.tunnel(&named).unwrap_or_default());
    let now = clock_tick();
    row()
        .group()
        .min_h(px(54.0))
        .px(px(ROW_PAD))
        .gap(px(10.0))
        .rounded(px(10.0))
        .app_class(Some("hover:bg-muted transition-colors duration-100".into()))
        .role(AccessibilityRole::Button)
        .label(move || SharedString::from(format!("{}, details", tunnel.with(|t| t.name.clone()))))
        .on_press(move |_: &PressEvent| page.set(Some(shown.clone())))
        .child(
            rest()
                .child(body(move || SharedString::from(tunnel.with(|t| t.name.clone()))).truncate())
                .child(
                    row()
                        .gap(px(7.0))
                        .child(dot(move || live.with(|l| l.phase)))
                        .child(
                            note(move || {
                                now.get();
                                SharedString::from(
                                    live.with(|l| words::line(l, model.online.get())),
                                )
                            })
                            .truncate()
                            .flex_shrink(1.0),
                        ),
                ),
        )
        .child(icon(icons::OPEN, 16.0).app_class(Some(
            "text-faint opacity-0 group-hover:opacity-100 transition-opacity duration-100".into(),
        )))
        .child(on_off(
            format!("Connect {}", tunnel.with_untracked(|t| t.name.clone())),
            computed(move || tunnel.with(|t| t.on)),
            move |on| model.turn(&id, on),
        ))
}

/// Changes now and then, for words that say how long something lasts.
fn clock_tick() -> Signal<u32> {
    let tick = signal(0);
    set_interval(Duration::from_secs(15), move || tick.update(|n| *n += 1));
    tick
}

// --- One tunnel --------------------------------------------------------------

fn tunnel_page(model: Model, id: String, page_now: Signal<Option<String>>) -> impl IntoElement {
    let live = model.live_of(id.clone());
    let of = id.clone();
    let tunnel = computed(move || model.tunnel(&of).unwrap_or_default());
    let on = computed(move || tunnel.with(|t| t.on));
    let id = stored(id);
    let copied = signal(false);
    scroll().w_full().child(
        page()
            .child(
                row()
                    .gap(px(4.0))
                    .min_h(px(40.0))
                    .pr(px(ROW_PAD))
                    .child(
                        finish::quiet_icon(icons::BACK, "Back")
                            .on_press(move |_: &_| page_now.set(None)),
                    )
                    .child(
                        title(
                            move || SharedString::from(tunnel.with(|t| t.name.clone())),
                            15.0,
                        )
                        .flex_1()
                        .truncate(),
                    )
                    .child(chip(move || {
                        let phase = live.with(|l| l.phase);
                        (phase, words::phase(phase).to_owned())
                    })),
            )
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
                            finish::quiet(ControlSize::Sm)
                                .on_press(move |_: &_| model.order(Order::Reconnect(id.get())))
                                .child("Try again")
                                .into_element(),
                        ],
                    )
                    .mx(px(ROW_PAD))
                    .my(px(8.0)),
                )
            }))
            .child(
                checks(live, model.online)
                    .mx(px(ROW_PAD))
                    .pt(px(6.0))
                    .pb(px(8.0)),
            )
            .child(
                row()
                    .mx(px(ROW_PAD))
                    .min_h(px(44.0))
                    .child(body("Keep connected").flex_1())
                    .child(on_off("Keep connected", on, move |on| {
                        model.turn(&id.get(), on)
                    })),
            )
            .child(pressed(
                vec![
                    body("Tunnel ID").flex_shrink_0().into_element(),
                    text(move || SharedString::from(tunnel.with(|t| short(&t.tunnel_id))))
                        .flex_1()
                        .text_right()
                        .truncate()
                        .app_class(classes(&[MONO, "text-muted-foreground"]))
                        .into_element(),
                    dynamic(move || {
                        finish::lead(if copied.get() {
                            icons::CHECK
                        } else {
                            icons::COPY
                        })
                    }),
                ],
                move || finish::copy(tunnel.with_untracked(|t| t.tunnel_id.clone()), copied),
            ))
            .child(pressed(
                vec![
                    body("Recent log").flex_1().into_element(),
                    icon(icons::OPEN, 16.0)
                        .app_class(Some("text-faint".into()))
                        .into_element(),
                ],
                move || model.open_settings(Place::Tunnel(id.get()), Tab::Log),
            ))
            .child(finish::line().mx(px(ROW_PAD)).mt(px(6.0)))
            .child(
                row()
                    .pt(px(8.0))
                    .child(
                        finish::quiet(ControlSize::Sm)
                            .disabled(move || !on.get())
                            .on_press(move |_: &_| model.order(Order::Reconnect(id.get())))
                            .child(finish::lead(icons::REFRESH))
                            .child("Reconnect"),
                    )
                    .child(view().flex_1())
                    .child(
                        finish::quiet(ControlSize::Sm)
                            .on_press(move |_: &_| {
                                model.open_settings(Place::Tunnel(id.get()), Tab::Setup);
                            })
                            .child(finish::lead(icons::TUNE))
                            .child("Edit"),
                    ),
            ),
    )
}

/// The start and the end of a long ID.
pub fn short(id: &str) -> String {
    let count = id.chars().count();
    if count <= 20 {
        return id.to_owned();
    }
    let start: String = id.chars().take(11).collect();
    let end: String = id.chars().skip(count - 4).collect();
    format!("{start}…{end}")
}
