//! The fields of a tunnel, as they are filled in when it is added and when it is changed.

use nsh_core::prelude::*;
use nsh_ui::{SelectItem, Size as ControlSize, input, select};

use crate::{
    config::{Kind, Tunnel, Variable, split_command},
    finish::{self, BODY, FIELD, MENU, MONO, NOTE, body, classes, note, one_of, quiet, quiet_icon},
    icons,
    model::{Model, add_key},
    vault,
};

/// Side by side at the end of a row of fields.
const TIGHT: &str = "w-6 -ml-0.5 px-0 rounded-[8px]";

pub const NEW_KEY: &str = "new";

/// A tunnel being filled in, with secrets that are not in Keychain yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub tunnel: Tunnel,
    pub secret: String,
}

impl Draft {
    pub fn of(mut tunnel: Tunnel) -> Self {
        for v in &mut tunnel.variables {
            if v.secret {
                v.kept.clone_from(&v.name);
            }
        }
        // Not chosen here.
        tunnel.on = false;
        tunnel.secrets = 0;
        Self {
            tunnel,
            secret: String::new(),
        }
    }

    pub fn has_key(&self) -> bool {
        if self.tunnel.key == NEW_KEY {
            self.secret.trim().len() >= 8
        } else {
            !self.tunnel.key.is_empty()
        }
    }

    pub fn has_server(&self) -> bool {
        match self.tunnel.kind {
            Kind::Command => !self.tunnel.command.trim().is_empty(),
            Kind::Http => ["http://", "https://"].iter().any(|scheme| {
                let rest = self.tunnel.url.trim().strip_prefix(scheme);
                rest.is_some_and(|rest| !rest.is_empty() && !rest.contains(' '))
            }),
        }
    }

    /// The tunnel as it is saved, and what goes to Keychain. `was` is how it is saved now.
    fn settled(&self, was: Option<&Tunnel>) -> (Tunnel, Vec<(String, Option<String>)>) {
        let mut t = self.tunnel.clone();
        for text in [
            &mut t.name,
            &mut t.tunnel_id,
            &mut t.command,
            &mut t.arguments,
            &mut t.url,
            &mut t.workspace,
            &mut t.organisation,
            &mut t.alias,
        ] {
            *text = text.trim().to_owned();
        }
        t.variables.retain(|v| !v.name.trim().is_empty());
        let mut secrets = Vec::new();
        for v in &mut t.variables {
            v.name = v.name.trim().to_owned();
            if v.secret && !(v.value.is_empty() && v.kept == v.name) {
                let value = std::mem::take(&mut v.value);
                secrets.push((vault::variable(&t.id, &v.name), Some(value)));
            }
            v.kept.clear();
        }
        for old in was.iter().flat_map(|w| &w.variables).filter(|v| v.secret) {
            if !t.variables.iter().any(|v| v.secret && v.name == old.name) {
                secrets.push((vault::variable(&t.id, &old.name), None));
            }
        }
        (t, secrets)
    }
}

/// Saves `draft`, with its secrets in Keychain first. Gives the tunnel as saved.
pub async fn save(model: Model, draft: Draft, on: Option<bool>) -> Result<Tunnel, String> {
    let was = untracked(|| model.tunnel(&draft.tunnel.id));
    let (mut tunnel, secrets) = draft.settled(was.as_ref());
    if tunnel.key == NEW_KEY {
        tunnel.key = add_key(model, &tunnel.name, &draft.secret).await?;
    }
    let changed = !secrets.is_empty();
    model.keep(secrets).await?;
    model.config.update(|c| {
        // It may have been switched on or off meanwhile.
        let now = c.tunnels.iter().position(|t| t.id == tunnel.id);
        let (was_on, count) =
            now.map_or((false, 0), |at| (c.tunnels[at].on, c.tunnels[at].secrets));
        tunnel.on = on.unwrap_or(was_on);
        tunnel.secrets = count + u32::from(changed);
        match now {
            Some(at) => c.tunnels[at] = tunnel.clone(),
            None => c.tunnels.push(tunnel.clone()),
        }
    });
    Ok(tunnel)
}

