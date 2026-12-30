//! A disposable local agent fixture for the real renderer and input tests.
use super::*;

impl MainView {
    pub(in crate::app) fn review_test_agent(
        &mut self,
        folder: &Path,
        terminal: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.start_agent_setup(
            Some(folder.to_owned()),
            "Review the new health endpoint.".into(),
            window,
            cx,
        );
        let profile = Profile {
            name: "Test agent".into(),
            program: "python3".into(),
            arguments: vec![format!(
                "{}/test/app/agent_fixture.py",
                env!("CARGO_MANIFEST_DIR")
            )],
            transport: if terminal {
                Transport::Terminal
            } else {
                Transport::Acp
            },
        };
        self.coding_agents
            .launcher
            .as_mut()
            .unwrap()
            .prepare(&profile, None);
        cx.notify();
    }

    pub(in crate::app) fn test_launch_draft(&self, cx: &App) -> Option<(PathBuf, String)> {
        let form = self.coding_agents.launcher.as_ref()?;
        Some((
            form.folder.clone()?,
            form.draft.read(cx).value().to_string(),
        ))
    }

    pub(in crate::app) fn extend_test_permission(&mut self, cx: &mut Context<'_, Self>) {
        use std::fmt::Write as _;
        let permission = self
            .coding_agents
            .current()
            .unwrap()
            .pending
            .first_mut()
            .unwrap();
        for n in 1..=12 {
            write!(permission.detail, "\n  tests/endpoint-{n:02}.ts").unwrap();
        }
        cx.notify();
    }

    pub(in crate::app) fn test_decision_target(&self) -> Option<(u64, u64)> {
        let session = self.coding_agents.session()?;
        Some((session.id, session.pending.first()?.serial))
    }

    pub(in crate::app) fn test_late_decline(
        &mut self,
        target: (u64, u64),
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.stop_agent(target.0, Some(target.1), cx);
        let session = self.coding_agents.session().unwrap();
        assert!(session.state == State::Working);
        self.stop_agent(session.id, Some(target.1 + 1), cx);
        assert!(self.coding_agents.session().unwrap().state == State::Working);
        self.decide_agent(target, Answer::Decline, w, cx);
    }

    pub(in crate::app) fn test_question_error(
        &mut self,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let session = self.coding_agents.current().unwrap();
        let d = session.pending.first_mut().unwrap();
        d.question = true;
        d.title = "Select the review target".into();
        d.detail.push_str("\nChoose local or remote.");
        d.choices = vec!["local".into(), "remote".into()];
        session
            .answer
            .update(cx, |v, cx| v.set_value("lcoal", w, cx));
        session.focus(w, cx);
        self.agent_submit(w, cx);
    }

    pub(in crate::app) fn test_permission_offset(&self) -> Pixels {
        self.coding_agents
            .session()
            .unwrap()
            .decision_scroll
            .offset()
            .y
    }

    pub(in crate::app) fn test_agent_question(&self, cx: &App) -> Option<String> {
        let session = self.coding_agents.session()?;
        session.pending.first().filter(|d| d.question)?;
        Some(session.answer.read(cx).value().to_string())
    }

    pub(in crate::app) fn test_agent_bookmarks(&self) -> usize {
        self.coding_agents.library.recent().len()
    }

    pub(in crate::app) fn test_agent_draft(&self, cx: &App) -> Option<String> {
        self.coding_agents
            .session()
            .map(|s| s.input.read(cx).value().to_string())
    }

    pub(in crate::app) fn test_terminal_history(&mut self, cx: &mut Context<'_, Self>) {
        let session = self.coding_agents.current().unwrap();
        let parser = session.terminal.as_mut().unwrap();
        for row in 1..=80 {
            parser.process(format!("\r\n{row:02}  iiiiii  WWWWWW  test case").as_bytes());
        }
        cx.notify();
    }

    pub(in crate::app) fn test_agent_output(&self) -> Option<String> {
        let session = self.coding_agents.session()?;
        if let Some(parser) = &session.terminal {
            return Some(parser.screen().contents());
        }
        session.log.latest().map(str::to_owned)
    }
}
