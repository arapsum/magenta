//! The `magenta` desktop executable and application composition root.
//!
//! Startup initializes diagnostics, assets, GPUI Kit, settings, and themes;
//! constructs provider, persistence, and workspace adapters; and injects their
//! ports into the application workflows and UI. Window and process setup live
//! here, while interaction and layout belong to `magenta-ui`.

mod backends;
mod diagnostics;

use std::{borrow::Cow, cell::Cell, path::PathBuf, process::ExitCode, rc::Rc, sync::Arc};

use gpui_kit::component::{Root, WindowExt as _};
use gpui_kit::{
    App, AppContext, Application, AssetSource, Bounds, Result as GpuiResult, SharedString,
    WindowBounds, WindowHandle, WindowOptions, px, size,
};
#[cfg(target_os = "linux")]
use gpui_kit::{WindowBackgroundAppearance, WindowDecorations};
use magenta_application::{
    ConversationHistory, ProjectCatalog, RegenerateMessage, RunWorkspaceAgent, SendMessage,
};
use magenta_core::{
    ConversationStore, RepositoryAccess, SettingsStore, WorkspaceAccess, WorkspaceSessionAccess,
};
use magenta_workspace::{
    AgentFsWorkspace, BubblewrapCommandRunner, LocalRepository, LocalWorkspace,
};

use magenta_ui::{
    BubblewrapCapability, MagentaError, MainServices, MainView, Result, WorkRuntimeReadiness,
    notification_for_error,
};

struct MagentaAssets;

impl AssetSource for MagentaAssets {
    fn load(&self, path: &str) -> GpuiResult<Option<Cow<'static, [u8]>>> {
        if let Some(icon) = magenta_ui::UiIcons.load(path)? {
            return Ok(Some(icon));
        }
        let asset = match path {
            "icons/magenta.svg" => Some(include_bytes!("../assets/icons/magenta.svg").as_slice()),
            "icons/conversation-pin.svg" => {
                Some(include_bytes!("../assets/icons/conversation-pin.svg").as_slice())
            }
            "icons/conversation-rename.svg" => {
                Some(include_bytes!("../assets/icons/conversation-rename.svg").as_slice())
            }
            "icons/conversation-delete.svg" => {
                Some(include_bytes!("../assets/icons/conversation-delete.svg").as_slice())
            }
            "icons/generation-stop.svg" => {
                Some(include_bytes!("../assets/icons/generation-stop.svg").as_slice())
            }
            "icons/code.svg" => Some(include_bytes!("../assets/icons/code.svg").as_slice()),
            "icons/surface-glow.svg" => {
                Some(include_bytes!("../assets/icons/surface-glow.svg").as_slice())
            }
            "icons/language-java.svg" => {
                Some(include_bytes!("../assets/icons/language-java.svg").as_slice())
            }
            "icons/language-csharp.svg" => {
                Some(include_bytes!("../assets/icons/language-csharp.svg").as_slice())
            }
            "icons/language-bash.svg" => {
                Some(include_bytes!("../assets/icons/language-bash.svg").as_slice())
            }
            "icons/language-rust.svg" => {
                Some(include_bytes!("../assets/icons/language-rust.svg").as_slice())
            }
            "icons/language-javascript.svg" => {
                Some(include_bytes!("../assets/icons/language-javascript.svg").as_slice())
            }
            "icons/language-kotlin.svg" => {
                Some(include_bytes!("../assets/icons/language-kotlin.svg").as_slice())
            }
            "icons/language-c.svg" => {
                Some(include_bytes!("../assets/icons/language-c.svg").as_slice())
            }
            "icons/language-cpp.svg" => {
                Some(include_bytes!("../assets/icons/language-cpp.svg").as_slice())
            }
            "icons/language-zig.svg" => {
                Some(include_bytes!("../assets/icons/language-zig.svg").as_slice())
            }
            "icons/language-json.svg" => {
                Some(include_bytes!("../assets/icons/language-json.svg").as_slice())
            }
            "icons/language-python.svg" => {
                Some(include_bytes!("../assets/icons/language-python.svg").as_slice())
            }
            "icons/agent-terminal.svg" => {
                Some(include_bytes!("../assets/icons/agent-terminal.svg").as_slice())
            }
            "icons/agent-list-check.svg" => {
                Some(include_bytes!("../assets/icons/agent-list-check.svg").as_slice())
            }
            "icons/agent-file-search.svg" => {
                Some(include_bytes!("../assets/icons/agent-file-search.svg").as_slice())
            }
            "icons/agent-file-plus.svg" => {
                Some(include_bytes!("../assets/icons/agent-file-plus.svg").as_slice())
            }
            "icons/agent-file-diff.svg" => {
                Some(include_bytes!("../assets/icons/agent-file-diff.svg").as_slice())
            }
            "icons/agent-shield-check.svg" => {
                Some(include_bytes!("../assets/icons/agent-shield-check.svg").as_slice())
            }
            "icons/agent-wrench.svg" => {
                Some(include_bytes!("../assets/icons/agent-wrench.svg").as_slice())
            }
            "icons/claude.svg" => {
                Some(include_bytes!("../../../assets/icons/claude.svg").as_slice())
            }
            "icons/anthropic.svg" => {
                Some(include_bytes!("../../../assets/icons/anthropic.svg").as_slice())
            }
            "icons/antigravity.svg" => {
                Some(include_bytes!("../../../assets/icons/antigravity.svg").as_slice())
            }
            "icons/deepseek.svg" => {
                Some(include_bytes!("../../../assets/icons/deepseek.svg").as_slice())
            }
            "icons/kimi.svg" => Some(include_bytes!("../../../assets/icons/kimi.svg").as_slice()),
            "icons/openai.svg" => Some(include_bytes!("../assets/icons/openai.svg").as_slice()),
            "icons/opencode.svg" => {
                Some(include_bytes!("../../../assets/icons/opencode.svg").as_slice())
            }
            "icons/qwen.svg" => Some(include_bytes!("../../../assets/icons/qwen.svg").as_slice()),
            _ => None,
        };

