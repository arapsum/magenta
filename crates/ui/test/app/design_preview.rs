//! Opt-in renders of the real application with isolated, in-memory fixtures.
//! Run with `cargo test -p magenta-ui previews -- --ignored --test-threads=1`.
mod activity;
mod branches;
mod code_search;
mod coding_agents;
mod commits;
mod comparison;
mod configuration;
mod direction;
mod feedback;
mod history_tools;
mod journeys;
mod notes;
mod panels;
mod picker;
mod project_tasks;
mod projects;
mod quotes;
mod reading;
mod search;
mod settings;
mod sharing;
mod spaces;
mod workbench;
mod worktrees;

use super::*;
use crate::components::prompt_input::AgentCapability;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AssetSource, HeadlessAppContext, SharedString};
use std::{borrow::Cow, path::PathBuf};

struct PreviewAssets;

impl AssetSource for PreviewAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        for folder in ["../desktop/assets", "../../assets"] {
            if let Ok(bytes) = std::fs::read(root.join(folder).join(path)) {
                return Ok(Some(Cow::Owned(bytes)));
            }
        }
        crate::UiIcons.load(path)?.map_or_else(
            || gpui_kit::assets::Assets.load(path),
            |icon| Ok(Some(icon)),
        )
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut assets = gpui_kit::assets::Assets.list(path)?;
        assets.extend(crate::UiIcons.list(path)?);
        Ok(assets)
    }
}

fn preview(
    appearance: AppearanceMode,
    viewport: (f32, f32),
    setup: bool,
) -> (HeadlessAppContext, WindowHandle<Root>, Entity<MainView>) {
    preview_with(appearance, viewport, setup, |_| {})
}

fn preview_with(
    appearance: AppearanceMode,
    viewport: (f32, f32),
    setup: bool,
    prepare: impl FnOnce(&Arc<TestPorts>),
) -> (HeadlessAppContext, WindowHandle<Root>, Entity<MainView>) {
    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(PreviewAssets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::init(cx);
        crate::settings::init(cx);
    });
    let ports = Arc::new(TestPorts::default());
    panels::populate(&ports);
    history_activity::seed_history(&ports);
    reading::populate(&ports);
    sharing::populate(&ports);
    search::populate(&ports);
    {
        let mut settings = ports.settings.lock();
        settings.appearance = appearance;
        settings.onboarding.set_setup_acknowledged(!setup);
    }
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: Some("Alex Morgan".to_owned()),
        email: Some("alex@example.com".to_owned()),
        plan: Some("plus".to_owned()),
    });
    ports.models.lock().push(ModelDescriptor {
        display_name: "GPT-6.1-Terra".to_owned(),
        ..model("gpt-6.1-terra")
    });
    let now = chrono::Utc::now().timestamp_millis();
    for (index, title) in [
        "A calmer way to work",
        "Notes on a new direction",
        "The shape of a good idea",
        "Understanding async Rust",
        "A plan for the week",
    ]
    .into_iter()
    .enumerate()
    {
        let mut item = summary(index as u64 + 1, title);
        item.updated_at = Timestamp(now - i64::try_from(index).unwrap() * 3_600_000);
        item.created_at = item.updated_at;
        item.pinned = index < 2;
        ports.summaries.lock().push(item);
    }
    ports.streams.lock().push_back(Box::pin(futures_util::stream::iter([
        Ok(GenerationEvent::TextDelta(
            "Try a title that names the action and the result.\n\n**Keep the send button in place while typing**\n\nIt tells a reviewer where to look. In the description, explain what changed and how to check it.\n\n1. Start a new chat.\n2. Type a short message.\n3. Check that the model picker and send button stay put.".into(),
        )),
        Ok(GenerationEvent::Completed(GenerationOutcome::new(FinishReason::Stop, None))),
    ])));
    prepare(&ports);
    let slot = Rc::new(RefCell::new(None));
    let view_slot = slot.clone();
    let handle = cx
        .open_window(size(px(viewport.0), px(viewport.1)), move |window, cx| {
            let project_catalog = ProjectCatalog::new(ports.clone(), ports.clone());
            let view = cx.new(|cx| {
                MainView::new(
                    SendMessage::new(ports.clone(), ports.clone()),
                    RegenerateMessage::new(ports.clone(), ports.clone()),
                    ConversationHistory::new(ports.clone()),
                    MainServices {
                        authenticator: ports.clone(),
                        model_catalog: ports.clone(),
                        command_catalog: Arc::new(StaticCommandCatalog::default()),
                        settings_store: ports.clone(),
                        instruction_store: None,
                        saved_search_store: ports.clone(),
                        prompt_store: ports.clone(),
                        note_store: ports.clone(),
                        task_store: ports.clone(),
                        agent: None,
                        projects: Some(project_catalog),
                        repository: Some(ports),
                        work_runtime: WorkRuntimeReadiness::new(BubblewrapCapability::Unavailable),
                    },
                    window,
                    cx,
                )
            });
            view_slot.replace(Some(view.clone()));
            cx.new(|cx| Root::new(view, window, cx))
        })
        .expect("open the preview window");
    cx.run_until_parked();
    let view = slot.borrow().clone().unwrap();
    cx.update_window(handle.into(), |_, _, cx| {
        view.update(cx, |main, cx| {
            main.tab.composer.update(cx, |composer, cx| {
                composer.set_agent_capability(AgentCapability::Files, cx);
            });
        });
    })
    .unwrap();
    (cx, handle, view)
}

