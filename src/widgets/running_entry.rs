use iced::alignment::{Horizontal, Vertical};
use iced::keyboard::key::Named;
use iced::keyboard::Modifiers;
use iced::widget::{button, column, container, row, text, text_input};
use iced::{Border, Color, Length, Task as Command};
use iced_aw::{drop_down, DropDown};
use log::{info, warn};

use super::CustomWidget;
use crate::state::{EntryEditAction, EntryEditInfo, State};
use crate::time_entry::TimeEntry;
use crate::utils::Client;
use crate::widgets::icon_button;

#[derive(Clone, Debug, Default)]
pub struct RunningEntry {
    draft_description: String,
    /// Index into the current suggestions; `None` means free text.
    highlighted: Option<usize>,
    /// The list was closed by Esc or a click away, until the next input.
    dismissed: bool,
    /// Number of suggestions for the current draft, for key handling
    /// (`handle_key` has no access to the state).
    visible_count: usize,
}

#[derive(Clone, Debug)]
pub enum RunningEntryMessage {
    // Private
    Create,
    EditDraft(String),
    StartSuggestion(Box<TimeEntry>),
    Dismiss,
    Stop,
    SubmitOk(Box<TimeEntry>),
    // Public
    StartEditing(Box<TimeEntry>),
    Error(String),
    SyncUpdate(EntryEditInfo),
}

impl CustomWidget<RunningEntryMessage> for RunningEntry {
    fn view(&self, state: &State) -> iced::Element<'_, RunningEntryMessage> {
        let profile = state.current_profile();
        let Some(entry) = profile.running_entry.clone() else {
            return self.new_entry_input(state);
        };

        let project = entry.project(&profile.projects);
        let name = entry.description_text();
        let duration = entry.duration_string();
        container(
            row![
                button(text(name).wrapping(text::Wrapping::None))
                    .width(Length::Fill)
                    .style(|_, _| button::Style {
                        text_color: Color::WHITE,
                        ..button::Style::default()
                    })
                    .on_press_with(move || RunningEntryMessage::StartEditing(
                        Box::new(entry.clone())
                    ))
                    .clip(true),
                column![
                    text(duration).width(Length::Fixed(50f32)),
                    container(project.project_badge()),
                ]
                .align_x(Horizontal::Right)
                .padding([4, 0]),
                icon_button(iced_fonts::Bootstrap::Pause)
                    .style(button::primary)
                    .on_press(RunningEntryMessage::Stop)
                    .width(Length::Fixed(28.0)),
            ]
            .spacing(10)
            .padding(iced::Padding {
                right: 10.0,
                top: 4.0,
                bottom: 4.0,
                left: 0.0,
            })
            .align_y(Vertical::Center),
        )
        .style(|_| container::Style {
            background: Some(iced::color!(0x161616).into()),
            text_color: Some(Color::WHITE),
            ..container::Style::default()
        })
        .into()
    }

    fn update(
        &mut self,
        message: RunningEntryMessage,
        state: &State,
    ) -> Command<RunningEntryMessage> {
        use RunningEntryMessage::*;
        let profile = state.current_profile();
        match message {
            Create => {
                let picked = self.highlighted.and_then(|i| {
                    suggestions(
                        &profile.time_entries,
                        &self.draft_description,
                        SUGGESTION_LIMIT,
                    )
                    .get(i)
                    .map(|e| (*e).clone())
                });
                if let Some(entry) = picked {
                    return Command::done(StartSuggestion(Box::new(entry)));
                }
                let token = state.api_token();
                let description = self.draft_description.clone();
                let Some(workspace_id) = profile.default_workspace else {
                    return Command::done(Error(
                        "No workspace selected!".to_owned(),
                    ));
                };
                let project_id = profile.default_project;
                Command::future(async move {
                    let client = Client::from_api_token(&token);
                    let fut = TimeEntry::create_running(
                        Some(description),
                        workspace_id,
                        project_id,
                        vec![],
                        &client,
                    );
                    match fut.await {
                        Err(e) => Error(e.to_string()),
                        Ok(entry) => SubmitOk(Box::new(entry)),
                    }
                })
            }
            StartSuggestion(entry) => {
                let token = state.api_token();
                Command::future(async move {
                    let client = Client::from_api_token(&token);
                    match entry.duplicate(&client).await {
                        Err(e) => Error(e.to_string()),
                        Ok(entry) => SubmitOk(Box::new(entry)),
                    }
                })
            }
            SubmitOk(entry) => {
                self.draft_description = String::new();
                self.highlighted = None;
                self.dismissed = false;
                self.visible_count = 0;
                Command::done(SyncUpdate(EntryEditInfo {
                    action: EntryEditAction::Create,
                    entry: *entry,
                }))
            }
            EditDraft(text) => {
                self.on_draft_changed(text, &profile.time_entries);
                Command::none()
            }
            Dismiss => {
                self.dismissed = true;
                self.highlighted = None;
                Command::none()
            }
            Stop => {
                if let Some(entry) = profile.running_entry.clone() {
                    info!("Stopping running entry {}...", entry.id);
                    let token = state.api_token();
                    Command::future(async move {
                        let client = Client::from_api_token(&token);
                        match entry.stop(&client).await {
                            Err(e) => Error(e.to_string()),
                            Ok(entry) => SyncUpdate(EntryEditInfo {
                                action: EntryEditAction::Update,
                                entry,
                            }),
                        }
                    })
                } else {
                    warn!("Requested to stop a nonexistent running entry.");
                    Command::none()
                }
            }
            _ => Command::none(),
        }
    }

    fn handle_key(
        &mut self,
        key: Named,
        _modifiers: Modifiers,
    ) -> Option<Command<RunningEntryMessage>> {
        let n = self.visible_count;
        if n == 0 || self.dismissed {
            return None;
        }
        match key {
            Named::ArrowDown => {
                self.highlighted =
                    Some(self.highlighted.map_or(0, |i| (i + 1) % n));
            }
            Named::ArrowUp => {
                self.highlighted =
                    Some(self.highlighted.map_or(n - 1, |i| (i + n - 1) % n));
            }
            Named::Escape => {
                self.dismissed = true;
                self.highlighted = None;
            }
            _ => return None,
        }
        Some(Command::none())
    }
}