/// A form: where its words end and its fields start, and what is in it.
#[derive(Clone, Copy)]
pub struct Form {
    pub model: Model,
    pub draft: Signal<Draft>,
    pub names: f32,
}

pub fn text_field(
    name: impl Into<SharedString>,
    hint: impl IntoReactive<SharedString>,
    mono: bool,
    value: impl Fn() -> String + 'static,
    set: impl Fn(&str) + 'static,
) -> nsh_ui::InputElement {
    let hint = hint.into_reactive();
    input()
        .size(ControlSize::Md)
        .app_class(classes(&[
            "w-full h-9 rounded-[10px] px-3",
            FIELD,
            if mono { MONO } else { BODY },
        ]))
        .cleanable(false)
        .auto_correct(false)
        .auto_capitalize(AutoCapitalize::None)
        .placeholder(move || Some(hint.get()))
        .accessibility_label(name.into())
        .value(move || Some(value().into()))
        .on_change(move |text: &String| set(text))
}

impl Form {
    pub fn named(self, name: &'static str, control: impl IntoElement) -> View {
        view()
            .flex_row()
            .items_start()
            .mb(px(9.0))
            .child(
                view()
                    .w(px(self.names))
                    .h(px(36.0))
                    .flex_shrink_0()
                    .justify_center()
                    .child(body(name)),
            )
            .child(finish::rest().child(control))
    }

    pub fn text(
        self,
        name: &'static str,
        hint: &'static str,
        mono: bool,
        at: fn(&mut Tunnel) -> &mut String,
    ) -> impl IntoElement {
        let draft = self.draft;
        text_field(
            name,
            hint,
            mono,
            move || draft.with(|d| at(&mut d.tunnel.clone()).clone()),
            move |text| draft.update(|d| text.clone_into(at(&mut d.tunnel))),
        )
    }

    /// Says that another tunnel has this ID already.
    pub fn twin(self) -> Memo<Option<String>> {
        computed(move || {
            let (id, tunnel_id) = self
                .draft
                .with(|d| (d.tunnel.id.clone(), d.tunnel.tunnel_id.clone()));
            self.model
                .config
                .with(|c| c.twin(&id, &tunnel_id).map(|t| t.name.clone()))
        })
    }

    pub fn tunnel_id(self) -> View {
        let twin = self.twin();
        let wrong = computed(move || {
            self.draft.with(|d| {
                let id = d.tunnel.tunnel_id.trim();
                id.len() > 7 && !crate::config::valid_tunnel_id(id)
            })
        });
        self.named(
            "Tunnel ID",
            view()
                .child(self.text("Tunnel ID", "tunnel_…", true, |t| &mut t.tunnel_id))
                .child(dynamic(move || match twin.get() {
                    Some(name) => Some(trouble(format!(
                        "{name} already uses this tunnel. Each tunnel serves one MCP server."
                    ))),
                    None => wrong.get().then(|| {
                        trouble(
                            "That isn’t a whole tunnel ID. Copy it again from OpenAI.".to_owned(),
                        )
                    }),
                })),
        )
    }

