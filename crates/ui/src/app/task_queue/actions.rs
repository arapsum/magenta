use gpui_kit::{Context, Window};
use magenta_core::{
    RepositoryBranchFile,
    task_queue::{Change, Item, State, TestOutcome},
};

use super::{PatchPreview, QueueWindow, Screen, forms};

impl QueueWindow {
    pub(super) fn select(&mut self, id: u64, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.busy() && self.queue().is_some_and(|queue| queue.item(id).is_some()) {
            self.selected = Some(id);
            self.review_files = None;
            self.notice = None;
            self.detail(window, cx);
        }
    }

    pub(super) fn edit_item(
        &mut self,
        existing: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.busy() || self.queue().is_none() {
            return;
        }
        let item = self.item().filter(|item| *item.state() == State::Unclaimed);
        if existing && item.is_none() {
            return;
        }
        let form = forms::EditItem::new(item.filter(|_| existing), window, cx);
        self.screen = Screen::Edit(form);
        self.error = None;
        cx.notify();
    }

    pub(super) fn save_item(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Screen::Edit(form) = &self.screen else {
            return;
        };
        let definition = form.definition(cx);
        if let Some(version) = form.version {
            self.edit(Change::Edit(version, definition), window, cx);
        } else {
            let workflow = self.workflow.clone();
            self.perform(
                "Saving work item…",
                async move { workflow.edit(Change::Add(definition)).await },
                |view, board, window, cx| {
                    view.selected = board
                        .tasks()
                        .iter()
                        .find(|task| task.id() == view.workflow.task_id())
                        .and_then(|task| task.queue().items().last().map(Item::id));
                    view.snapshot(board);
                    view.detail(window, cx);
                },
                window,
                cx,
            );
        }
    }

    pub(super) fn edit(&mut self, change: Change, window: &Window, cx: &mut Context<'_, Self>) {
        if matches!(change, Change::Reclaim(_)) && self.busy_checkout(cx) {
            return;
        }
        let workflow = self.workflow.clone();
        self.perform(
            "Saving queue…",
            async move { workflow.edit(change).await },
            Self::saved,
            window,
            cx,
        );
    }

    fn saved(
        &mut self,
        board: magenta_core::project_tasks::TaskBoard,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.snapshot(board);
        self.notice = None;
        self.detail(window, cx);
    }

    pub(super) fn claim_item(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(item) = self.item().filter(|item| *item.state() == State::Unclaimed) else {
            return;
        };
        self.screen = Screen::ClaimName(forms::ClaimName::new(item.version(), window, cx));
        self.error = None;
        cx.notify();
    }

    pub(super) fn prepare_claim(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Screen::ClaimName(form) = &self.screen else {
            return;
        };
        let version = form.version;
        let claimant = form.name.read(cx).value().trim().to_owned();
        let path = form.destination.read(cx).value();
        let destination = (!path.trim().is_empty()).then(|| std::path::PathBuf::from(path.trim()));
        let workflow = self.workflow.clone();
        self.perform(
            "Checking Git worktree…",
            async move { workflow.prepare_claim(version, claimant, destination).await },
            move |view, claim, _, _| {
                view.screen = Screen::ConfirmClaim(version, claim);
            },
            window,
            cx,
        );
    }

    pub(super) fn confirm_claim(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Screen::ConfirmClaim(version, claim) = &self.screen else {
            return;
        };
        let version = *version;
        let claim = claim.clone();
        let workflow = self.workflow.clone();
        self.screen = Screen::Detail;
        self.perform(
            "Creating build worktree…",
            async move { workflow.claim(version, claim).await },
            Self::saved,
            window,
            cx,
        );
    }

    pub(super) fn resume_claim(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(version) = self.item().map(Item::version) else {
            return;
        };
        let workflow = self.workflow.clone();
        self.perform(
            "Resuming worktree setup…",
            async move { workflow.resume_claim(version).await },
            Self::saved,
            window,
            cx,
        );
    }

    pub(super) fn open_build(
        &mut self,
        changes: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(version) = self.item().map(Item::version) else {
            return;
        };
        let workflow = self.workflow.clone();
        self.perform("Opening build worktree…", async move { workflow.open_build(version).await }, move |view, (project, draft), _, cx| {
            let draft = (!changes).then_some(draft.as_str());
            if !view.main.show(project, draft, changes, cx) {
                view.error = Some("Finish the current action in the main window, then open this worktree again.".into());
            }
        }, window, cx);
    }