impl RunningEntry {
    fn on_draft_changed(&mut self, text: String, entries: &[TimeEntry]) {
        self.visible_count =
            suggestions(entries, &text, SUGGESTION_LIMIT).len();
        self.draft_description = text;
        self.highlighted = None;
        self.dismissed = false;
    }

    fn new_entry_input(
        &self,
        state: &State,
    ) -> iced::Element<'_, RunningEntryMessage> {
        let profile = state.current_profile();
        let list = suggestions(
            &profile.time_entries,
            &self.draft_description,
            SUGGESTION_LIMIT,
        );
        let expanded = !self.dismissed && !list.is_empty();
        let items: Vec<iced::Element<'_, RunningEntryMessage>> = list
            .into_iter()
            .enumerate()
            .map(|(i, entry)| {
                let highlighted = self.highlighted == Some(i);
                let mut meta =
                    row![entry.project(&profile.projects).project_badge()]
                        .spacing(6)
                        .align_y(Vertical::Center);
                if !entry.tags.is_empty() {
                    meta = meta.push(
                        text(entry.tags.join(", "))
                            .size(12)
                            .color(iced::color!(0xd8d8d8)),
                    );
                }
                button(column![
                    text(entry.description_text())
                        .wrapping(text::Wrapping::None),
                    meta
                ])
                .style(move |_, status| {
                    let background = if highlighted {
                        iced::color!(0x333333)
                    } else if matches!(
                        status,
                        button::Status::Hovered | button::Status::Pressed
                    ) {
                        iced::color!(0x2a2a2a)
                    } else {
                        iced::color!(0x161616)
                    };
                    button::Style {
                        background: Some(background.into()),
                        text_color: Color::WHITE,
                        ..button::Style::default()
                    }
                })
                .on_press(RunningEntryMessage::StartSuggestion(Box::new(
                    entry.clone(),
                )))
                .width(Length::Fill)
                .clip(true)
                .into()
            })
            .collect();
        let overlay = container(iced::widget::Column::with_children(items))
            .style(|_| container::Style {
                background: Some(iced::color!(0x161616).into()),
                text_color: Some(Color::WHITE),
                border: Border {
                    color: iced::color!(0x444444),
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..container::Style::default()
            });
        let input = row![
            text_input("Create new entry...", &self.draft_description)
                .id("running-entry-input")
                .style(|_, _| text_input::Style {
                    background: iced::color!(0x161616).into(),
                    border: iced::Border::default(),
                    icon: Color::WHITE,
                    placeholder: iced::color!(0xd8d8d8),
                    value: Color::WHITE,
                    selection: Color::WHITE,
                })
                .on_input(RunningEntryMessage::EditDraft)
                .on_submit(RunningEntryMessage::Create),
            button("Create").on_press(RunningEntryMessage::Create)
        ];
        // The overlay is as wide as the input row (the `DropDown` default),
        // so unlike `TagEditor` it needs no width/height restrictions.
        DropDown::new(input, overlay, expanded)
            .on_dismiss(RunningEntryMessage::Dismiss)
            .alignment(drop_down::Alignment::Bottom)
            .offset(drop_down::Offset { x: 0.0, y: 2.0 })
            .into()
    }
}

pub const SUGGESTION_LIMIT: usize = 7;

