use super::*;

#[test]
fn saved_searches_survive_restart_and_only_change_requested_membership() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile/searches.json");
    let first = JsonSavedSearchStore::new(path.clone());
    assert_eq!(first.load().unwrap(), Vec::<String>::new());
    assert!(!path.exists());
    let code = "from:assistant has:code résumé";
    assert_eq!(first.set_saved(code, true).unwrap(), [code]);
    let reopened = JsonSavedSearchStore::new(path.clone());
    assert_eq!(reopened.load().unwrap(), [code]);
    let old = "is:archived notes";
    assert_eq!(reopened.set_saved(old, true).unwrap(), [old, code]);
    assert_eq!(first.set_saved(code, true).unwrap(), [old, code]);
    assert_eq!(first.set_saved(code, false).unwrap(), [old]);
    assert_eq!(reopened.load().unwrap(), [old]);
    assert!(!fs::read_to_string(&path).unwrap().contains(code));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
    }
}

#[test]
fn reject_invalid_and_full_libraries_without_overwriting_them() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("searches.json");
    let store = JsonSavedSearchStore::new(path.clone());
    for query in [" ", "a\nb", &"é".repeat(MAX_SEARCH_CHARS + 1)] {
        assert_eq!(
            store.set_saved(query, true),
            Err(SavedSearchError::InvalidQuery)
        );
    }
    for original in [
        r#"{"version":7,"queries":[]}"#,
        "broken",
        r#"{"version":1,"queries":["same","same"]}"#,
    ] {
        fs::write(&path, original).unwrap();
        assert_eq!(
            store.set_saved("new", true),
            Err(SavedSearchError::InvalidData)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }
    let all = Searches {
        version: VERSION,
        queries: (0..MAX_SAVED_SEARCHES).map(|i| i.to_string()).collect(),
    };
    fs::write(&path, serde_json::to_vec(&all).unwrap()).unwrap();
    assert_eq!(store.set_saved("new", true), Err(SavedSearchError::Full));
    assert_eq!(store.load().unwrap(), all.queries);
    store.set_saved("0", false).unwrap();
    assert_eq!(store.set_saved("new", true).unwrap()[0], "new");
}