    pub(super) fn open_original(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let workflow = self.workflow.clone();
        self.perform("Opening project changes…", async move { workflow.open_project().await }, |view, project, _, cx| {
            if !view.main.show(project, None, true, cx) {
                view.error = Some("Finish the current action in the main window, then open project changes again.".into());
            }
        }, window, cx);
    }

    pub(super) fn delegate_build(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(version) = self
            .item()
            .filter(|item| matches!(item.state(), State::Building(_)))
            .map(Item::version)
        else {
            return;
        };
        let workflow = self.workflow.clone();
        self.perform(
            "Opening build worktree…",
            async move { workflow.open_build(version).await },
            move |view, (project, draft), _, cx| {
                if !view
                    .main
                    .delegate(view.workflow.clone(), version, project.root, draft, cx)
                {
                    view.error = Some(
                        "Finish the current action in the main window, then try again.".into(),
                    );
                }
            },
            window,
            cx,
        );
    }

    fn busy_checkout(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let Some(claim) = self.item().and_then(|item| item.state().claim()) else {
            return false;
        };
        if self
            .main
            .view
            .read_with(cx, |main, _| {
                main.coding_agents.using_folder(&claim.worktree.destination)
            })
            .unwrap_or(false)
        {
            self.error = Some(
                "End the coding agent in this worktree before submitting or reclaiming it.".into(),
            );
            cx.notify();
            return true;
        }
        false
    }

    pub(super) fn submit(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.busy_checkout(cx) {
            return;
        }
        let Some(version) = self.item().map(Item::version) else {
            return;
        };
        let workflow = self.workflow.clone();
        self.perform(
            "Checking the worktree commit…",
            async move { workflow.submit(version).await },
            |view, board, window, cx| {
                view.saved(board, window, cx);
                view.load_files(window, cx);
            },
            window,
            cx,
        );
    }

    pub(super) fn load_files(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(version) = self.item().map(Item::version) else {
            return;
        };
        let workflow = self.workflow.clone();
        self.perform(
            "Loading reviewed paths…",
            async move { workflow.review_files(version).await },
            move |view, files, _, _| {
                view.review_files = Some((version, files));
            },
            window,
            cx,
        );
    }

    pub(super) fn preview(
        &mut self,
        file: RepositoryBranchFile,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(version) = self.item().map(Item::version) else {
            return;
        };
        let workflow = self.workflow.clone();
        let selected = file.clone();
        self.perform(
            "Loading file diff…",
            async move { workflow.review_diff(version, selected).await },
            move |view, patch, window, cx| {
                view.screen = Screen::Preview(file, PatchPreview::new(patch, window, cx));
            },
            window,
            cx,
        );
    }

    pub(super) fn edit_test(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(item) = self.item() else {
            return;
        };
        let State::Reviewing(_, review) = item.state() else {
            return;
        };
        self.screen = Screen::Test(forms::TestForm::new(
            item.version(),
            review.test.as_ref(),
            window,
            cx,
        ));
        self.error = None;
        cx.notify();
    }

    pub(super) fn save_test(
        &mut self,
        outcome: TestOutcome,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Screen::Test(form) = &self.screen else {
            return;
        };
        self.edit(
            Change::RecordTest(form.version, form.result(outcome, cx)),
            window,
            cx,
        );
    }

    pub(super) fn review_integration(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(version) = self.item().map(Item::version) else {
            return;
        };
        let workflow = self.workflow.clone();
        self.perform(
            "Checking the target branch…",
            async move { workflow.review_target(version).await },
            move |view, target, _, _| {
                view.screen = Screen::Approve(version, target);
            },
            window,
            cx,
        );
    }

    pub(super) fn approve(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Screen::Approve(version, target) = &self.screen else {
            return;
        };
        let version = *version;
        let target = target.clone();
        let workflow = self.workflow.clone();
        self.screen = Screen::Detail;
        self.perform(
            "Applying the approved patch…",
            async move { workflow.approve_and_apply(version, target).await },
            |view, board, window, cx| {
                view.saved(board, window, cx);
                view.notice =
                    Some("Patch applied. Commit it in Project changes, then confirm integration.");
            },
            window,
            cx,
        );
    }

    pub(super) fn finish_integration(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(version) = self.item().map(Item::version) else {
            return;
        };
        let workflow = self.workflow.clone();
        self.perform(
            "Checking the project commit…",
            async move { workflow.finish_integration(version).await },
            |view, board, window, cx| {
                view.saved(board, window, cx);
                view.notice =
                    Some("Integration verified. Work waiting on this item can now be claimed.");
            },
            window,
            cx,
        );
    }
}
