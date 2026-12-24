//! In-memory ports for the project switcher, file tools and Git controls.
use super::*;
use std::path::PathBuf;

impl ProjectStore for TestPorts {
    fn projects(&self) -> StorageFuture<Vec<Project>> {
        let projects = self.projects.lock().clone();
        Box::pin(async move { Ok(projects) })
    }

    fn upsert_project(&self, project: Project) -> StorageFuture<()> {
        let mut projects = self.projects.lock();
        projects.retain(|saved| saved.root != project.root);
        projects.push(project);
        drop(projects);
        Box::pin(async { Ok(()) })
    }

    fn remove_project(&self, root: PathBuf) -> StorageFuture<()> {
        self.projects.lock().retain(|project| project.root != root);
        Box::pin(async { Ok(()) })
    }
}

impl WorkspaceBrowser for TestPorts {
    fn canonicalize_root(&self, root: PathBuf) -> WorkspaceFuture<PathBuf> {
        self.project_roots
            .lock()
            .pop_front()
            .unwrap_or_else(|| Box::pin(async move { Ok(root) }))
    }

    fn list_directory(&self, _: PathBuf, _: String) -> WorkspaceFuture<Vec<WorkspaceEntry>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn search_project(
        &self,
        root: PathBuf,
        query: ProjectSearchQuery,
        _: ProjectSearchCancellation,
    ) -> WorkspaceFuture<ProjectSearchResults> {
        self.code_searches.lock().push((root, query));
        self.code_results
            .lock()
            .pop_front()
            .unwrap_or_else(|| Box::pin(async { Ok(ProjectSearchResults::default()) }))
    }

    fn file_paths(&self, _: PathBuf) -> WorkspaceFuture<WorkspaceFiles> {
        self.project_paths
            .lock()
            .pop_front()
            .unwrap_or_else(|| Box::pin(async { Ok(WorkspaceFiles::default()) }))
    }
    fn read_document(&self, _: PathBuf, path: String) -> WorkspaceFuture<WorkspaceDocument> {
        self.opened_files.lock().push(path.clone());
        let content = self.file_content.lock().clone();
        if let Some(content) = content {
            return Box::pin(async move {
                Ok(WorkspaceDocument {
                    path,
                    content,
                    language: "rust".into(),
                })
            });
        }
        Box::pin(async {
            Err(WorkspaceError::new(std::io::Error::other(
                "test document unavailable",
            )))
        })
    }
}

impl RepositoryAccess for TestPorts {
    fn status(&self, _: PathBuf) -> RepositoryFuture<RepositoryStatus> {
        let changes = self.checkout_changes.lock().clone();
        let branch = self
            .checkout_branch
            .lock()
            .clone()
            .unwrap_or_else(|| "main".to_owned());
        Box::pin(async move {
            Ok(RepositoryStatus {
                branch: Some(branch),
                detached: false,
                unborn: false,
                changes,
            })
        })
    }

    fn diff(
        &self,
        _: PathBuf,
        path: String,
        area: RepositoryDiffArea,
    ) -> RepositoryFuture<RepositoryDiff> {
        let unified_diff = self.checkout_patch.lock().clone();
        Box::pin(async move {
            Ok(RepositoryDiff {
                path,
                area,
                unified_diff,
                binary: false,
                hunk_staging: false,
            })
        })
    }

    fn stage(&self, _: PathBuf, _: Vec<String>) -> RepositoryFuture<()> {
        Box::pin(async { Ok(()) })
    }

    fn unstage(&self, _: PathBuf, _: Vec<String>) -> RepositoryFuture<()> {
        Box::pin(async { Ok(()) })
    }

    fn commit(&self, _: PathBuf, summary: String) -> RepositoryFuture<RepositoryCommit> {
        Box::pin(async move {
            Ok(RepositoryCommit {
                oid: "0123456".to_owned(),
                summary,
            })
        })
    }
}

impl ProjectLandmarkStore for TestPorts {
    fn project_landmarks(&self, _: PathBuf) -> StorageFuture<Vec<ProjectLandmark>> {
        let pending = self.file_mark_reads.lock().pop_front();
        if let Some(task) = pending {
            return task;
        }
        let marks = self.file_marks.lock().clone();
        Box::pin(async move { Ok(marks) })
    }

    fn update_project_landmark(
        &self,
        root: PathBuf,
        change: ProjectLandmarkChange,
    ) -> StorageFuture<Vec<ProjectLandmark>> {
        assert_eq!(root, PathBuf::from("/test-project"));
        let (path, line) = match &change {
            ProjectLandmarkChange::Remove { path, line } => (path, line),
            ProjectLandmarkChange::Save(mark) => (&mark.path, &mark.line),
        };
        let mut marks = self.file_marks.lock();
        marks.retain(|mark| &mark.path != path || &mark.line != line);
        if let ProjectLandmarkChange::Save(mark) = change {
            marks.push(mark);
        }
        let snapshot = marks.clone();
        drop(marks);
        Box::pin(async move { Ok(snapshot) })
    }
}
