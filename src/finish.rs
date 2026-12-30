//! How things look and feel: what the theme's tokens (`theme.json`) can't say, as classes, and the
//! small parts every surface is made of.

use nsh_core::{LiveRegion, prelude::*};
use nsh_ui::{
    ButtonElement, ButtonVariant, Size as ControlSize, button, switch, toggle_group,
    toggle_group_item,
};

use crate::{
    engine::{Check, Live, Phase},
    icons::{self, icon},
    words,
};

pub fn classes(parts: &[&str]) -> Option<SharedString> {
    Some(SharedString::from(parts.join(" ")))
}

fn class(one: &'static str) -> Option<SharedString> {
    Some(one.into())
}

/// A raised surface: buttons and what is picked in a well.
pub const GLAZE: &str = "bg-linear-to-b from-white to-[#f6f5f1] \
    shadow-[inset_0_1px_0_#ffffff,0_0_0_1px_#1f22231f,0_1px_2px_#1f222312,0_3px_7px_-4px_#1f222324] \
    dark:from-[#2e2e2e] dark:to-[#242424] \
    dark:shadow-[inset_0_1px_0_#ffffff12,0_0_0_1px_#ffffff1a,0_1px_2px_#00000066]";
const GLAZE_STATES: &str = "hover:from-white hover:to-[#fbfaf8] active:from-[#f1f0eb] \
    active:to-[#f7f6f2] dark:hover:from-[#343434] dark:hover:to-[#2b2b2b] \
    dark:active:from-[#1c1c1c] dark:active:to-[#222222]";
const SUN: &str = "bg-linear-to-b from-[#ffcd52] via-[#ffbb17] via-55% to-[#f7ae07] \
    shadow-[inset_0_1px_0_#ffffffb3,inset_0_-1px_0_#96500038,0_1px_2px_#7639112e,0_3px_6px_-4px_#7639114d] \
    hover:from-[#ffd56a] hover:via-[#ffc233] hover:to-[#fbb51a] \
    active:from-[#f5ac08] active:via-[#fbb414] active:to-[#ffbb17]";
const DANGER: &str = "bg-linear-to-b from-[#e5484d] via-[#dc2626] via-60% to-[#c81e1e] text-white \
    shadow-[inset_0_1px_0_#ffffff40,0_1px_2px_#7f1d1d40]";
/// A recess that holds a choice.
pub const WELL: &str = "bg-linear-to-b from-[#efeee9] to-[#f3f2ee] \
    shadow-[inset_0_1px_3px_#1f22231a,inset_0_0_0_1px_#1f22230f] \
    dark:from-[#0f0f0f] dark:to-[#151515] \
    dark:shadow-[inset_0_1px_3px_#00000080,inset_0_0_0_1px_#ffffff14]";
/// A field to fill in or to choose with.
pub const FIELD: &str = "border-0 bg-white \
    shadow-[inset_0_1px_2px_#1f222314,0_0_0_1px_#1f222324] \
    dark:bg-[#151515] dark:shadow-[inset_0_1px_2px_#00000066,0_0_0_1px_#ffffff24]";
pub const MENU: &str = "rounded-[12px] border-0 p-1 bg-white dark:bg-[#262626] \
    shadow-[0_0_0_1px_#1f22231a,0_12px_28px_-10px_#1f222347] \
    dark:shadow-[0_0_0_1px_#ffffff1f,0_12px_28px_-10px_#000000b3]";

// --- Words -----------------------------------------------------------------

pub const BODY: &str = "text-[13.5px] leading-5 tracking-[-0.006em]";
pub const NOTE: &str = "text-[12.5px] leading-[18px]";
pub const MONO: &str = "font-[ui-monospace] text-[12px] leading-[18px]";

/// The name of a surface.
pub fn title(words: impl IntoReactive<SharedString>, size: f32) -> Text {
    text(words)
        .role(AccessibilityRole::Header)
        .text_size(px(size))
        .line_height(px((size * 1.35).round()))
        .font_weight(FontWeight::SEMIBOLD)
        .app_class(class("font-heading tracking-[-0.012em] text-foreground"))
}

pub fn body(words: impl IntoReactive<SharedString>) -> Text {
    text(words).app_class(classes(&[BODY, "text-foreground"]))
}

pub fn muted(words: impl IntoReactive<SharedString>) -> Text {
    text(words).app_class(classes(&[BODY, "text-muted-foreground"]))
}

/// Says more about what is above it.
pub fn note(words: impl IntoReactive<SharedString>) -> Text {
    text(words).app_class(classes(&[NOTE, "text-muted-foreground"]))
}

/// Names what is below it.
pub fn label(words: impl IntoReactive<SharedString>) -> Text {
    note(words).font_weight(FontWeight::MEDIUM)
}