        asset.map_or_else(
            || gpui_kit::assets::Assets.load(path),
            |asset| Ok(Some(Cow::Borrowed(asset))),
        )
    }

    fn list(&self, path: &str) -> GpuiResult<Vec<SharedString>> {
        let mut assets = gpui_kit::assets::Assets.list(path)?;
        assets.extend(magenta_ui::UiIcons.list(path)?);
        if path.is_empty() || path == "icons" {
            assets.extend([
                "icons/magenta.svg".into(),
                "icons/conversation-pin.svg".into(),
                "icons/conversation-rename.svg".into(),
                "icons/conversation-delete.svg".into(),
                "icons/generation-stop.svg".into(),
                "icons/code.svg".into(),
                "icons/surface-glow.svg".into(),
                "icons/language-java.svg".into(),
                "icons/language-csharp.svg".into(),
                "icons/language-bash.svg".into(),
                "icons/language-rust.svg".into(),
                "icons/language-javascript.svg".into(),
                "icons/language-kotlin.svg".into(),
                "icons/language-c.svg".into(),
                "icons/language-cpp.svg".into(),
                "icons/language-zig.svg".into(),
                "icons/language-json.svg".into(),
                "icons/language-python.svg".into(),
                "icons/agent-terminal.svg".into(),
                "icons/agent-list-check.svg".into(),
                "icons/agent-file-search.svg".into(),
                "icons/agent-file-plus.svg".into(),
                "icons/agent-file-diff.svg".into(),
                "icons/agent-shield-check.svg".into(),
                "icons/agent-wrench.svg".into(),
                "icons/claude.svg".into(),
                "icons/anthropic.svg".into(),
                "icons/antigravity.svg".into(),
                "icons/deepseek.svg".into(),
                "icons/kimi.svg".into(),
                "icons/openai.svg".into(),
                "icons/opencode.svg".into(),
                "icons/qwen.svg".into(),
            ]);
        }
        Ok(assets)
    }
}

fn main() -> ExitCode {
    let (diagnostics_guard, diagnostics_error) = initialize_diagnostics();
    diagnostics::install_panic_hook();

    let launch_failed = Rc::new(Cell::new(false));
    run_application(diagnostics_error, Rc::clone(&launch_failed));

    drop(diagnostics_guard);
    exit_code(launch_failed.get())
}

fn initialize_diagnostics() -> (Option<diagnostics::DiagnosticsGuard>, Option<MagentaError>) {
    match diagnostics::init() {
        Ok(guard) => (Some(guard), None),
        Err(error) => {
            eprintln!("Magenta could not create its local diagnostics file; using stderr.");
            diagnostics::init_stderr();
            tracing::warn!(
                error = ?error,
                code = error.presentation().code,
                operation = "diagnostics.initialize",
                "local diagnostics unavailable"
            );
            (None, Some(error))
        }
    }
}

fn run_application(diagnostics_error: Option<MagentaError>, launch_failed: Rc<Cell<bool>>) {
    let app: Application = gpui_kit::application().with_assets(MagentaAssets);

    app.run(move |cx: &mut App| {
        initialize_application(cx);

        let startup_warnings = collect_startup_warnings(diagnostics_error, cx);
        launch_main_window(startup_warnings, &launch_failed, cx);
    });
}

