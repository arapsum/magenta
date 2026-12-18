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