fn save(cx: &mut HeadlessAppContext, handle: WindowHandle<Root>, name: &str) {
    let destination = std::env::var_os("MAGENTA_PREVIEW_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/design-preview"),
        PathBuf::from,
    );
    std::fs::create_dir_all(&destination).unwrap();
    // Flush layout and asynchronous SVG rasterization before reading GPU pixels.
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
            .unwrap();
    }
    // Settle one-shot transitions in virtual time, without sleeping on the GPU.
    cx.advance_clock(std::time::Duration::from_millis(250));
    cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
        .unwrap();
    let path = destination.join(format!("{name}.png"));
    cx.capture_screenshot(handle.into())
        .unwrap()
        .save(&path)
        .unwrap();
    eprintln!("Rendered {}", path.display());
}

fn populate_conversation(cx: &mut HeadlessAppContext, view: &Entity<MainView>) {
    load_turns(
        cx,
        view,
        &[
            (
                MessageRole::User,
                "How can we make this workspace feel more focused?",
            ),
            (
                MessageRole::Assistant,
                "Start with a clear reading column, then let the controls recede until they’re needed.\n\n### A calmer starting point\n\n1. **Give the content room.** Keep a consistent measure and a little more space between ideas.\n2. **Create a quiet hierarchy.** Use surface depth for structure and reserve magenta for the moments that matter.\n3. **Keep the next step close.** A simple composer makes it easy to keep thinking.\n\n```rust\nfn next_step(idea: &str) -> String {\n    format!(\"Let’s explore {idea}\")\n}\n```\n\nThe details should help you stay with the thought.",
            ),
        ],
    );
}

fn load_turns(cx: &mut HeadlessAppContext, view: &Entity<MainView>, turns: &[(MessageRole, &str)]) {
    load_titled_turns(cx, view, "A calmer way to work", turns);
}

fn load_titled_turns(
    cx: &mut HeadlessAppContext,
    view: &Entity<MainView>,
    title: &str,
    turns: &[(MessageRole, &str)],
) {
    let generation = GenerationConfig::new(
        ProviderId::new("openai"),
        ModelId::new("gpt-6.1-terra"),
        EffortLevel::Medium,
    );
    let messages = turns
        .iter()
        .copied()
        .enumerate()
        .map(|(index, (role, content))| Message {
            id: MessageId(index as u64 + 1),
            conversation_id: ConversationId(1),
            role,
            command_id: None,
            content: content.to_owned(),
            status: MessageStatus::Complete,
            attachments: Vec::new(),
            generation_outcome: None,
            failure: None,
            assistant_trace: AssistantTrace::default(),
        })
        .map(|message| StoredMessage {
            sequence: MessageSequence(message.id.0.cast_signed()),
            generation: generation.clone(),
            created_at: Timestamp(chrono::Utc::now().timestamp_millis()),
            omitted_context_messages: 0,
            message,
        })
        .collect();
    view.update(cx, |main, cx| {
        main.tab.id = Some(ConversationId(1));
        main.sidebar.update(cx, |sidebar, cx| {
            sidebar.set_active(main.tab.id, cx);
        });
        main.tab.conversation.update(cx, |conversation, cx| {
            conversation.load_page(
                ConversationPage {
                    conversation: Conversation {
                        id: ConversationId(1),
                        title: title.to_owned(),
                        generation,
                        mode: ConversationMode::Chat,
                        workspace_root: None,
                    },
                    page: MessagePage {
                        messages,
                        ..page(1).page
                    },
                },
                cx,
            );
        });
        cx.notify();
    });
}