/// Past entries whose description contains `query`, newest first,
/// deduplicated by (description, project, tags).
pub fn suggestions<'a>(
    entries: &'a [TimeEntry],
    query: &str,
    limit: usize,
) -> Vec<&'a TimeEntry> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return vec![];
    }
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for entry in entries {
        let Some(desc) = entry.description.as_deref() else {
            continue;
        };
        // `ProjectId` is not `Hash`, so dedup with a `Vec`: at most a few
        // hundred entries are loaded.
        let key = (desc, entry.project_id, &entry.tags);
        if desc.to_lowercase().contains(&query) && !seen.contains(&key) {
            seen.push(key);
            out.push(entry);
            if out.len() == limit {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod test {
    use iced::keyboard::key::Named;
    use iced::keyboard::Modifiers;

    use super::{suggestions, CustomWidget as _, RunningEntry};
    use crate::entities::ProjectId;
    use crate::time_entry::TimeEntry;

    fn e(
        id: u64,
        desc: Option<&str>,
        project: Option<u64>,
        tags: &[&str],
    ) -> TimeEntry {
        TimeEntry {
            id,
            description: desc.map(str::to_owned),
            project_id: project.map(ProjectId::new),
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn cyrillic_case_insensitive() {
        let es = [e(1, Some("Обед"), None, &[])];
        assert_eq!(suggestions(&es, "обе", 7).len(), 1);
        assert_eq!(suggestions(&es, "ОБЕ", 7).len(), 1);
    }

    #[test]
    fn substring_anywhere() {
        let es = [e(1, Some("ревью кода"), None, &[])];
        assert_eq!(suggestions(&es, "код", 7).len(), 1);
    }

    #[test]
    fn empty_or_blank_query_gives_nothing() {
        let es = [e(1, Some("a"), None, &[])];
        assert!(suggestions(&es, "", 7).is_empty());
        assert!(suggestions(&es, "   ", 7).is_empty());
    }

    #[test]
    fn dedup_keeps_newest_first() {
        let es = [
            e(3, Some("a"), Some(1), &["t"]),
            e(2, Some("a"), Some(1), &["t"]),
            e(1, Some("ab"), None, &[]),
        ];
        let ids: Vec<u64> =
            suggestions(&es, "a", 7).iter().map(|x| x.id).collect();
        assert_eq!(ids, [3, 1]);
    }

    #[test]
    fn same_description_different_project_kept() {
        let es = [e(2, Some("a"), Some(1), &[]), e(1, Some("a"), Some(2), &[])];
        assert_eq!(suggestions(&es, "a", 7).len(), 2);
    }

    #[test]
    fn skips_entries_without_description_and_respects_limit() {
        let mut es: Vec<TimeEntry> = (0..10)
            .map(|i| e(i, Some(&format!("x{i}")), None, &[]))
            .collect();
        es.push(e(99, None, None, &[]));
        assert_eq!(suggestions(&es, "x", 7).len(), 7);
    }

    #[test]
    fn arrows_cycle_highlight() {
        let mut w = RunningEntry {
            visible_count: 3,
            ..Default::default()
        };
        w.handle_key(Named::ArrowDown, Modifiers::empty());
        assert_eq!(w.highlighted, Some(0));
        w.handle_key(Named::ArrowUp, Modifiers::empty());
        assert_eq!(w.highlighted, Some(2));
        w.handle_key(Named::ArrowDown, Modifiers::empty());
        assert_eq!(w.highlighted, Some(0));
    }

    #[test]
    fn up_from_nothing_goes_to_last() {
        let mut w = RunningEntry {
            visible_count: 3,
            ..Default::default()
        };
        w.handle_key(Named::ArrowUp, Modifiers::empty());
        assert_eq!(w.highlighted, Some(2));
    }

    #[test]
    fn escape_dismisses() {
        let mut w = RunningEntry {
            visible_count: 3,
            highlighted: Some(1),
            ..Default::default()
        };
        w.handle_key(Named::Escape, Modifiers::empty());
        assert!(w.dismissed);
        assert_eq!(w.highlighted, None);
    }

    #[test]
    fn keys_ignored_while_running() {
        let mut w = RunningEntry::default(); // visible_count == 0
        assert!(w.handle_key(Named::ArrowDown, Modifiers::empty()).is_none());
        assert_eq!(w.highlighted, None);
    }

    #[test]
    fn keys_ignored_when_dismissed() {
        let mut w = RunningEntry {
            visible_count: 3,
            dismissed: true,
            ..Default::default()
        };
        assert!(w.handle_key(Named::ArrowDown, Modifiers::empty()).is_none());
    }

    #[test]
    fn edit_draft_resets_highlight() {
        let es = [e(1, Some("abc"), None, &[]), e(2, Some("abd"), None, &[])];
        let mut w = RunningEntry {
            highlighted: Some(5),
            dismissed: true,
            visible_count: 9,
            ..Default::default()
        };
        w.on_draft_changed("ab".to_owned(), &es);
        assert_eq!(w.highlighted, None);
        assert!(!w.dismissed);
        assert_eq!(w.visible_count, 2);
        assert_eq!(w.draft_description, "ab");
    }
}