fn initialize_application(cx: &mut App) {
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        os = std::env::consts::OS,
        architecture = std::env::consts::ARCH,
        operation = "application.start",
        "starting Magenta"
    );
    cx.set_app_identity("magenta-1", "Magenta");

    gpui_kit::init(cx);
    magenta_ui::init_settings(cx);
}

fn collect_startup_warnings(
    diagnostics_error: Option<MagentaError>,
    cx: &mut App,
) -> Vec<MagentaError> {
    diagnostics_error
        .into_iter()
        .chain(theme_startup_warning(cx))
        .collect()
}

fn theme_startup_warning(cx: &mut App) -> Option<MagentaError> {
    let error = magenta_ui::theme::init(cx).into_error()?;
    tracing::warn!(
        error = ?error,
        code = error.presentation().code,
        operation = "theme.initialize",
        "using the default dark theme"
    );
    Some(error)
}

fn launch_main_window(
    startup_warnings: Vec<MagentaError>,
    launch_failed: &Cell<bool>,
    cx: &mut App,
) {
    match open_main_window(cx) {
        Ok(window_handle) => {
            present_startup_warnings(window_handle, startup_warnings, cx);
            tracing::info!(operation = "window.open", "main window opened");
        }
        Err(error) => {
            tracing::error!(
                error = ?error,
                code = error.presentation().code,
                operation = "window.open",
                "main window creation failed"
            );
            launch_failed.set(true);
            cx.quit();
        }
    }
}

