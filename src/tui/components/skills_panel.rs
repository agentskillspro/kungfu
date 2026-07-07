//! Skills panel component for browsing and selecting skills

use crate::skill::SkillMetadata;
use crate::tui::theme::Theme;

use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState},
    Frame,
};

/// Skills panel state
pub struct SkillsPanel {
    /// Available skills
    pub skills: Vec<SkillMetadata>,
    /// Current selection state
    pub state: ListState,
    /// Search filter (future use)
    #[allow(dead_code)] // backs the skills-panel search box (deferred)
    pub search_filter: String,
}

impl SkillsPanel {
    pub fn new(skills: Vec<SkillMetadata>) -> Self {
        let mut state = ListState::default();
        if !skills.is_empty() {
            state.select(Some(0));
        }

        Self {
            skills,
            state,
            search_filter: String::new(),
        }
    }

    /// Select the previous skill
    pub fn select_previous(&mut self) {
        if self.skills.is_empty() {
            return;
        }

        let current = self.state.selected().unwrap_or(0);
        let new_idx = if current == 0 {
            self.skills.len() - 1
        } else {
            current - 1
        };
        self.state.select(Some(new_idx));
    }

    /// Select the next skill
    pub fn select_next(&mut self) {
        if self.skills.is_empty() {
            return;
        }

        let current = self.state.selected().unwrap_or(0);
        let new_idx = (current + 1) % self.skills.len();
        self.state.select(Some(new_idx));
    }

    /// Get the currently selected skill
    pub fn selected_skill(&self) -> Option<&SkillMetadata> {
        self.state.selected().and_then(|i| self.skills.get(i))
    }

    /// Render the skills panel
    pub fn render(&mut self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Theme::border())
            .title(" Skills ")
            .title_style(Theme::title());

        if self.skills.is_empty() {
            let empty_msg = ratatui::widgets::Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    "  No skills found",
                    Theme::muted(),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "  Check your skills directory or run:",
                    Theme::muted(),
                )),
                Line::from(Span::styled(
                    "  kungfu update && kungfu install demo-echo",
                    Style::default().fg(Theme::ACCENT),
                )),
            ])
            .block(block);

            frame.render_widget(empty_msg, area);
            return;
        }

        let items: Vec<ListItem> = self
            .skills
            .iter()
            .enumerate()
            .map(|(idx, skill)| {
                let is_selected = self.state.selected() == Some(idx);

                let name_style = if is_selected {
                    Theme::highlight()
                } else {
                    Style::default().fg(Theme::TEXT_PRIMARY)
                };

                let desc = if skill.description.len() > 50 {
                    format!("{}...", &skill.description[..47])
                } else {
                    skill.description.clone()
                };

                let content = vec![
                    Line::from(vec![
                        Span::styled(
                            if is_selected { "▶ " } else { "  " },
                            Theme::highlight(),
                        ),
                        Span::styled(&skill.name, name_style.add_modifier(Modifier::BOLD)),
                        Span::styled(
                            format!(" v{}", skill.version),
                            Theme::muted(),
                        ),
                    ]),
                    Line::from(Span::styled(
                        format!("    {}", desc),
                        Theme::muted(),
                    )),
                ];

                ListItem::new(content)
            })
            .collect();

        let list = List::new(items)
            .block(block)
            .highlight_style(Theme::selected())
            .highlight_spacing(ratatui::widgets::HighlightSpacing::Always);

        frame.render_stateful_widget(list, area, &mut self.state);
    }
}
