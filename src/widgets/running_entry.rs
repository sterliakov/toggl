use iced::alignment::{Horizontal, Vertical};
use iced::widget::{button, column, container, row, text, text_input};
use iced::{Color, Length, Task as Command};
use log::{info, warn};

use super::CustomWidget;
use crate::state::{EntryEditAction, EntryEditInfo, State};
use crate::time_entry::TimeEntry;
use crate::utils::Client;
use crate::widgets::icon_button;

#[derive(Clone, Debug, Default)]
pub struct RunningEntry {
    draft_description: String,
}

#[derive(Clone, Debug)]
pub enum RunningEntryMessage {
    // Private
    Create,
    EditDraft(String),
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
            return self.new_entry_input();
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
            SubmitOk(entry) => {
                self.draft_description = String::new();
                Command::done(SyncUpdate(EntryEditInfo {
                    action: EntryEditAction::Create,
                    entry: *entry,
                }))
            }
            EditDraft(text) => {
                self.draft_description = text;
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
}

impl RunningEntry {
    fn new_entry_input(&self) -> iced::Element<'_, RunningEntryMessage> {
        row![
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
        ]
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
    use super::suggestions;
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
}