const fn exit_code(launch_failed: bool) -> ExitCode {
    if launch_failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn app_directory(base: Option<PathBuf>, message: &'static str) -> Result<PathBuf> {
    base.map(|root| root.join("magenta"))
        .ok_or_else(|| MagentaError::StorageInitialize {
            source: magenta_core::StorageError::new(
                magenta_core::StorageErrorKind::Unavailable,
                std::io::Error::other(message),
            ),
        })
}

fn open_main_window(cx: &mut App) -> Result<WindowHandle<Root>> {
    let window_options = main_window_options(cx);

    let config_dir = app_directory(dirs::config_dir(), "configuration directory unavailable")?;
    let settings = magenta_storage::TomlSettingsStore::new(config_dir.join("settings.toml"));
    let backend = settings.startup_backend();
    let settings_store: Arc<dyn SettingsStore> = Arc::new(settings);
    magenta_ui::set_active_backend(backend, cx);
    let backends::Ports {
        chat: chat_provider,
        agent: agent_provider,
        auth: authenticator,
        commands: command_catalog,
        models: model_catalog,
    } = backends::Ports::new(backend);

    let data_dir = app_directory(dirs::data_local_dir(), "local data directory unavailable")?;
    magenta_ui::set_diagnostic_locations(data_dir.clone(), diagnostics::log_directory().ok(), cx);
    let app_store = Arc::new(magenta_storage::TursoAppStore::new(
        data_dir.join("magenta.db"),
    ));

    let store: Arc<dyn ConversationStore> = app_store.clone();
    let project_store: Arc<dyn magenta_core::ProjectStore> = app_store.clone();

    let agent_data = Arc::new(magenta_storage::TursoAgentDatabase::new(
        data_dir.join("projects"),
    ));

    let memory_store: Arc<dyn magenta_core::AgentMemoryStore> = agent_data.clone();
    let code_index: Arc<dyn magenta_core::CodeIndex> = agent_data.clone();
    let session_store: Arc<dyn magenta_core::AgentSessionStore> = agent_data.clone();
    let content_cache: Arc<dyn magenta_core::AgentContentCache> = agent_data.clone();

    let embeddings: Arc<dyn magenta_core::EmbeddingProvider> = Arc::new(
        magenta_storage::LocalEmbeddingProvider::new(data_dir.join("models")),
    );

    let code_indexer: Arc<dyn magenta_core::CodeIndexMaintainer> = Arc::new(
        magenta_workspace::WorkspaceCodeIndexer::new(code_index.clone(), embeddings.clone()),
    );

    let send_message = SendMessage::new(Arc::clone(&chat_provider), Arc::clone(&store))
        .with_command_catalog(Arc::clone(&command_catalog));
    let regenerate_message = RegenerateMessage::new(Arc::clone(&chat_provider), Arc::clone(&store))
        .with_command_catalog(Arc::clone(&command_catalog));

    let local_workspace = Arc::new(LocalWorkspace);

    let reviewed_workspace = Arc::new(AgentFsWorkspace::new(data_dir.join("agentfs")).map_err(
        |error| MagentaError::StorageInitialize {
            source: magenta_core::StorageError::new(
                magenta_core::StorageErrorKind::Unavailable,
                error,
            ),
        },
    )?);

    let workspace: Arc<dyn WorkspaceAccess> = reviewed_workspace.clone();
    let workspace_sessions: Arc<dyn WorkspaceSessionAccess> = reviewed_workspace;
    let workspace_browser: Arc<dyn magenta_core::WorkspaceBrowser> = local_workspace;
    let repository: Arc<dyn RepositoryAccess> = Arc::new(LocalRepository);

    let bubblewrap = probe_bubblewrap();

    // Commands stay disabled until the AgentFS FUSE mount can be bound into
    // bubblewrap; otherwise a command could bypass the reviewed overlay.
    let command_runner = None;

    let projects = ProjectCatalog::new(project_store, workspace_browser)
        .with_organization(app_store.clone())
        .with_landmarks(app_store);

    let agent = RunWorkspaceAgent::new(
        agent_provider,
        Arc::clone(&store),
        workspace,
        command_runner,
    )
    .with_repository(Arc::clone(&repository))
    .with_project_catalog(projects.clone())
    .with_command_catalog(Arc::clone(&command_catalog))
    .with_agent_context(memory_store, code_index, embeddings, content_cache)
    .with_code_indexer(code_indexer)
    .with_workspace_sessions(workspace_sessions, session_store);

    let history = ConversationHistory::new(store);
    cx.open_window(window_options, move |window, cx| {
        let main_view = cx.new(|cx| {
            MainView::new(
                send_message,
                regenerate_message,
                history,
                MainServices {
                    authenticator: Arc::clone(&authenticator),
                    model_catalog: Arc::clone(&model_catalog),
                    command_catalog: Arc::clone(&command_catalog),
                    settings_store: Arc::clone(&settings_store),
                    instruction_store: Some(agent_data.clone()),
                    note_store: Arc::new(magenta_storage::JsonNoteStore::new(
                        data_dir.join("notes.json"),
                    )),
                    saved_search_store: Arc::new(magenta_storage::JsonSavedSearchStore::new(
                        data_dir.join("saved-searches.json"),
                    )),
                    prompt_store: Arc::new(magenta_storage::JsonPromptStore::new(
                        data_dir.join("prompts.json"),
                    )),
                    agent: Some(agent),
                    projects: Some(projects),
                    repository: Some(repository),
                    work_runtime: WorkRuntimeReadiness::new(bubblewrap),
                },
                window,
                cx,
            )
        });
        cx.new(|cx| Root::new(main_view, window, cx))
    })
    .map_err(|source| MagentaError::WindowOpen { source })
}

fn probe_bubblewrap() -> BubblewrapCapability {
    match BubblewrapCommandRunner::new() {
        Ok(_) => BubblewrapCapability::Available,
        Err(error) => {
            tracing::info!(
                error = ?error,
                operation = "bubblewrap.probe",
                "Bubblewrap command isolation is unavailable"
            );
            BubblewrapCapability::Unavailable
        }
    }
}

fn main_window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(1180.), px(760.)), cx);
    let mut window_options = gpui_kit::component::TitleBar::window_options();
    window_options.window_bounds = Some(WindowBounds::Windowed(bounds));
    window_options.app_id = Some("magenta-1".into());
    configure_titlebar(&mut window_options);
    #[cfg(target_os = "linux")]
    configure_linux_window(&mut window_options);
    window_options
}

fn configure_titlebar(window_options: &mut WindowOptions) {
    if let Some(titlebar) = window_options.titlebar.as_mut() {
        titlebar.title = Some("Magenta".into());
    } else {
        tracing::warn!(
            operation = "window.configure",
            "GPUI did not provide titlebar options; using platform defaults"
        );
    }
}

#[cfg(target_os = "linux")]
const fn configure_linux_window(window_options: &mut WindowOptions) {
    window_options.window_decorations = Some(WindowDecorations::Client);
    window_options.window_background = WindowBackgroundAppearance::Transparent;
}

fn present_startup_warnings(
    window_handle: WindowHandle<Root>,
    warnings: Vec<MagentaError>,
    cx: &mut App,
) {
    if warnings.is_empty() {
        return;
    }

    // Notifications read Root plugins, so update the window without leasing Root.
    if let Err(error) =
        gpui_kit::AnyWindowHandle::from(window_handle).update(cx, move |_, window, cx| {
            for warning in &warnings {
                window.push_notification(notification_for_error(warning), cx);
            }
        })
    {
        tracing::error!(
            error = ?error,
            operation = "startup-warning.present",
            "could not present startup warnings"
        );
    }
}
