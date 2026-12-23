use std::{fs, sync::Arc};

use magenta_core::{ConversationStore, ProjectOrganizationChange, StorageErrorKind};
use magenta_storage::TursoAppStore;
use magenta_workspace::LocalWorkspace;

use super::{ProjectCatalog, ProjectCatalogError};

#[test]
fn opening_registered_project_preserves_display_name_and_never_restores_forgotten_projects() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let store = Arc::new(TursoAppStore::new(directory.path().join("app.db")));
        store.initialize().await.unwrap();
        let catalog =
            ProjectCatalog::new(store.clone(), Arc::new(LocalWorkspace)).with_organization(store);
        let root = directory.path().join("project");
        fs::create_dir(&root).unwrap();
        let project = catalog.add(root).await.unwrap();
        catalog
            .update_project_organization(ProjectOrganizationChange::SetDisplayName {
                root: project.root.clone(),
                name: Some("  Release engineering  ".into()),
            })
            .await
            .unwrap();
        let opened = catalog.open_registered(project.root.clone()).await.unwrap();
        assert_eq!(opened.name, project.name);
        assert_eq!(
            catalog.project_organization().await.unwrap().preferences[&project.root]
                .display_name
                .as_deref(),
            Some("Release engineering")
        );

        catalog.forget(project.root.clone()).await.unwrap();
        let error = catalog.touch(project).await.unwrap_err();
        assert!(matches!(
            error,
            ProjectCatalogError::Storage(source) if source.kind == StorageErrorKind::NotFound
        ));
        assert!(catalog.list().await.unwrap().is_empty());
    });
}

#[cfg(unix)]
#[test]
fn add_canonical_rejects_a_folder_that_resolves_to_a_different_root() {
    use std::os::unix::fs::symlink;

    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let store = Arc::new(TursoAppStore::new(directory.path().join("app.db")));
        store.initialize().await.unwrap();
        let catalog = ProjectCatalog::new(store, Arc::new(LocalWorkspace));
        let selected = directory.path().join("worktree");
        let changed = directory.path().join("different-folder");
        fs::create_dir(&changed).unwrap();
        symlink(&changed, &selected).unwrap();

        let error = catalog.add_canonical(selected).await.unwrap_err();
        assert!(matches!(error, ProjectCatalogError::Workspace(_)));
        assert!(catalog.list().await.unwrap().is_empty());
    });
}