    pub fn key(self) -> View {
        let Self { model, draft, .. } = self;
        let has_keys = computed(move || model.config.with(|c| !c.keys.is_empty()));
        let new = computed(move || draft.with(|d| d.tunnel.key == NEW_KEY));
        let items = move || {
            let keys = model.config.with(|c| c.keys.clone());
            let mut items: Vec<SelectItem> = keys
                .into_iter()
                .map(|k| SelectItem::new(k.id, format!("{}  ••••{}", k.name, k.tail)))
                .collect();
            items.push(SelectItem::new(NEW_KEY, "Add a new key…"));
            items
        };
        self.named(
            "Runtime key",
            view()
                .child(when(
                    move || has_keys.get(),
                    move || {
                        select()
                            .app_class(Some("w-full".into()))
                            .trigger_class(classes(&["h-9 px-3 rounded-[10px]", FIELD]))
                            .value_class(classes(&[BODY]))
                            .content_class(classes(&[MENU]))
                            .item_class(Some("h-9 rounded-[8px] px-2.5 text-[13.5px]".into()))
                            .accessibility_label("Runtime key")
                            .placeholder("Choose a key")
                            .items(items)
                            .value(move || {
                                let key = draft.with(|d| d.tunnel.key.clone());
                                (!key.is_empty()).then(|| SharedString::from(key))
                            })
                            .on_change(move |value: &Option<SharedString>| {
                                if let Some(id) = value {
                                    draft.update(|d| d.tunnel.key = id.as_str().to_owned());
                                }
                            })
                    },
                ))
                .child(when(
                    move || new.get(),
                    move || {
                        view()
                            .mt(px(if has_keys.get_untracked() { 8.0 } else { 0.0 }))
                            .child(
                                text_field(
                                    "New runtime key",
                                    "sk-…",
                                    true,
                                    move || draft.with(|d| d.secret.clone()),
                                    move |text| draft.update(|d| text.clone_into(&mut d.secret)),
                                )
                                .masked(true),
                            )
                    },
                ))
                .child(
                    finish::row()
                        .flex_wrap()
                        .gap(px(5.0))
                        .pt(px(5.0))
                        .child(note("Kept in Keychain."))
                        .child(when(
                            move || new.get(),
                            || {
                                finish::link(
                                    "Create a key",
                                    "https://platform.openai.com/settings/organization/api-keys",
                                )
                            },
                        )),
                ),
        )
    }

    pub fn server(self) -> View {
        let draft = self.draft;
        let kind = computed(move || draft.with(|d| d.tunnel.kind));
        view()
            .child(self.named(
                "MCP server",
                one_of(
                    "MCP server",
                    [(Kind::Command, "Command"), (Kind::Http, "Web address")],
                    move || kind.get(),
                    move |kind| draft.update(|d| d.tunnel.kind = kind),
                ),
            ))
            .child(dynamic(move || match kind.get() {
                Kind::Http => self.address().into_element(),
                Kind::Command => self.command().into_element(),
            }))
    }

    fn address(self) -> View {
        self.named(
            "Address",
            view()
                .child(self.text("Address", "http://127.0.0.1:8000/mcp", true, |t| &mut t.url))
                .child(
                    note("A server that is already running on this Mac or your network.")
                        .pt(px(5.0)),
                ),
        )
    }

    fn command(self) -> View {
        let draft = self.draft;
        view()
            .child(self.named(
                "Command",
                text_field(
                    "Command",
                    "npx",
                    true,
                    move || draft.with(|d| d.tunnel.command.clone()),
                    move |text| {
                        draft.update(|d| {
                            let pasted = text.len() > d.tunnel.command.len() + 1;
                            text.clone_into(&mut d.tunnel.command);
                            // A whole command line was pasted.
                            if pasted && d.tunnel.arguments.trim().is_empty() {
                                let (command, arguments) = split_command(text);
                                if !arguments.is_empty() {
                                    d.tunnel.command = command;
                                    d.tunnel.arguments = arguments;
                                }
                            }
                        });
                    },
                ),
            ))
            .child(self.named(
                "Arguments",
                self.text("Arguments", "-y my-mcp-server --stdio", true, |t| {
                    &mut t.arguments
                }),
            ))
            .child(self.named("Environment", self.variables()))
    }

    fn variables(self) -> View {
        let draft = self.draft;
        let count =
            computed(move || (0..draft.with(|d| d.tunnel.variables.len())).collect::<Vec<_>>());
        view()
            .child(each(
                count,
                |at| *at,
                move |at, _| self.variable(at.get_untracked()),
            ))
            .child(
                view().flex_row().child(
                    quiet(ControlSize::Sm)
                        .on_press(move |_: &_| {
                            draft.update(|d| {
                                d.tunnel.variables.push(Variable {
                                    secret: true,
                                    ..Variable::default()
                                });
                            });
                        })
                        .child(finish::lead(icons::ADD))
                        .child("Add a variable"),
                ),
            )
    }

