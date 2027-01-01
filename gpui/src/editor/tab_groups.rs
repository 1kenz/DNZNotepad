//! Named groups of tabs in one strip. Every member carries a copy of its group, so a group
//! needs no list of its own and disappears with its last tab.
use super::*;
use chrome::Colors;
use gpui_kit::component::{
    Sizable as _,
    input::{Input, InputEvent, InputState},
    menu::{ContextMenuExt, PopupMenu, PopupMenuItem},
};
use rspad::recovery::TabGroup;

const COLORS: [(&str, u32); 5] = [
    ("Red", 0xf06362),
    ("Orange", 0xf5a639),
    ("Green", 0x3bb782),
    ("Blue", 0x5297f8),
    ("Purple", 0xaa81ec),
];

pub(super) fn color(index: u8) -> Option<u32> {
    COLORS.get(usize::from(index)).map(|(_, color)| *color)
}

pub(super) struct Rename {
    group: String,
    field: Entity<InputState>,
    _sub: Subscription,
}

#[derive(Debug, PartialEq)]
pub(super) enum Entry {
    /// The group and the number of its tabs in this strip.
    Header(TabGroup, usize),
    Tab(usize),
}

/// Puts the members of a group side by side, at the place of the first one. A folded group
/// shows only the current tab.
fn arrange(tabs: &[(usize, Option<&TabGroup>)], current: usize) -> Vec<Entry> {
    let mut entries = Vec::with_capacity(tabs.len());
    for (at, (index, group)) in tabs.iter().enumerate() {
        let Some(group) = group else {
            entries.push(Entry::Tab(*index));
            continue;
        };
        let member = |(_, other): &&(usize, Option<&TabGroup>)| {
            other.is_some_and(|other| other.name == group.name)
        };
        if tabs[..at].iter().any(|tab| member(&tab)) {
            continue;
        }
        let members = tabs[at..].iter().filter(member);
        entries.push(Entry::Header((*group).clone(), members.clone().count()));
        entries.extend(
            members
                .filter(|(index, _)| !group.folded || *index == current)
                .map(|(index, _)| Entry::Tab(*index)),
        );
    }
    entries
}

/// Group names in the order of the tabs.
fn groups(pad: &Pad) -> Vec<TabGroup> {
    let mut found: Vec<TabGroup> = Vec::new();
    for group in pad.tabs.iter().filter_map(|tab| tab.group.as_ref()) {
        if found.iter().all(|other| other.name != group.name) {
            found.push(group.clone());
        }
    }
    found
}

/// The submenu of a tab.
pub(super) fn menu(
    menu: PopupMenu,
    id: EntityId,
    group: Option<&TabGroup>,
    pad: &WeakEntity<Pad>,
    cx: &App,
) -> PopupMenu {
    let tr = i18n::labels();
    let existing = pad.upgrade().map(|pad| groups(pad.read(cx)));
    let existing = existing.unwrap_or_default();
    let target = pad.clone();
    let menu = menu.item(
        PopupMenuItem::new(tr("New Group…")).on_click(move |_, w, cx| {
            let _ = target.update(cx, |p, cx| p.new_group(id, w, cx));
        }),
    );
    let menu = if existing.is_empty() {
        menu
    } else {
        menu.separator()
    };
    let menu = existing.into_iter().fold(menu, |menu, other| {
        let target = pad.clone();
        let checked = group.is_some_and(|group| group.name == other.name);
        menu.item(
            PopupMenuItem::new(other.name.clone())
                .checked(checked)
                .on_click(move |_, _, cx| {
                    let _ = target.update(cx, |p, cx| p.set_group(id, Some(other.clone()), cx));
                }),
        )
    });
    if group.is_none() {
        return menu;
    }
    let target = pad.clone();
    menu.separator().item(
        PopupMenuItem::new(tr("Remove from Group")).on_click(move |_, _, cx| {
            let _ = target.update(cx, |p, cx| p.set_group(id, None, cx));
        }),
    )
}

impl Pad {
    pub(super) fn strip_entries(&self, side: Option<usize>) -> Vec<Entry> {
        let current = side
            .and_then(|side| self.pane_indices().map(|pair| pair[side]))
            .unwrap_or(self.active);
        let tabs: Vec<_> = self
            .group_tabs(side)
            .map(|i| (i, self.tabs[i].group.as_ref()))
            .collect();
        arrange(&tabs, current)
    }

    pub(super) fn strip_position(&self, side: Option<usize>, index: usize) -> Option<usize> {
        self.strip_entries(side)
            .iter()
            .position(|entry| *entry == Entry::Tab(index))
    }

