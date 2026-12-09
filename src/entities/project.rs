use iced::widget::text;
use iced_aw::badge;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ProjectId(u64);

impl ProjectId {
    #[cfg(test)]
    pub const fn new(id: u64) -> Self {
        Self(id)
    }
}

impl std::fmt::Display for ProjectId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Black on light backgrounds, white on dark ones.
fn readable_text_color(background: iced::Color) -> iced::Color {
    let luma = 0.114f32.mul_add(
        background.b,
        0.299f32.mul_add(background.r, 0.587 * background.g),
    );
    if luma > 0.5 {
        iced::Color::BLACK
    } else {
        iced::Color::WHITE
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub active: bool,
    pub color: String,
}

impl std::fmt::Display for Project {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

impl Project {
    pub fn parsed_color(&self) -> iced::Color {
        iced::Color::parse(&self.color).expect("Project color must be valid")
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum MaybeProject {
    Some(Project),
    #[default]
    None,
}

impl std::fmt::Display for MaybeProject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Some(p) => p.fmt(f),
            Self::None => f.write_str("---"),
        }
    }
}

impl From<Project> for MaybeProject {
    fn from(value: Project) -> Self {
        Self::Some(value)
    }
}

impl From<Option<Project>> for MaybeProject {
    fn from(value: Option<Project>) -> Self {
        value.map_or(Self::None, Self::Some)
    }
}

impl From<MaybeProject> for Option<Project> {
    fn from(val: MaybeProject) -> Self {
        match val {
            MaybeProject::Some(p) => Some(p),
            MaybeProject::None => None,
        }
    }
}

impl MaybeProject {
    pub const fn id(&self) -> Option<ProjectId> {
        match self {
            Self::Some(p) => Some(p.id),
            Self::None => None,
        }
    }

    pub fn project_badge<'a, T>(
        &self,
    ) -> badge::Badge<'a, T, iced::Theme, iced::Renderer> {
        if let Self::Some(project) = self {
            let color = project.parsed_color();
            let text_color = readable_text_color(color);
            badge(text(project.name.clone()).size(10).line_height(1.0)).style(
                move |_, _| badge::Style {
                    background: color.into(),
                    text_color,
                    ..badge::Style::default()
                },
            )
        } else {
            badge(text("No project".to_owned()).size(10).line_height(1.0))
                .style(iced_aw::style::badge::light)
        }
        .height(22)
    }
}

#[cfg(test)]
mod test {
    use super::readable_text_color;

    #[test]
    fn badge_text_contrasts_with_background() {
        assert_eq!(
            readable_text_color(iced::color!(0x3a3a3a)),
            iced::Color::WHITE
        );
        assert_eq!(
            readable_text_color(iced::color!(0xf5c518)),
            iced::Color::BLACK
        );
    }
}