fn preview_temporary(appearance: AppearanceMode, name: &str) {
    let (mut cx, handle, view) = preview(appearance, (1440., 900.), false);
    populate_conversation(&mut cx, &view);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |main, cx| main.open_temporary(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let mut input = gpui_kit::Keystroke::parse_with_os("h", cx.platform_info().os).unwrap();
        input.key_char = Some("How would you title a pull request about the new composer?".into());
        assert!(window.dispatch_keystroke(input, cx));
        view.update(cx, |main, cx| {
            main.on_temporary_action(super::super::temporary::TemporaryAction::Send, window, cx);
        });
    })
    .unwrap();
    save(&mut cx, handle, &format!("{name}-temporary"));
}

#[test]
#[ignore = "Exports PNG previews using the native text system and a GPU renderer"]
fn export_design_previews() {
    for (appearance, name) in [
        (AppearanceMode::Dark, "dark"),
        (AppearanceMode::Light, "light"),
    ] {
        let (mut cx, handle, view) = preview(appearance.clone(), (1180., 800.), false);
        save(&mut cx, handle, &format!("{name}-new-chat"));
        for root in [Some(PathBuf::from("/workspace/magenta")), None] {
            let attached = root.is_some();
            cx.update_window(handle.into(), |_, window, cx| {
                view.update(cx, |main, cx| main.change_project(root, window, cx));
            })
            .unwrap();
            cx.run_until_parked();
            view.read_with(&cx, |main, cx| {
                let root = main.tab.composer.read(cx).workspace_root();
                assert_eq!(root.is_some(), attached);
                assert_eq!(main.sidebar.read(cx).active_project(), root);
            });
            if attached {
                save(&mut cx, handle, &format!("{name}-new-project"));
            }
        }
        populate_conversation(&mut cx, &view);
        save(&mut cx, handle, &format!("{name}-conversation"));
        // The single fixture model offers Medium and High. A comparison
        // should start with different efforts and remain ready for review.
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                main.open_comparison(
                    "What does the #[repr(C)] attribute do in Rust?".into(),
                    window,
                    cx,
                );
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-compare-efforts"));
        preview_temporary(appearance, name);
    }
    let (mut cx, handle, _) = preview(AppearanceMode::Dark, (680., 640.), true);
    save(&mut cx, handle, "dark-compact-setup");

    let (mut cx, handle, view) = preview(AppearanceMode::Dark, (1440., 900.), false);
    populate_conversation(&mut cx, &view);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |main, cx| {
            main.tab.workbench_open = true;
            let project = Project {
                name: "Magenta".to_owned(),
                root: PathBuf::from("/workspace/magenta"),
                added_at: Timestamp(0),
                last_opened_at: Timestamp(0),
            };
            main.set_project(Some(project), window, cx);
            main.tab.workbench.as_ref().unwrap().update(cx, |workbench, cx| {
                workbench.show_change(AgentWorkspaceChange {
                    call_id: "preview".to_owned(),
                    path: "src/workspace.rs".to_owned(),
                    kind: WorkspaceChangeKind::Modify,
                    content: "use std::path::PathBuf;\n\n/// A place to turn ideas into something useful.\npub struct Workspace {\n    name: String,\n    root: PathBuf,\n}\n\nimpl Workspace {\n    pub fn new(name: String, root: PathBuf) -> Self {\n        Self { name, root }\n    }\n\n    pub fn display_name(&self) -> &str {\n        &self.name\n    }\n}\n".to_owned(),
                    diff: String::new(),
                    state: WorkspaceChangeState::Committed,
                    error: None,
                }, window, cx);
            });
            cx.notify();
        });
    }).unwrap();
    save(&mut cx, handle, "dark-workbench");
}

#[test]
#[ignore = "Exports the desktop search panel through the native renderer"]
fn export_search_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark", (1180., 800.)),
        (AppearanceMode::Light, "light", (1180., 800.)),
        (AppearanceMode::Dark, "compact", (344., 456.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                main.on_finder_action(&super::super::finder::FinderAction::Actions, window, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-actions"));
    }
}
