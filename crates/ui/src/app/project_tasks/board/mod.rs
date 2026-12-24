//! The board and list share the saved history. Live work belongs to the
//! selected task, independently of where keyboard navigation has moved.
mod cards;
mod navigation;
mod refresh;
mod render;

use super::*;
use crate::components::{tabbable_button, visual};
use gpui_kit::{Pixels, assets::IconName as Glyph, component::Disableable as _};

const STAGES: [Stage; 4] = [
    Stage::NeedsPlan,
    Stage::NeedsReview,
    Stage::NeedsDecision,
    Stage::Approved,
];

const fn heading(stage: Stage) -> &'static str {
    match stage {
        Stage::NeedsPlan => "To plan",
        Stage::NeedsReview => "Plan review",
        Stage::NeedsDecision => "Your decision",
        Stage::Approved => "Approved",
    }
}

type Columns<'a> = [Vec<&'a ProjectTask>; 4];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Page {
    List,
    Board,
    Detail,
}

pub(super) struct BoardView {
    pub(super) page: Page,
    pub(super) cursor: Option<u64>,
    pub(super) refresh: Option<Task<()>>,
    refresh_error: Option<String>,
    focus: FocusHandle,
    folded: [bool; 4],
    viewport: Option<(bool, gpui_kit::Size<Pixels>)>,
    scroll: [ScrollHandle; 4],
    stack: ScrollHandle,
}

impl BoardView {
    pub(super) fn new(board: bool, cx: &App) -> Self {
        Self {
            page: if board { Page::Board } else { Page::List },
            cursor: None,
            refresh: None,
            refresh_error: None,
            focus: cx.focus_handle().tab_stop(true),
            folded: [false; 4],
            viewport: None,
            scroll: std::array::from_fn(|_| ScrollHandle::new()),
            stack: ScrollHandle::new(),
        }
    }
}

impl TaskPanel {
    pub(super) fn on_board(&self) -> bool {
        self.view.page == Page::Board && self.preview.is_none() && self.board.is_some()
    }

    pub(super) fn allows(&self, intent: Intent) -> bool {
        if self.busy() {
            return intent == Intent::Board
                || (self.on_board()
                    && self.selected.is_some_and(|id| intent == Intent::Select(id)));
        }
        true
    }

    fn columns(&self) -> Columns<'_> {
        let mut columns = Columns::default();
        for task in self.board.iter().flat_map(TaskBoard::tasks).rev() {
            let index = match task.stage() {
                Stage::NeedsPlan => 0,
                Stage::NeedsReview => 1,
                Stage::NeedsDecision => 2,
                Stage::Approved => 3,
            };
            columns[index].push(task);
        }
        columns
    }

    pub(super) fn stacked(width: Pixels, cx: &App) -> bool {
        // Four 212 px cards, three 12 px gaps, 16 px gutters and the frame.
        let inner = (width - px(44.)).min(px(980.)) - px(2.);
        inner < px(916.) + (cx.theme().font_size - px(15.)).max(px(0.)) * 32.
    }

    pub(super) fn board_height(&self, stacked: bool) -> Pixels {
        if stacked {
            return px(716.);
        }
        let count = self
            .columns()
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or_default();
        match count {
            0..=1 => px(372.),
            2 => px(446.),
            3 => px(560.),
            _ => px(716.),
        }
    }
}