    /// Closes a tab with the middle button. Another current tab stays in front.
    pub(super) fn close_from_strip(
        &mut self,
        side: Option<usize>,
        index: usize,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let split = side.is_some();
        if split || index == self.active {
            self.open_from_strip(side, index, w, cx);
            self.close(w, cx);
        } else {
            self.close_tabs(|i, _| i == index, w, cx);
        }
    }

    fn groups_changed(&mut self, cx: &mut Context<Self>) {
        self.reveal_current_tab();
        self.schedule(cx);
        cx.notify();
    }

    pub(super) fn set_group(
        &mut self,
        id: EntityId,
        group: Option<TabGroup>,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|tab| tab.editor.entity_id() == id && !tab.pinned)
            && tab.group != group
        {
            tab.group = group;
            if let Some(to) = self.place_in_group(id) {
                self.reorder(id, to, cx);
            }
            self.groups_changed(cx);
        }
    }

    /// Where a new member has to go to stand beside the others.
    fn place_in_group(&self, id: EntityId) -> Option<usize> {
        let from = self
            .tabs
            .iter()
            .position(|tab| tab.editor.entity_id() == id)?;
        let name = &self.tabs[from].group.as_ref()?.name;
        let member = |i: usize| {
            let group = self.tabs.get(i).and_then(|tab| tab.group.as_ref());
            i != from && group.is_some_and(|group| group.name == *name)
        };
        if member(from + 1) || from.checked_sub(1).is_some_and(member) {
            return None;
        }
        let last = (0..self.tabs.len()).rev().find(|i| member(*i))?;
        Some(if from < last { last } else { last + 1 })
    }

    fn change_group(
        &mut self,
        name: &str,
        change: impl Fn(&mut Option<TabGroup>),
        cx: &mut Context<Self>,
    ) {
        for tab in &mut self.tabs {
            if tab.group.as_ref().is_some_and(|group| group.name == name) {
                change(&mut tab.group);
            }
        }
        self.groups_changed(cx);
    }

    fn new_group(&mut self, id: EntityId, w: &mut Window, cx: &mut Context<Self>) {
        let existing = groups(self);
        let name = (1..)
            .map(|n| i18n::fill("Group {}", &[&n.to_string()]))
            .find(|name| existing.iter().all(|group| group.name != *name))
            .unwrap_or_default();
        // The first color that no group has.
        let color = (0..COLORS.len() as u8)
            .rev()
            .find(|color| existing.iter().all(|group| group.color != *color))
            .unwrap_or((existing.len() % COLORS.len()) as u8);
        let group = TabGroup {
            name: name.clone(),
            color,
            folded: false,
        };
        self.set_group(id, Some(group), cx);
        self.rename_group(name, w, cx);
    }

    fn rename_group(&mut self, group: String, w: &mut Window, cx: &mut Context<Self>) {
        let field = cx.new(|cx| InputState::new(w, cx).default_value(group.clone()));
        let sub = cx.subscribe_in(&field, w, |pad, _, event: &InputEvent, w, cx| match event {
            InputEvent::PressEnter { .. } => {
                pad.commit_group_name(cx);
                pad.cancel_group_name(w, cx);
            }
            InputEvent::Blur => {
                pad.commit_group_name(cx);
                pad.group_name = None;
                cx.notify();
            }
            _ => {}
        });
        field.update(cx, |field, cx| {
            field.focus(w, cx);
            field.select_all(w, cx);
        });
        self.group_name = Some(Rename {
            group,
            field,
            _sub: sub,
        });
        cx.notify();
    }

    fn commit_group_name(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = &self.group_name else { return };
        let old = edit.group.clone();
        let name = edit.field.read(cx).value().trim().to_owned();
        let taken = groups(self).iter().any(|group| group.name == name);
        let valid = TabGroup {
            name: name.clone(),
            color: 0,
            folded: false,
        }
        .is_valid();
        if name == old || name.is_empty() {
            return;
        }
        if taken || !valid {
            self.status = "Choose another group name".into();
            return;
        }
        self.change_group(
            &old,
            |group| {
                if let Some(group) = group {
                    group.name.clone_from(&name);
                }
            },
            cx,
        );
    }

    pub(super) fn cancel_group_name(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.group_name.take().is_none() {
            return false;
        }
        if let Some(tab) = self.tabs.get(self.active) {
            tab.editor.focus_handle(cx).focus(w, cx);
        }
        cx.notify();
        true
    }

    pub(super) fn group_header(
        &self,
        side: Option<usize>,
        group: TabGroup,
        count: usize,
        height: f32,
        colors: Colors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let fill = color(group.color).unwrap_or(colors.line);
        let name = group.name.clone();
        let editing = self
            .group_name
            .as_ref()
            .filter(|edit| edit.group == name)
            .map(|edit| edit.field.clone());
        let id = SharedString::from(format!("group-{}-{name}", side.unwrap_or(2)));
        let frame = div()
            .id(id)
            .flex()
            .flex_shrink_0()
            .items_center()
            .h(px(height))
            .px_2();
        if let Some(field) = editing {
            return frame
                .child(
                    div().w(px(130.)).child(
                        Input::new(&field)
                            .aria_label(i18n::labels()("Group name"))
                            .xsmall(),
                    ),
                )
                .into_any_element();
        }
        let label = if group.folded {
            format!("{name}  {count}")
        } else {
            name.clone()
        };
        let pad = cx.weak_entity();
        let (clicked, dropped) = (name.clone(), group.clone());
        frame
            .role(Role::Button)
            .aria_label(label.clone())
            .cursor_pointer()
            .drag_over::<workspace::DragTab>(move |s, _, _, _| s.bg(rgb(colors.line)))
            .on_drop(cx.listener(move |p, drag: &workspace::DragTab, _, cx| {
                p.set_group(drag.0, Some(dropped.clone()), cx);
            }))
            .on_click(cx.listener(move |p, _, _, cx| {
                p.change_group(
                    &clicked,
                    |group| {
                        if let Some(group) = group {
                            group.folded = !group.folded;
                        }
                    },
                    cx,
                );
            }))
            .child(
                div()
                    .max_w(px(174.))
                    .truncate()
                    .px_2()
                    .rounded(px(5.))
                    .bg(rgb(fill))
                    // Dark text reaches 5:1 on every color.
                    .text_color(rgb(0x1a1a1a))
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
            .context_menu(move |menu, w, cx| header_menu(menu, &group, &pad, w, cx))
            .into_any_element()
    }
}

