use super::*;
use crate::app::{AccountAction, AccountState, setup::SetupPrimaryAction};

fn saved_account() -> Arc<TestPorts> {
    let ports = Arc::new(TestPorts::default());
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: Some("test@example.com".to_owned()),
        plan: None,
    });
    ports.models.lock().push(model("gpt-test"));
    ports
}

fn click_primary(visual: &mut gpui_kit::VisualTestContext) {
    visual.run_until_parked();
    let button = visual.debug_bounds("setup-primary-action").unwrap();
    visual.simulate_click(button.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn unlocking_the_keyring_restores_models_without_a_browser(cx: &mut TestAppContext) {
    let ports = saved_account();
    ports.keyring_locked.store(true, Ordering::SeqCst);
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    view.read_with(cx, |main, cx| {
        let setup = main.setup_readiness(cx);
        assert!(!setup.chat_ready);
        assert_eq!(
            setup.primary_action,
            SetupPrimaryAction::Account(AccountAction::RetryKeyring)
        );
        assert!(setup.account.detail.contains("MAG-ACCOUNT-KEYRING"));
        assert!(!setup.account.detail.contains("private diagnostic"));
    });

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    ports.keyring_locked.store(false, Ordering::SeqCst);
    click_primary(&mut visual);
    view.read_with(cx, |main, cx| {
        assert!(main.setup_readiness(cx).chat_ready);
        assert_eq!(main.account_state.action(), Some(AccountAction::Disconnect));
    });
    assert_eq!(ports.login_requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn failed_disconnect_clears_models_and_retries_only_the_delete(cx: &mut TestAppContext) {
    let ports = saved_account();
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    ports.keyring_locked.store(true, Ordering::SeqCst);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.run_account_action(AccountAction::Disconnect, window, cx);
                assert!(matches!(main.account_state, AccountState::Disconnecting));
                assert_eq!(main.models, Vec::<ModelDescriptor>::new());
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert!(ports.account.lock().is_some());
    view.read_with(cx, |main, cx| {
        let setup = main.setup_readiness(cx);
        assert!(!setup.chat_ready);
        assert_eq!(
            setup.primary_action,
            SetupPrimaryAction::Account(AccountAction::RetryDisconnect)
        );
        assert!(setup.account.detail.contains("MAG-ACCOUNT-DISCONNECT"));
        assert!(!setup.account.detail.contains("private diagnostic"));
    });
    ports.keyring_locked.store(false, Ordering::SeqCst);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.run_account_action(AccountAction::Connect, window, cx);
                main.run_account_action(AccountAction::RetryKeyring, window, cx);
            });
        })
        .unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    click_primary(&mut visual);
    assert!(ports.account.lock().is_none());
    assert_eq!(ports.login_requests.load(Ordering::SeqCst), 0);
    view.read_with(cx, |main, _| {
        assert!(matches!(main.account_state, AccountState::SignedOut));
    });
}

#[gpui_kit::test]
fn rejected_model_credentials_offer_sign_in_instead_of_repeating_the_request(
    cx: &mut TestAppContext,
) {
    let ports = saved_account();
    ports.model_auth_expired.store(true, Ordering::SeqCst);
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    view.read_with(cx, |main, cx| {
        let setup = main.setup_readiness(cx);
        assert_eq!(
            setup.primary_action,
            SetupPrimaryAction::Account(AccountAction::Connect)
        );
        assert!(setup.account.detail.contains("MAG-ACCOUNT-AUTH"));
        assert_eq!(main.models, Vec::<ModelDescriptor>::new());
    });
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    click_primary(&mut visual);
    assert_eq!(ports.login_requests.load(Ordering::SeqCst), 1);
}

fn local_profile(cx: &TestAppContext) -> Arc<TestPorts> {
    cx.update(|cx| crate::settings::set_active_backend(ChatBackend::Ollama, cx));
    let ports = saved_account();
    let provider = ProviderId::new("ollama");
    ports.account.lock().as_mut().unwrap().provider = provider.clone();
    ports.models.lock()[0] = ModelDescriptor {
        provider,
        default_effort: EffortLevel::None,
        supported_efforts: vec![EffortLevel::None],
        ..model("fixture:latest")
    };
    ports.settings.lock().chat_backend = ChatBackend::Ollama;
    ports
}