pub fn row() -> View {
    view().flex_row().items_center()
}

/// Takes the room that is left, and lets long words be cut.
pub fn rest() -> View {
    view().flex_1().min_w(px(0.0))
}

pub fn line() -> View {
    view()
        .h(px(1.0))
        .flex_shrink_0()
        .app_class(class("bg-border"))
}

// --- Buttons ---------------------------------------------------------------

fn shaped(size: ControlSize) -> &'static str {
    match size {
        ControlSize::Lg => "rounded-[12px] px-[18px] text-[14.5px] font-medium",
        ControlSize::Sm => "rounded-[8px] px-2.5 text-[13px] font-medium",
        _ => "rounded-[10px] px-3.5 text-[13.5px] font-medium",
    }
}

pub fn glazed(size: ControlSize) -> ButtonElement {
    button()
        .variant(ButtonVariant::Secondary)
        .size(size)
        .app_class(classes(&[shaped(size), GLAZE, GLAZE_STATES]))
}

/// The one thing to do next. At most one on a surface.
pub fn sun(size: ControlSize) -> ButtonElement {
    button().size(size).app_class(classes(&[shaped(size), SUN]))
}

pub fn danger(size: ControlSize) -> ButtonElement {
    button()
        .variant(ButtonVariant::Destructive)
        .size(size)
        .app_class(classes(&[shaped(size), DANGER]))
}

pub fn quiet(size: ControlSize) -> ButtonElement {
    button()
        .variant(ButtonVariant::Ghost)
        .size(size)
        .app_class(classes(&[shaped(size), "text-secondary-ink"]))
}

/// An icon in front of the words of a button.
pub fn lead(markup: &str) -> Svg {
    icon(markup, 16.0).app_class(class("text-secondary-ink"))
}

/// A quiet button with only an icon.
pub fn quiet_icon(markup: &str, name: impl Into<SharedString>) -> ButtonElement {
    icon_button(markup, name, "text-secondary-ink")
}

pub fn icon_button(
    markup: &str,
    name: impl Into<SharedString>,
    ink: &'static str,
) -> ButtonElement {
    button()
        .variant(ButtonVariant::Ghost)
        .size(ControlSize::Sm)
        .app_class(class("w-8 px-0 rounded-[8px]"))
        .accessibility_label(name.into())
        .child(icon(markup, 16.0).app_class(class(ink)))
}

/// Words that lead out of the app.
pub fn link(words: &'static str, to: &'static str) -> ButtonElement {
    button()
        .variant(ButtonVariant::Ghost)
        .size(ControlSize::Sm)
        .app_class(class(
            "h-[18px] px-0 gap-1 rounded-[4px] text-[12.5px] font-medium text-secondary-ink \
             underline hover:bg-transparent hover:text-foreground dark:hover:bg-transparent",
        ))
        .on_press(move |_: &_| drop(open_url(to)))
        .child(words)
        .child(icon(icons::OUT, 12.0).app_class(class("text-secondary-ink")))
}

/// Copies what `words` gives, and says so for a moment.
pub fn copies(name: &'static str, words: impl Fn() -> String + 'static) -> ButtonElement {
    let done = signal(false);
    quiet(ControlSize::Sm)
        .on_press(move |_: &_| copy(words(), done))
        .child(dynamic(move || {
            lead(if done.get() {
                icons::CHECK
            } else {
                icons::COPY
            })
        }))
        .child(text(move || {
            SharedString::from(if done.get() { "Copied" } else { name })
        }))
}

pub fn copy(words: String, done: Signal<bool>) {
    spawn(async move {
        if set_clipboard_text(words).await == ClipboardWrite::Failed {
            log::warn!("the clipboard did not take it");
            return;
        }
        done.set(true);
        timer(std::time::Duration::from_millis(1400)).await;
        done.try_set(false);
    });
}

pub fn on_off(
    name: impl Into<SharedString>,
    on: Memo<bool>,
    set: impl Fn(bool) + 'static,
) -> impl IntoElement {
    switch()
        .checked(move || on.get())
        .on_change(move |on: &bool| set(*on))
        .accessibility_label(name.into())
}