fn header_menu(
    menu: PopupMenu,
    group: &TabGroup,
    pad: &WeakEntity<Pad>,
    w: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let tr = i18n::labels();
    let item = |label: &'static str| {
        let (pad, name) = (pad.clone(), group.name.clone());
        PopupMenuItem::new(tr(label)).on_click(move |_, w, cx| {
            let _ = pad.update(cx, |p, cx| match label {
                "Rename Group…" => p.rename_group(name.clone(), w, cx),
                "Ungroup Tabs" => p.change_group(&name, |group| *group = None, cx),
                _ => p.close_tabs(
                    |_, tab| tab.group.as_ref().is_some_and(|group| group.name == name),
                    w,
                    cx,
                ),
            });
        })
    };
    let (target, name, current) = (pad.clone(), group.name.clone(), group.color);
    menu.item(item("Rename Group…"))
        .submenu(tr("Group Color"), w, cx, move |menu, _, _| {
            COLORS
                .into_iter()
                .enumerate()
                .fold(menu, |menu, (i, (label, _))| {
                    let (target, name) = (target.clone(), name.clone());
                    menu.item(
                        PopupMenuItem::new(tr(label))
                            .checked(usize::from(current) == i)
                            .on_click(move |_, _, cx| {
                                let _ = target.update(cx, |p, cx| {
                                    p.change_group(
                                        &name,
                                        |group| {
                                            if let Some(group) = group {
                                                group.color = i as u8;
                                            }
                                        },
                                        cx,
                                    );
                                });
                            }),
                    )
                })
        })
        .separator()
        .item(item("Ungroup Tabs"))
        .item(item("Close Group"))
}

#[cfg(test)]
mod tests {
    use super::{Entry, TabGroup, arrange};

    fn group(name: &str, folded: bool) -> TabGroup {
        TabGroup {
            name: name.into(),
            color: 0,
            folded,
        }
    }

    #[test]
    fn members_stand_together_and_folding_keeps_the_current_tab() {
        let (a, b) = (group("a", false), group("b", true));
        let tabs = [
            (0, None),
            (1, Some(&a)),
            (2, Some(&b)),
            (3, None),
            (4, Some(&a)),
            (5, Some(&b)),
        ];
        let expected = |folded: &[usize]| {
            let mut all = vec![
                Entry::Tab(0),
                Entry::Header(a.clone(), 2),
                Entry::Tab(1),
                Entry::Tab(4),
                Entry::Header(b.clone(), 2),
            ];
            all.extend(folded.iter().map(|i| Entry::Tab(*i)));
            all.push(Entry::Tab(3));
            all
        };
        assert_eq!(arrange(&tabs, 0), expected(&[]));
        assert_eq!(arrange(&tabs, 5), expected(&[5]));
    }
}
// ref: ae9e77a298f1a6af75042402ade9a282
