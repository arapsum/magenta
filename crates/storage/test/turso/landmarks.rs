use magenta_core::{
    ConversationStore, ProjectLandmark, ProjectLandmarkChange as Edit, ProjectLandmarkStore,
    StorageErrorKind,
};

use super::{Project, ProjectStore, Timestamp, TursoAppStore};

#[test]
fn file_bookmarks_are_scoped_to_a_registration_across_restarts() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("projects.db");
        let store = TursoAppStore::new(database.clone());
        store.initialize().await.unwrap();
        let first = directory.path().join("one");
        let second = directory.path().join("two");
        let project = |root| Project {
            name: "Folder".into(),
            root,
            added_at: Timestamp(1),
            last_opened_at: Timestamp(1),
        };
        let mut mark = ProjectLandmark {
            path: "src/lib.rs".into(),
            line: 0,
            column: 5,
            name: "Entrée".into(),
        };
        for root in [&first, &second] {
            store.upsert_project(project(root.clone())).await.unwrap();
            let saved = store
                .update_project_landmark(root.clone(), Edit::Save(mark.clone()))
                .await
                .unwrap();
            assert_eq!(saved, std::slice::from_ref(&mark));
        }
        drop(store);
        let store = TursoAppStore::new(database);
        store.initialize().await.unwrap();
        assert_eq!(
            store.project_landmarks(first.clone()).await.unwrap(),
            std::slice::from_ref(&mark)
        );
        let original = mark.clone();
        mark.name = "Parser's entry".into();
        mark.column = 16;
        let renamed = store
            .update_project_landmark(first.clone(), Edit::Save(mark.clone()))
            .await
            .unwrap();
        assert_eq!(renamed, std::slice::from_ref(&mark));
        assert_eq!(
            store.project_landmarks(second.clone()).await.unwrap(),
            [original]
        );
        let removed = store
            .update_project_landmark(
                second,
                Edit::Remove {
                    path: mark.path.clone(),
                    line: mark.line,
                },
            )
            .await
            .unwrap();
        assert_eq!(removed, []);

        let unsafe_path = ProjectLandmark {
            path: "../outside".into(),
            ..mark.clone()
        };
        assert_eq!(
            store
                .update_project_landmark(first.clone(), Edit::Save(unsafe_path))
                .await
                .unwrap_err()
                .kind,
            StorageErrorKind::InvalidData
        );
        store.remove_project(first.clone()).await.unwrap();
        assert_eq!(
            store
                .update_project_landmark(first.clone(), Edit::Save(mark))
                .await
                .unwrap_err()
                .kind,
            StorageErrorKind::NotFound
        );
        store.upsert_project(project(first.clone())).await.unwrap();
        assert_eq!(store.project_landmarks(first).await.unwrap(), []);
    });
}