#[gpui_kit::test]
fn local_catalog_failure_clears_choices_and_never_offers_cloud_login(cx: &mut TestAppContext) {
    let ports = local_profile(cx);
    let (window, view) = setup_with_projects(cx, ports.clone());
    cx.run_until_parked();
    view.read_with(cx, |main, cx| {
        let setup = main.setup_readiness(cx);
        assert!(setup.chat_ready);
        assert!(setup.account.title.contains("Local"));
        assert!(!main.tab.composer.read(cx).agent_capability().available());
        assert_eq!(
            main.account_state.action(),
            Some(AccountAction::ReloadModels)
        );
    });
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("chat-destination").is_some());
    ports.fail_models.store(true, Ordering::SeqCst);
    window
        .update(&mut visual, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.run_account_action(AccountAction::ReloadModels, window, cx);
            });
        })
        .unwrap();
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.models, vec![]);
        let setup = main.setup_readiness(cx);
        assert!(!setup.chat_ready);
        assert!(setup.models.detail.contains("OLLAMA_NO_CLOUD"));
        assert_eq!(setup.primary_action, SetupPrimaryAction::ReloadModels);
    });
    assert_eq!(ports.login_requests.load(Ordering::SeqCst), 0);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn local_session_opens_cloud_history_without_replaying_or_retargeting_it(cx: &mut TestAppContext) {
    let ports = local_profile(cx);
    let mut cloud = page(7);
    cloud.page.messages = vec![
        super::reuse_prompt::stored_message(&cloud, 1, MessageRole::User, "Private question"),
        super::reuse_prompt::stored_message(&cloud, 2, MessageRole::Assistant, "Private answer"),
    ];
    let (window, view) = super::reuse_prompt::load_page(cx, ports.clone(), cloud);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                assert_eq!(main.tab.id, Some(ConversationId(7)));
                assert!(!main.can_write(cx));
                assert_eq!(
                    main.tab.composer.read(cx).blocking_error().unwrap().code,
                    "MAG-PROVIDER-MISMATCH"
                );
                main.regenerate(MessageId(2), window, cx);
                main.retry_response(MessageId(2), None, window, cx);
                assert_eq!(main.operation, Operation::Idle);
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn a_removed_local_model_cannot_replace_a_saved_answer(cx: &mut TestAppContext) {
    check_invalid_replay(cx, &local_profile(cx), "removed:latest", EffortLevel::None);
}

#[gpui_kit::test]
fn default_only_catalog_rejects_a_stale_saved_effort(cx: &mut TestAppContext) {
    let ports = local_profile(cx);
    ports.models.lock()[0].supported_efforts.clear();
    check_invalid_replay(cx, &ports, "fixture:latest", EffortLevel::High);
}

fn check_invalid_replay(
    cx: &mut TestAppContext,
    ports: &Arc<TestPorts>,
    model: &str,
    effort: EffortLevel,
) {
    let mut history = page(9);
    history.conversation.generation =
        GenerationConfig::new(ProviderId::new("ollama"), ModelId::new(model), effort);
    history.page.messages = vec![
        super::reuse_prompt::stored_message(&history, 1, MessageRole::User, "Question"),
        super::reuse_prompt::stored_message(&history, 2, MessageRole::Assistant, "Original"),
    ];
    let (window, view) = super::reuse_prompt::load_page(cx, ports.clone(), history);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                assert!(main.can_write(cx));
                main.regenerate(MessageId(2), window, cx);
                assert_eq!(main.operation, Operation::Idle);
                assert_eq!(
                    main.tab.composer.read(cx).inline_error().unwrap().code,
                    "MAG-PROVIDER-MODEL"
                );
                assert_eq!(
                    main.tab.conversation.read(cx).snapshot().unwrap().messages[1].content,
                    "Original"
                );
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn locked_keyring_keeps_recovery_and_the_composer_visible_after_resize(cx: &mut TestAppContext) {
    let ports = saved_account();
    ports.keyring_locked.store(true, Ordering::SeqCst);
    let (window, view) = setup_at(cx, ports, size(px(1220.), px(800.)));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(720.), px(660.)));
    visual.run_until_parked();
    let recovery = visual.debug_bounds("setup-primary-action").unwrap();
    let surface = visual.debug_bounds("prompt-composer-surface").unwrap();
    let send = visual.debug_bounds("prompt-submit").unwrap();
    assert!(recovery.top() > px(0.) && recovery.bottom() <= surface.top());
    assert!(send.bottom() <= px(660.) && send.right() <= surface.right());
    view.read_with(cx, |main, cx| {
        let detail = main.setup_readiness(cx).account.detail;
        let error = main.tab.composer.read(cx).blocking_error().unwrap();
        assert!(detail.contains(error.code));
        assert!(detail.contains(error.message));
    });
}