/// One of a few, side by side in a well.
pub fn one_of<T: Copy + PartialEq + 'static, const N: usize>(
    name: &'static str,
    options: [(T, &'static str); N],
    now: impl Fn() -> T + Copy + 'static,
    set: impl Fn(T) + 'static,
) -> impl IntoElement {
    toggle_group()
        .size(ControlSize::Sm)
        .role(AccessibilityRole::Radiogroup)
        .accessibility_label(name)
        .app_class(classes(&["w-full h-9 p-[2px] gap-0 rounded-[10px]", WELL]))
        .value(move || {
            let chosen = options.iter().find(|(v, _)| *v == now());
            Some(
                chosen
                    .map(|(_, name)| SharedString::from(*name))
                    .into_iter()
                    .collect(),
            )
        })
        .on_change(move |value: &Vec<SharedString>| {
            let chosen =
                |(_, name): &&(T, &str)| value.first().is_some_and(|v| v.as_str() == *name);
            if let Some((v, _)) = options.iter().find(chosen) {
                set(*v);
            }
        })
        .children(options.map(|(value, name)| {
            let on = move || now() == value;
            toggle_group_item()
                .value(name)
                .app_class(move || {
                    let shape = "flex-1 h-8 min-w-0 px-0 rounded-[8px] border-0";
                    classes(&[shape, if on() { GLAZE } else { "bg-transparent" }])
                })
                .label_class(move || {
                    classes(&[
                        "text-[13px] tracking-[-0.006em]",
                        if on() {
                            "font-medium text-foreground"
                        } else {
                            "font-normal text-muted-foreground"
                        },
                    ])
                })
                .child(name)
        }))
}

// --- How a tunnel is ---------------------------------------------------------

fn dot_class(phase: Phase) -> &'static str {
    match phase {
        Phase::Connected => "bg-ok-dot",
        Phase::Connecting | Phase::Reconnecting => "bg-warn-dot motion-safe:animate-pulse",
        Phase::Failed => "bg-destructive",
        Phase::Disconnected => "border-[1.5px] border-faint",
    }
}

pub fn dot(phase: impl Fn() -> Phase + 'static) -> View {
    view()
        .size(px(6.0))
        .rounded(px(3.0))
        .flex_shrink_0()
        .app_class(move || class(dot_class(phase())))
}

/// A state in a word.
pub fn chip(of: impl Fn() -> (Phase, String) + 'static) -> impl IntoElement {
    dynamic(move || {
        let (phase, words) = of();
        let (back, ink) = match phase {
            Phase::Connected => ("bg-ok-soft", "text-ok"),
            Phase::Connecting | Phase::Reconnecting => ("bg-warn-soft", "text-warn"),
            Phase::Failed => ("bg-bad-soft", "text-destructive"),
            Phase::Disconnected => ("bg-secondary", "text-secondary-ink"),
        };
        row()
            .flex_shrink_0()
            .gap(px(7.0))
            .h(px(22.0))
            .pl(px(8.0))
            .pr(px(9.0))
            .rounded(px(11.0))
            .app_class(class(back))
            .child(dot(move || phase))
            .child(text(words).app_class(classes(&["text-[12px] leading-4 font-medium", ink])))
    })
}

pub fn checks(live: Memo<Live>, online: Memo<bool>) -> View {
    view().children((0..3).map(move |at| {
        dynamic(move || {
            let (check, said) = live.with(|l| (l.checks[at], words::check(at, l, online.get())));
            let (mark, ink) = match check {
                Check::Good => (icons::YES, "text-ok-dot"),
                Check::Bad => (icons::NO, "text-destructive"),
                Check::Doing => (icons::DOING, "text-warn-dot motion-safe:animate-spin"),
                Check::Waiting => (icons::WAITING, "text-faint"),
            };
            row()
                .gap(px(10.0))
                .min_h(px(34.0))
                .child(icon(mark, 16.0).app_class(class(ink)))
                .child(body(words::CHECKS[at]).flex_1())
                .child(muted(said).truncate().flex_shrink(1.0))
        })
    }))
}

/// Something to know or to answer.
pub fn strip(
    mark: Option<(&'static str, &'static str)>,
    heading: impl Into<SharedString>,
    more: impl Into<SharedString>,
    answers: Vec<AnyElement>,
) -> View {
    view()
        .flex_row()
        .p(px(12.0))
        .gap(px(10.0))
        .rounded(px(12.0))
        .app_class(class("bg-muted"))
        .accessibility_live_region(|| LiveRegion::Polite)
        .children(mark.map(|(mark, ink)| icon(mark, 16.0).mt(px(2.0)).app_class(class(ink))))
        .child(
            rest()
                .child(body(heading.into()).font_weight(FontWeight::SEMIBOLD))
                .child(note(more.into()))
                .when(!answers.is_empty(), |v| {
                    v.child(
                        view()
                            .mt(px(10.0))
                            .flex_row()
                            .flex_wrap()
                            .gap(px(8.0))
                            .children(answers),
                    )
                }),
        )
}

pub const BAD: Option<(&str, &str)> = Some((icons::ALERT, "text-destructive"));
pub const CALM: Option<(&str, &str)> = Some((icons::GLOBE, "text-secondary-ink"));
