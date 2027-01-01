use super::menu::MenuItem;
use super::{App, ViewMode};
use crate::model::WindowInfo;
use crate::templates::LayoutTemplate;

pub(crate) const HIDE_DRAG_THUMBNAIL: &str =
    "window-move:settings:hide-cross-screen-drag-thumbnail";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum A11yRole {
    Pane,
    Tab,
    RadioButton,
    ComboBox,
    Edit,
    Group,
    List,
    ListItem,
    Button,
    CheckBox,
    Menu,
    MenuItem,
    Slider,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct A11yNode {
    pub(crate) automation_id: String,
    pub(crate) name: String,
    pub(crate) role: A11yRole,
    pub(crate) parent: Option<usize>,
    pub(crate) children: Vec<usize>,
    pub(crate) enabled: bool,
    pub(crate) focusable: bool,
    pub(crate) focused: bool,
    pub(crate) selected: bool,
    pub(crate) expanded: Option<bool>,
    pub(crate) hwnd: Option<usize>,
    /// Range value for sliders.
    pub(crate) value: Option<u32>,
    pub(crate) minimum: u32,
    pub(crate) maximum: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct A11yTree {
    pub(crate) nodes: Vec<A11yNode>,
}

impl A11yTree {
    pub(crate) fn placeholder() -> Self {
        Self {
            nodes: vec![A11yNode {
                automation_id: "window-move:root".into(),
                name: "Window Move".into(),
                role: A11yRole::Pane,
                parent: None,
                children: Vec::new(),
                enabled: true,
                focusable: false,
                focused: false,
                selected: false,
                expanded: None,
                hwnd: None,
                value: None,
                minimum: 0,
                maximum: 0,
            }],
        }
    }

    #[cfg(test)]
    pub(crate) fn root(&self) -> &A11yNode {
        &self.nodes[0]
    }

    pub(crate) fn get(&self, index: usize) -> Option<&A11yNode> {
        self.nodes.get(index)
    }

    #[cfg(test)]
    pub(crate) fn find(&self, automation_id: &str) -> Option<usize> {
        self.nodes
            .iter()
            .position(|node| node.automation_id == automation_id)
    }

    fn push(
        &mut self,
        parent: Option<usize>,
        automation_id: impl Into<String>,
        name: impl Into<String>,
        role: A11yRole,
    ) -> usize {
        let index = self.nodes.len();
        self.nodes.push(A11yNode {
            automation_id: automation_id.into(),
            name: name.into(),
            role,
            parent,
            children: Vec::new(),
            enabled: true,
            focusable: matches!(
                role,
                A11yRole::Edit
                    | A11yRole::ComboBox
                    | A11yRole::ListItem
                    | A11yRole::MenuItem
                    | A11yRole::Button
                    | A11yRole::CheckBox
                    | A11yRole::RadioButton
                    | A11yRole::Slider
            ),
            focused: false,
            selected: false,
            expanded: None,
            hwnd: None,
            value: None,
            minimum: 0,
            maximum: 0,
        });
        if let Some(parent) = parent {
            self.nodes[parent].children.push(index);
        }
        index
    }
}

impl App {
    fn hidden_accessibility(&self, tree: &mut A11yTree, side_panel: usize) {
        use super::hidden::Focus;
        let group = tree.push(
            Some(side_panel),
            "hidden:panel",
            self.tr("hidden_title"),
            A11yRole::Group,
        );
        for (id, label, focus, enabled) in [
            ("hidden:back", "back", Focus::Back, true),
            (
                "hidden:restore-selected",
                "hidden_restore_selected",
                Focus::Selected,
                !self.hidden_selected.is_empty(),
            ),
            (
                "hidden:restore-all",
                "hidden_restore_all",
                Focus::All,
                self.hidden.active_count() > 0,
            ),
        ] {
            let index = tree.push(Some(group), id, self.tr(label), A11yRole::Button);
            tree.nodes[index].enabled = enabled;
            tree.nodes[index].focusable = enabled;
            tree.nodes[index].focused = enabled && !self.blurred && self.hidden_focus == focus;
        }
        let list = tree.push(
            Some(group),
            "hidden:list",
            self.hidden_selection_label(),
            A11yRole::List,
        );
        if self.hidden.active_count() == 0 {
            tree.push(
                Some(list),
                "hidden:empty",
                self.tr("hidden_empty"),
                A11yRole::Group,
            );
        }
        for entry in self.hidden.active() {
            let index = tree.push(
                Some(list),
                format!("hidden:row:{}", entry.hwnd),
                self.hidden_title(entry),
                A11yRole::CheckBox,
            );
            tree.nodes[index].selected = self.hidden_selected.contains(&entry.id());
            tree.nodes[index].focused =
                !self.blurred && self.hidden_focus == Focus::Row(entry.id());
        }
    }

    fn layout_menu_accessibility(&self, tree: &mut A11yTree, menu: usize) {
        let context = self.menu.state.menu();
        let focused = context.highlighted().filter(|_| !self.blurred);
        for (index, entry) in context.entries().iter().enumerate() {
            let Some(parent) = entry.as_item() else {
                continue;
            };
            let id = match parent.id {
                MenuItem::Templates => "layout-templates",
                MenuItem::ArrangeMenu => "arrange",
                _ => continue,
            };
            let group = tree.push(
                Some(menu),
                format!("window-move:menu:{id}"),
                &parent.label,
                A11yRole::MenuItem,
            );
            let expanded = context.depth() > 1 && context.highlighted_at(0) == Some(index);
            tree.nodes[group].expanded = Some(expanded);
            tree.nodes[group].focused = focused == Some(parent.id);
            if !expanded {
                continue;
            }
            let iced_cube::dropdown_menu::Kind::Submenu(entries) = &parent.kind else {
                continue;
            };
            for item in entries.iter().filter_map(|entry| entry.as_item()) {
                let (MenuItem::Template(template) | MenuItem::Arrange(template)) = item.id else {
                    continue;
                };
                let node = tree.push(
                    Some(group),
                    format!("window-move:menu:{}", template.label_key()),
                    &item.label,
                    A11yRole::MenuItem,
                );
                tree.nodes[node].focused = focused == Some(item.id);
            }
        }
    }

    fn layout_action_accessibility(&self, tree: &mut A11yTree, panel: usize) {
        for template in LayoutTemplate::ALL {
            tree.push(
                Some(panel),
                format!("window-move:action:template:{}", template.label_key()),
                self.tr(template.label_key()),
                A11yRole::Button,
            );
        }
    }

    pub(super) fn accessibility_tree(&self) -> A11yTree {
        let language = self.language;
        let view_key = match self.view.mode() {
            ViewMode::List => "a11y_view_list",
            ViewMode::Layout => "a11y_view_layout",
        };
        let mut tree = A11yTree::default();
        tree.push(
            None,
            "window-move:root",
            format!(
                "{} · {}",
                crate::i18n::tr(language, "a11y_manager"),
                crate::i18n::tr(language, view_key)
            ),
            A11yRole::Pane,
        );
        let root = 0;
        let view_switch = tree.push(
            Some(root),
            "window-move:view-switch",
            crate::i18n::tr(language, "a11y_view_switch"),
            A11yRole::Tab,
        );
        for (mode, id, key) in [
            (ViewMode::List, "list", "a11y_view_list"),
            (ViewMode::Layout, "layout", "a11y_view_layout"),
        ] {
            let index = tree.push(
                Some(view_switch),
                format!("window-move:view:{id}"),
                crate::i18n::tr(language, key),
                A11yRole::RadioButton,
            );
            tree.nodes[index].selected = self.view.mode() == mode;
        }
        tree.push(
            Some(root),
            "window-move:search",
            crate::i18n::tr(language, "a11y_search_value").replace("{query}", &self.query),
            A11yRole::Edit,
        );

        let window_list = tree.push(
            Some(root),
            "window-move:window-list",
            crate::i18n::tr(language, "a11y_window_list"),
            A11yRole::Group,
        );
        let filtered: Vec<&WindowInfo> = self
            .windows
            .iter()
            .filter(|win| crate::search::window_matches_query(win, &self.query))
            .collect();
        for (screen_index, screen) in self.screens.iter().enumerate() {
            let screen_id = format!("window-move:screen:{:?}", screen.monitor);
            let group = tree.push(
                Some(window_list),
                screen_id,
                self.screen_label(screen_index),
                A11yRole::Group,
            );
            for win in filtered.iter().filter(|win| win.screen == screen_index) {
                let index = tree.push(
                    Some(group),
                    format!("window-move:window:{}", win.hwnd),
                    [
                        win.title.as_str(),
                        win.program.as_str(),
                        &self.window_meta(win),
                    ]
                    .join(self.tr("a11y_separator")),
                    A11yRole::ListItem,
                );
                tree.nodes[index].selected = self.selected == Some(win.hwnd)
                    || self.multi_select.selected.is_selected(win.hwnd);
                tree.nodes[index].hwnd = Some(win.hwnd);
            }
        }

        let toolbar = tree.push(
            Some(root),
            "window-move:toolbar",
            crate::i18n::tr(language, "a11y_toolbar"),
            A11yRole::Group,
        );
        let topmost = tree.push(
            Some(toolbar),
            "window-move:toolbar:always-on-top",
            crate::i18n::tr(language, "always_on_top"),
            A11yRole::CheckBox,
        );
        tree.nodes[topmost].selected = self.manager_topmost;
        tree.push(
            Some(toolbar),
            "window-move:toolbar:offscreen",
            crate::i18n::tr(language, "offscreen"),
            A11yRole::Button,
        );
        let hidden = tree.push(
            Some(toolbar),
            "window-move:toolbar:hidden",
            self.hidden_trigger_label(),
            A11yRole::Button,
        );
        tree.nodes[hidden].expanded = Some(self.hidden_panel);
        tree.push(
            Some(toolbar),
            "window-move:toolbar:settings",
            crate::i18n::tr(language, "settings"),
            A11yRole::Button,
        );
        tree.push(
            Some(toolbar),
            "window-move:toolbar:refresh",
            crate::i18n::tr(language, "refresh"),
            A11yRole::Button,
        );

        let side_panel = tree.push(
            Some(root),
            "window-move:side-panel",
            crate::i18n::tr(language, "a11y_side_panel"),
            A11yRole::Group,
        );
        if self.settings.is_some() {
            tree.nodes[side_panel].name = self.tr("settings_center").into();
            tree.push(
                Some(side_panel),
                "window-move:settings:language",
                format!(
                    "{} · {}",
                    self.tr("language"),
                    self.language_label(self.language_mode)
                ),
                A11yRole::ComboBox,
            );
            let themes = tree.push(
                Some(side_panel),
                "window-move:settings:theme",
                self.tr("theme"),
                A11yRole::Group,
            );
            for item in self.view.themes.items() {
                let id = item.id.storage();
                let index = tree.push(
                    Some(themes),
                    format!("window-move:settings:theme:{id}"),
                    &item.label,
                    A11yRole::RadioButton,
                );
                tree.nodes[index].selected = item.id == self.view.theme();
            }
            use super::recorder::{Action, Control};
            for action in Action::ALL {
                let title = self.tr(action.label());
                let index = action as usize;
                let inactive = self.hotkey_errors[index].is_some();
                let mut parts = vec![title.to_string(), self.tr("hotkey_record").to_string()];
                let caps = self.hotkey_caps(action);
                if self.recording == Some(action) || caps.is_empty() {
                    parts.push(self.hotkey_prompt(action).to_owned());
                }
                if !caps.is_empty() {
                    parts.push(caps.join(" + "));
                }
                if inactive {
                    parts.push(self.tr("hotkey_inactive").into());
                }
                let mut add = |control: Control, name: String, enabled: bool| {
                    let node = tree.push(
                        Some(side_panel),
                        format!("window-move:settings:{}", control.id()),
                        name,
                        A11yRole::Button,
                    );
                    tree.nodes[node].enabled = enabled;
                    tree.nodes[node].focusable = enabled;
                    tree.nodes[node].focused =
                        enabled && !self.blurred && self.hotkey_focus == Some(control);
                };
                let state = self.tr(if self.hotkey_enabled(index) {
                    "hotkey_enabled"
                } else {
                    "hotkey_disabled"
                });
                add(Control::Enable(action), format!("{state} · {title}"), true);
                add(Control::Record(action), parts.join(" · "), true);
                if inactive {
                    add(
                        Control::Retry(action),
                        format!("{} · {title}", self.tr("hotkey_retry")),
                        true,
                    );
                }
                add(
                    Control::Clear(action),
                    format!("{} · {title}", self.tr("hotkey_clear")),
                    self.configured[index].is_some(),
                );
                add(
                    Control::Reset(action),
                    format!("{} · {title}", self.tr("hotkey_restore")),
                    !self.hotkey_is_default(action),
                );
            }
            let close = tree.push(
                Some(side_panel),
                "window-move:close",
                self.tr("close_action"),
                A11yRole::Group,
            );
            for (action, label) in self.close_actions() {
                let node = tree.push(
                    Some(close),
                    format!("window-move:close:{}", action.storage()),
                    label,
                    A11yRole::RadioButton,
                );
                tree.nodes[node].selected = self.close_action == action;
            }
            let blur = tree.push(
                Some(side_panel),
                "window-move:settings:glass-blur",
                format!("{} · {}", self.tr("glass_blur"), self.glass_blur),
                A11yRole::Slider,
            );
            tree.nodes[blur].value = Some(self.glass_blur);
            tree.nodes[blur].minimum = crate::win32::GLASS_BLUR_MIN;
            tree.nodes[blur].maximum = crate::win32::GLASS_BLUR_MAX;
            let thumbnail = tree.push(
                Some(side_panel),
                HIDE_DRAG_THUMBNAIL,
                self.tr("hide_drag_thumbnail"),
                A11yRole::CheckBox,
            );
            tree.nodes[thumbnail].selected = !self.show_cross_screen_drag_thumbnail;
        } else if self.hidden_panel {
            self.hidden_accessibility(&mut tree, side_panel);
        } else if self.offscreen_panel {
            tree.nodes[side_panel].name = self.tr("offscreen_title").into();
        } else if let Some(preview) = &self.arrange_preview {
            tree.nodes[side_panel].name = self.arrange_heading(preview);
            if preview.mode == crate::templates::ArrangeMode::Selected && self.screens.len() > 1 {
                for index in 0..self.screens.len() {
                    let node = tree.push(
                        Some(side_panel),
                        format!("window-move:arrange:screen:{}", index + 1),
                        self.tr("batch_preview_screen")
                            .replace("{screen}", &(index + 1).to_string()),
                        A11yRole::Button,
                    );
                    tree.nodes[node].selected = index == preview.screen;
                }
            }
            for choice in super::arrange::Choice::ALL {
                let index = tree.push(
                    Some(side_panel),
                    format!("window-move:arrange:{}", choice.id()),
                    self.tr(choice.label()),
                    A11yRole::CheckBox,
                );
                tree.nodes[index].selected = choice.checked(preview);
                tree.nodes[index].focused = !self.blurred && self.arrange_focus == Some(choice);
            }
            for (id, key, count) in [
                (
                    "participants",
                    "arrange_participants",
                    preview.participants.len(),
                ),
                ("skipped", "arrange_skipped", preview.skipped.len()),
            ] {
                tree.push(
                    Some(side_panel),
                    format!("window-move:arrange:{id}"),
                    self.tr(key).replace("{count}", &count.to_string()),
                    A11yRole::Group,
                );
            }
            for (id, key) in [("confirm", "batch_confirm"), ("cancel", "batch_cancel")] {
                let index = tree.push(
                    Some(side_panel),
                    format!("window-move:arrange:{id}"),
                    self.tr(key),
                    A11yRole::Button,
                );
                let enabled = id == "cancel" || preview.blocked.is_none();
                tree.nodes[index].enabled = enabled;
                tree.nodes[index].focusable = enabled;
            }
        } else if self.is_batch_selection() {
            tree.nodes[side_panel].name = self.tr("batch_title").into();
            if self.batch_preview().is_none() {
                self.layout_action_accessibility(&mut tree, side_panel);
            } else {
                self.batch_preview_accessibility(&mut tree, side_panel);
            }
        } else if self.batch_preview().is_some() {
            self.batch_preview_accessibility(&mut tree, side_panel);
        } else if self.action_window().is_some() {
            for (index, _screen) in self.screens.iter().enumerate() {
                tree.push(
                    Some(side_panel),
                    format!("window-move:action:move-to-screen:{}", index + 1),
                    format!(
                        "{} {}",
                        crate::i18n::tr(language, "move_to_screen"),
                        index + 1
                    ),
                    A11yRole::Button,
                );
            }
            self.layout_action_accessibility(&mut tree, side_panel);
            tree.push(
                Some(side_panel),
                "window-move:action:move-to-cursor",
                crate::i18n::tr(language, "move_to_cursor"),
                A11yRole::Button,
            );
            for (key, _) in super::commands::ACTIONS {
                tree.push(
                    Some(side_panel),
                    format!("window-move:action:{key}"),
                    self.tr(key),
                    A11yRole::Button,
                );
            }
        }

        if self.menu.state.is_open() {
            let menu = tree.push(
                Some(root),
                "window-move:menu",
                crate::i18n::tr(language, "a11y_open_menu"),
                A11yRole::Menu,
            );
            tree.nodes[menu].expanded = Some(true);
            self.layout_menu_accessibility(&mut tree, menu);
        }
        tree
    }

    fn batch_preview_accessibility(&self, tree: &mut A11yTree, side_panel: usize) {
        let Some(preview) = self.batch_preview() else {
            return;
        };
        if let super::multi_select::BatchKind::Template(template) = preview.kind {
            tree.nodes[side_panel].name = self
                .tr("batch_preview_template")
                .replace("{template}", self.tr(template.label_key()));
        }
        for item in &preview.windows {
            let mut name = format!(
                "{} · {}",
                self.tr("batch_preview_screen")
                    .replace("{screen}", &(item.screen + 1).to_string()),
                item.title
            );
            name.push_str(&format!(
                " · {}",
                self.tr("batch_preview_rect")
                    .replace("{left}", &item.rect.left.to_string())
                    .replace("{top}", &item.rect.top.to_string())
                    .replace("{width}", &item.rect.width().to_string())
                    .replace("{height}", &item.rect.height().to_string())
            ));
            if item.restores_maximized {
                name.push_str(&format!(" · {}", self.tr("template_will_restore")));
            }
            tree.push(
                Some(side_panel),
                format!("window-move:batch:window:{}", item.target.hwnd),
                name,
                A11yRole::ListItem,
            );
        }
        if !preview.skipped.is_empty() {
            tree.push(
                Some(side_panel),
                "window-move:batch:skipped",
                self.tr("arrange_skipped")
                    .replace("{count}", &preview.skipped.len().to_string()),
                A11yRole::Group,
            );
            for item in &preview.skipped {
                tree.push(
                    Some(side_panel),
                    format!("window-move:batch:skipped:{}", item.hwnd),
                    format!("{} · {}", item.title, self.tr(item.reason.label_key())),
                    A11yRole::ListItem,
                );
            }
        }
        for (id, key) in [("confirm", "batch_confirm"), ("cancel", "batch_cancel")] {
            let index = tree.push(
                Some(side_panel),
                format!("window-move:batch:{id}"),
                self.tr(key),
                A11yRole::Button,
            );
            let enabled = id == "cancel" || !preview.windows.is_empty();
            tree.nodes[index].enabled = enabled;
            tree.nodes[index].focusable = enabled;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Language;
    use crate::model::{Rect, Screen, WindowState};
    use iced::Size;

    fn screen(monitor: usize, primary: bool) -> Screen {
        Screen {
            monitor: monitor as _,
            rect: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            primary,
            work_rect: None,
            dpi: 96,
        }
    }

    fn window(hwnd: usize, screen: usize, title: &str) -> WindowInfo {
        WindowInfo {
            hwnd,
            pid: 1,
            screen,
            title: title.into(),
            program: "notepad.exe".into(),
            state: WindowState::Normal,
            topmost: false,
            rect: Rect {
                left: 0,
                top: 0,
                right: 400,
                bottom: 300,
            },
        }
    }

    fn app() -> App {
        let mut app = App::default();
        app.language = Language::ZhCn;
        app.screens = vec![screen(11, true), screen(12, false)];
        app.windows = vec![window(101, 0, "Alpha"), window(202, 1, "Beta")];
        app.selected = Some(202);
        app
    }

    #[test]
    fn tree_exposes_core_controls_and_hierarchy() {
        let tree = app().accessibility_tree();
        let root = tree.root();
        assert_eq!(root.automation_id, "window-move:root");
        assert_eq!(root.role, A11yRole::Pane);
        assert!(root.name.contains("列表视图"));
        for id in [
            "window-move:view-switch",
            "window-move:search",
            "window-move:window-list",
            "window-move:toolbar",
            "window-move:side-panel",
        ] {
            let index = tree.find(id).expect(id);
            assert_eq!(tree.nodes[index].parent, Some(0), "{id} parent");
        }
        let list = tree.find("window-move:view:list").unwrap();
        let layout = tree.find("window-move:view:layout").unwrap();
        assert!(tree.nodes[list].selected);
        assert!(!tree.nodes[layout].selected);
        assert_eq!(tree.nodes[list].role, A11yRole::RadioButton);
        let search = tree.find("window-move:search").unwrap();
        assert_eq!(tree.nodes[search].role, A11yRole::Edit);
        assert!(tree.nodes[search].name.contains("搜索"));
        assert!(tree.nodes[search].focusable);
        assert!(!tree.nodes[tree.find("window-move:window-list").unwrap()].focusable);
    }

    #[test]
    fn window_items_report_selection_and_stable_ids() {
        let tree = app().accessibility_tree();
        let selected = tree.find("window-move:window:202").unwrap();
        let other = tree.find("window-move:window:101").unwrap();
        assert!(tree.nodes[selected].selected);
        assert!(!tree.nodes[other].selected);
        assert_eq!(tree.nodes[selected].role, A11yRole::ListItem);
        assert_eq!(tree.nodes[selected].hwnd, Some(202));
        assert_eq!(
            tree.nodes[selected].parent,
            tree.find("window-move:screen:12")
        );
        assert!(tree.nodes[selected].name.contains("Beta"));
    }

    #[test]
    fn layout_view_reuses_logical_window_items() {
        let mut app = app();
        app.windows[1].state = WindowState::Minimized;
        app.select_window(202, false);
        app.view
            .group
            .update(iced_cube::toggle_group::Event::Toggle(ViewMode::Layout));
        let tree = app.accessibility_tree();
        assert!(tree.root().name.contains("布局视图"));
        assert_eq!(
            tree.nodes
                .iter()
                .filter(|node| node.role == A11yRole::ListItem)
                .count(),
            2
        );
        assert_eq!(tree.find("window-move:window:202"), Some(9));
        assert!(tree.nodes[9].selected);
        assert!(tree.nodes[9].name.contains("最小化"));
    }

    #[test]
    fn recorder_exposes_localized_focus_preview_and_registration_status() {
        use super::super::recorder::{Action, Control};
        let mut app = App::default();
        app.settings = Some(crate::app::view::Section::ForegroundHotKey);
        app.configured[0] = crate::global_hotkey::HotKey::parse("ctrl+alt+space");
        app.hotkey_errors[0] = Some(std::io::Error::from_raw_os_error(1409));
        app.hotkey_disabled[2] = true;
        app.recording = Some(Action::Move);
        app.hotkey_focus = Some(Control::Record(Action::Move));
        app.hotkey_modifiers = iced::keyboard::Modifiers::SHIFT;
        for (language, unset, inactive, listening, enabled, disabled, restore) in [
            (
                Language::ZhCn,
                "未设置",
                "未生效",
                "请按组合键",
                "已启用",
                "已禁用",
                "恢复默认",
            ),
            (
                Language::ZhTw,
                "未設定",
                "未生效",
                "請按組合鍵",
                "已啟用",
                "已停用",
                "還原預設",
            ),
            (
                Language::En,
                "Not set",
                "Inactive",
                "Press shortcut",
                "Enabled",
                "Disabled",
                "Restore default",
            ),
        ] {
            app.language = language;
            let tree = app.accessibility_tree();
            let get = |id| &tree.nodes[tree.find(&format!("window-move:settings:{id}")).unwrap()];
            let toggle = get("toggle-binding");
            assert_eq!(toggle.role, A11yRole::Button);
            assert!(toggle.name.contains(inactive) && toggle.name.contains("Ctrl + Alt + Space"));
            assert!(get("toggle-retry").enabled);
            let moving = get("foreground-binding");
            assert!(moving.focused && moving.focusable && moving.name.contains(listening));
            assert!(
                moving.name.contains("Shift") && moving.name.contains(app.tr("foreground_hotkey"))
            );
            assert!(get("hide-foreground-binding").name.contains(unset));
            assert!(
                !get("hide-foreground-clear").enabled && !get("hide-foreground-clear").focusable
            );
            let toggle_enable = get("toggle-enabled");
            assert_eq!(toggle_enable.role, A11yRole::Button);
            assert!(toggle_enable.enabled && toggle_enable.focusable);
            assert!(toggle_enable.name.contains(enabled));
            assert!(get("hide-foreground-enabled").name.contains(disabled));
            let hide_restore = get("hide-foreground-reset");
            assert!(hide_restore.enabled && hide_restore.focusable);
            assert!(hide_restore.name.contains(restore));
            assert!(!get("toggle-reset").enabled && !get("toggle-reset").focusable);
        }
    }

    #[test]
    fn settings_expose_the_drag_thumbnail_switch_in_three_languages() {
        let mut app = App::default();
        let id = "window-move:settings:hide-cross-screen-drag-thumbnail";
        assert!(app.accessibility_tree().find(id).is_none());
        app.settings = Some(crate::app::view::Section::ForegroundHotKey);
        for (language, label) in [
            (Language::ZhCn, "跨屏拖动时隐藏缩略图"),
            (Language::ZhTw, "跨螢幕拖曳時隱藏縮圖"),
            (Language::En, "Hide thumbnails when dragging across screens"),
        ] {
            app.language = language;
            let tree = app.accessibility_tree();
            let node = &tree.nodes[tree.find(id).unwrap()];
            assert_eq!(node.name, label);
            assert_eq!(node.role, A11yRole::CheckBox);
            assert!(node.selected && node.focusable && node.enabled);
        }
    }

    #[test]
    fn settings_expose_the_glass_blur_slider_label_range_and_value() {
        let mut app = App::default();
        assert!(app
            .accessibility_tree()
            .find("window-move:settings:glass-blur")
            .is_none());
        app.settings = Some(crate::app::view::Section::ForegroundHotKey);
        for (language, label) in [
            (Language::ZhCn, "毛玻璃模糊度"),
            (Language::ZhTw, "毛玻璃模糊度"),
            (Language::En, "Frosted blur"),
        ] {
            app.language = language;
            for blur in 0..=100 {
                app.glass_blur = blur;
                let tree = app.accessibility_tree();
                let node = &tree.nodes[tree.find("window-move:settings:glass-blur").unwrap()];
                assert_eq!(node.role, A11yRole::Slider);
                assert!(node.focusable && node.enabled);
                assert_eq!(node.name, format!("{label} · {blur}"));
                assert_eq!(node.value, Some(blur));
                assert_eq!(node.minimum, crate::win32::GLASS_BLUR_MIN);
                assert_eq!(node.maximum, crate::win32::GLASS_BLUR_MAX);
            }
        }
    }

    #[test]
    fn settings_expose_localized_close_choices_and_current_selection() {
        let mut app = App::default();
        assert!(app.accessibility_tree().find("window-move:close").is_none());
        app.settings = Some(crate::app::view::Section::ForegroundHotKey);
        for (language, label) in [
            (Language::ZhCn, "关闭窗口时"),
            (Language::ZhTw, "關閉視窗時"),
            (Language::En, "When closing the window"),
        ] {
            app.language = language;
            let tree = app.accessibility_tree();
            let group = &tree.nodes[tree.find("window-move:close").unwrap()];
            assert_eq!(group.name, label);
            assert_eq!(group.children.len(), 2);
            for (id, selected) in [("tray", true), ("exit", false)] {
                let key = format!("window-move:close:{id}");
                let node = &tree.nodes[tree.find(&key).unwrap()];
                assert_eq!(node.role, A11yRole::RadioButton);
                assert_eq!(node.selected, selected);
                assert!(node.focusable && node.enabled);
            }
        }
    }

    #[test]
    fn language_changes_names_but_not_ids() {
        let mut app = app();
        let zh = app.accessibility_tree();
        app.language = Language::En;
        let en = app.accessibility_tree();
        assert!(zh.root().name.contains("管理器"));
        assert!(en.root().name.contains("manager"));
        assert_eq!(zh.root().automation_id, en.root().automation_id);
        assert_eq!(zh.find("window-move:search"), en.find("window-move:search"));
    }

    #[test]
    fn menu_and_actions_follow_application_state() {
        let mut app = app();
        app.menu.generation += 1;
        app.menu.state = iced_cube::context_menu::State::new(vec![]);
        let _ = app.menu.state.update(iced_cube::context_menu::Event::Open(
            app.windows[1].target(),
            iced::Point::new(0.0, 0.0),
        ));
        let tree = app.accessibility_tree();
        let menu = tree.find("window-move:menu").expect("open menu node");
        assert_eq!(tree.nodes[menu].role, A11yRole::Menu);
        assert_eq!(tree.nodes[menu].expanded, Some(true));
        assert!(tree.find("window-move:action:move-to-screen:1").is_some());
        assert!(tree
            .find("window-move:action:template:template_left_half")
            .is_some());
    }

    #[test]
    fn arrange_actions_are_localized_in_both_scopes_and_preview() {
        for (language, horizontal, vertical) in [
            (Language::ZhCn, "横向平铺", "纵向平铺"),
            (Language::ZhTw, "橫向平鋪", "縱向平鋪"),
            (Language::En, "Tile horizontally", "Tile vertically"),
        ] {
            let mut app = app();
            app.language = language;
            app.select_window(101, false);
            for batch in [false, true] {
                if batch {
                    app.select_window(202, true);
                }
                let tree = app.accessibility_tree();
                for (template, label) in [
                    (LayoutTemplate::TileHorizontal, horizontal),
                    (LayoutTemplate::TileVertical, vertical),
                ] {
                    let id = format!("window-move:action:template:{}", template.label_key());
                    let node = &tree.nodes[tree.find(&id).unwrap()];
                    assert_eq!(node.name, label);
                    assert_eq!(node.role, A11yRole::Button);
                }
            }
            app.preview_arrange_selected(LayoutTemplate::TileHorizontal);
            let tree = app.accessibility_tree();
            let panel = &tree.nodes[tree.find("window-move:side-panel").unwrap()];
            assert!(panel.name.contains(horizontal));
            for state in ["maximized", "minimized"] {
                let id = format!("window-move:arrange:{state}");
                let toggle = &tree.nodes[tree.find(&id).unwrap()];
                assert_eq!(toggle.role, A11yRole::CheckBox);
                assert!(!toggle.selected);
                assert_eq!(toggle.name, app.tr(&format!("arrange_include_{state}")));
            }
            assert!(tree.find("window-move:arrange:confirm").is_some());
            assert!(tree.find("window-move:arrange:cancel").is_some());
            assert!(tree
                .find("window-move:action:template:template_tile_vertical")
                .is_none());
        }
    }

    #[test]
    fn search_query_filters_window_items() {
        let mut app = app();
        app.query = "Beta".into();
        let tree = app.accessibility_tree();
        assert!(tree.find("window-move:window:202").is_some());
        assert!(tree.find("window-move:window:101").is_none());
        let _ = Size::new(1.0, 1.0);
    }

    #[test]
    fn template_preview_exposes_rectangles_restore_notes_and_skips() {
        use super::super::multi_select::{BatchKind, BatchPreview};
        use crate::batch::PlannedWindow;
        use crate::templates::{TemplateSkipReason, TemplateSkipped};
        for (language, restore, minimized) in [
            (Language::ZhCn, "将还原最大化并放置", "已最小化"),
            (Language::ZhTw, "將還原最大化並放置", "已最小化"),
            (
                Language::En,
                "Will restore the maximized window and place it",
                "Minimized",
            ),
        ] {
            let mut app = app();
            app.language = language;
            let rect = Rect {
                left: 8,
                top: 8,
                right: 480,
                bottom: 308,
            };
            let item = |hwnd: usize, screen: usize, restores_maximized: bool| PlannedWindow {
                target: WindowInfo {
                    hwnd,
                    pid: 1,
                    screen,
                    title: format!("Window {hwnd}"),
                    program: "notepad.exe".into(),
                    state: WindowState::Normal,
                    topmost: false,
                    rect,
                }
                .target(),
                title: format!("Window {hwnd}"),
                screen,
                rect,
                arrangement: None,
                restores_maximized,
            };
            app.multi_select.preview = Some(BatchPreview {
                kind: BatchKind::Template(LayoutTemplate::LeftHalf),
                screen: 0,
                windows: vec![item(101, 0, false), item(202, 1, true)],
                unresolved: Vec::new(),
                skipped: vec![TemplateSkipped {
                    hwnd: 303,
                    title: "Window 303".into(),
                    reason: TemplateSkipReason::Minimized,
                }],
            });
            let tree = app.accessibility_tree();
            let panel = &tree.nodes[tree.find("window-move:side-panel").unwrap()];
            assert!(panel.name.contains(&app.tr("template_left_half")));
            let placed = &tree.nodes[tree.find("window-move:batch:window:101").unwrap()];
            assert_eq!(placed.role, A11yRole::ListItem);
            assert!(placed.name.contains("Window 101"));
            assert!(placed
                .name
                .contains(&app.tr("batch_preview_screen").replace("{screen}", "1")));
            assert!(placed.name.contains(
                &app.tr("batch_preview_rect")
                    .replace("{left}", "8")
                    .replace("{top}", "8")
                    .replace("{width}", "472")
                    .replace("{height}", "300")
            ));
            assert!(!placed.name.contains(restore));
            let restored = &tree.nodes[tree.find("window-move:batch:window:202").unwrap()];
            assert!(restored.name.contains(restore));
            let skipped = &tree.nodes[tree.find("window-move:batch:skipped:303").unwrap()];
            assert!(skipped.name.contains("Window 303") && skipped.name.contains(minimized));
            let group = &tree.nodes[tree.find("window-move:batch:skipped").unwrap()];
            assert!(group.name.contains("1"));
            let confirm = &tree.nodes[tree.find("window-move:batch:confirm").unwrap()];
            assert!(confirm.enabled && confirm.focusable);
            assert!(tree.find("window-move:batch:cancel").is_some());
        }
        let mut app = app();
        app.language = Language::En;
        app.multi_select.preview = Some(BatchPreview {
            kind: BatchKind::Template(LayoutTemplate::LeftHalf),
            screen: 0,
            windows: Vec::new(),
            unresolved: Vec::new(),
            skipped: vec![TemplateSkipped {
                hwnd: 303,
                title: "Window 303".into(),
                reason: TemplateSkipReason::Minimized,
            }],
        });
        let tree = app.accessibility_tree();
        let confirm = &tree.nodes[tree.find("window-move:batch:confirm").unwrap()];
        assert!(!confirm.enabled && !confirm.focusable);
        let cancel = &tree.nodes[tree.find("window-move:batch:cancel").unwrap()];
        assert!(cancel.enabled && cancel.focusable);
    }
}