    fn variable(self, at: usize) -> View {
        let draft = self.draft;
        let read = move || draft.with(|d| d.tunnel.variables.get(at).cloned().unwrap_or_default());
        let change = move |f: &dyn Fn(&mut Variable)| {
            draft.update(|d| {
                if let Some(v) = d.tunnel.variables.get_mut(at) {
                    f(v);
                }
            });
        };
        let secret = computed(move || read().secret);
        let kept = computed(move || {
            let v = read();
            v.secret && !v.kept.is_empty() && v.kept == v.name.trim()
        });
        finish::row()
            .gap(px(6.0))
            .mb(px(6.0))
            // The two buttons stand closer, so that names have room.
            .mr(px(-4.0))
            .child(finish::rest().child(text_field(
                "Variable name",
                "NAME",
                true,
                move || read().name,
                move |text| change(&|v| text.clone_into(&mut v.name)),
            )))
            .child(
                finish::rest().child(
                    text_field(
                        "Variable value",
                        move || {
                            SharedString::from(if kept.get() { "In Keychain" } else { "Value" })
                        },
                        true,
                        move || read().value,
                        move |text| change(&|v| text.clone_into(&mut v.value)),
                    )
                    .masked(move || secret.get()),
                ),
            )
            .child(dynamic(move || {
                let on = secret.get();
                let (name, ink) = if on {
                    ("Hidden, kept in Keychain", "text-cocoa")
                } else {
                    ("Hide and keep in Keychain", "text-faint")
                };
                finish::icon_button(icons::LOCK, name, ink)
                    .app_class(Some(TIGHT.into()))
                    .on_press(move |_: &_| {
                        // A hidden value is never shown again.
                        change(&|v| {
                            v.secret = !v.secret;
                            if on {
                                v.value.clear();
                            }
                        });
                    })
            }))
            .child(
                quiet_icon(icons::REMOVE, "Remove variable")
                    .app_class(Some(TIGHT.into()))
                    .on_press(move |_: &_| {
                        draft.update(|d| {
                            if at < d.tunnel.variables.len() {
                                d.tunnel.variables.remove(at);
                            }
                        });
                    }),
            )
    }
}

/// Why a field can't stay as it is.
pub fn trouble(words: String) -> Text {
    text(words)
        .pt(px(5.0))
        .app_class(classes(&[NOTE, "text-destructive"]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret(name: &str) -> Variable {
        Variable {
            name: name.into(),
            secret: true,
            ..Variable::default()
        }
    }

    #[test]
    fn hidden_values_go_to_keychain_and_only_there() {
        let was = Tunnel {
            id: "t".into(),
            variables: vec![secret("KEPT"), secret("GONE"), secret("OLD")],
            ..Tunnel::default()
        };
        let mut draft = Draft::of(was.clone());
        draft.tunnel.variables[1] = Variable {
            value: "new".into(),
            ..secret(" ADDED ")
        };
        draft.tunnel.variables[2].value = "changed".into();
        let (tunnel, mut secrets) = draft.settled(Some(&was));
        secrets.sort();
        let of = |name: &str, value: Option<&str>| {
            (vault::variable("t", name), value.map(str::to_owned))
        };
        assert_eq!(
            secrets,
            [
                of("ADDED", Some("new")),
                of("GONE", None),
                of("OLD", Some("changed"))
            ]
        );
        assert!(
            tunnel
                .variables
                .iter()
                .all(|v| v.value.is_empty() && v.kept.is_empty())
        );
    }

    #[test]
    fn nothing_changed_saves_no_secret() {
        let was = Tunnel {
            variables: vec![secret("KEPT")],
            ..Tunnel::default()
        };
        let (tunnel, secrets) = Draft::of(was.clone()).settled(Some(&was));
        assert_eq!((tunnel, secrets), (was, Vec::new()));
    }

    #[test]
    fn a_web_address_needs_a_scheme_and_a_host() {
        let of = |url: &str| {
            let mut d = Draft::default();
            d.tunnel.kind = Kind::Http;
            d.tunnel.url = url.into();
            d.has_server()
        };
        assert!(of("http://127.0.0.1:1/mcp"));
        assert!(!of("127.0.0.1:1/mcp") && !of("http://"));
    }
}
