use super::*;
use std::{fs, path::Path};

fn custom() -> Profile {
    Profile {
        name: "Test".into(),
        program: std::env::current_exe().unwrap(),
        arguments: vec!["one literal argument".into()],
        transport: Transport::Acp,
    }
}

#[test]
fn no_implicit_directory_lookup_or_process_execution() {
    let dir = tempfile::tempdir().unwrap();
    let mut profile = custom();
    assert!(profile.prepare(Path::new(".")).is_err());
    profile.program = "./local".into();
    assert!(profile.locate().is_none());
    profile.program = dir.path().into();
    assert!(profile.locate().is_none());
    profile.name = "test\n--override".into();
    assert!(!profile.valid());
    assert!(builtins().iter().all(Profile::valid));
}

#[cfg(unix)]
#[test]
fn launch_revalidates_executable_and_limits_environment() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let mut profile = custom();
    profile.program = dir.path().join("fake");
    fs::write(&profile.program, "#!/bin/sh\ntouch invoked\n").unwrap();
    fs::set_permissions(&profile.program, fs::Permissions::from_mode(0o700)).unwrap();
    let launch = profile.prepare(dir.path()).unwrap();
    launch.check().unwrap();
    assert!(!dir.path().join("invoked").exists());
    assert!(
        launch
            .environment()
            .iter()
            .all(|(key, _)| !key.contains("TOKEN") && !key.contains("API_KEY"))
    );
    fs::rename(&profile.program, dir.path().join("previous")).unwrap();
    fs::copy(dir.path().join("previous"), &profile.program).unwrap();
    assert!(matches!(launch.check(), Err(LaunchError::Changed)));
}

#[test]
fn recovery_is_bounded_and_rejects_stale_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agents.json");
    let original = Library::read(&path).unwrap();
    let mut library = original.clone();
    let profile = custom();
    library.save_profile(profile.clone()).unwrap();
    for id in 1..=40 {
        library.remember(Bookmark {
            executable: profile.program.clone(),
            profile: profile.clone(),
            folder: dir.path().into(),
            session: id.to_string(),
        });
    }
    library.write(&path, &original).unwrap();
    assert_eq!(library.recent().len(), 32);
    assert_eq!(library.recent()[0].session, "40");
    assert_eq!(Library::read(&path).unwrap(), library);
    assert!(original.write(&path, &original).is_err());
    library.remove_profile("Test");
    assert_eq!(library, original);
    fs::write(&path, b"garbage").unwrap();
    assert!(Library::read(&path).is_err());
}

#[test]
fn preferences_follow_exact_profiles_and_upgrade_old_libraries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agents.json");
    fs::write(&path, br#"{"profiles":[],"recent":[]}"#).unwrap();
    let original = Library::read(&path).unwrap();
    assert_eq!(original.preferred(), None);
    let mut library = original.clone();
    let mut profile = custom();
    library.prefer(Some(&profile));
    assert_eq!(library.preferred(), None);
    library.save_profile(profile.clone()).unwrap();
    library.prefer(Some(&profile));
    library.write(&path, &original).unwrap();
    assert_eq!(Library::read(&path).unwrap().preferred(), Some(&profile));
    profile.arguments.push("changed".into());
    library.save_profile(profile.clone()).unwrap();
    assert_eq!(library.preferred(), None);
    library.prefer(Some(&profile));
    library.remove_profile("Test");
    assert_eq!(library, original);
    let terminal = builtins()
        .into_iter()
        .find(|p| p.transport == Transport::Terminal)
        .unwrap();
    library.prefer(Some(&terminal));
    assert_eq!(library.preferred(), Some(&terminal));
}
