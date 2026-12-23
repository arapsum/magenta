use std::path::PathBuf;

use magenta_core::{
    MAX_PROJECT_LANDMARKS, ProjectLandmark, ProjectLandmarkChange, ProjectLandmarkStore,
    StorageErrorKind, StorageFuture,
};

use super::{
    Connection, Result, TransactionBehavior, TursoAppStore, db, organization::registered, params,
};
use crate::{failure, invalid};

impl ProjectLandmarkStore for TursoAppStore {
    fn project_landmarks(&self, root: PathBuf) -> StorageFuture<Vec<ProjectLandmark>> {
        self.run(async move |mut connection| {
            let transaction = connection.transaction().await.map_err(db)?;
            let root = registered(&transaction, &root).await?;
            let bookmarks = load(&transaction, root).await?;
            transaction.commit().await.map_err(db)?;
            Ok(bookmarks)
        })
    }

    fn update_project_landmark(
        &self,
        root: PathBuf,
        change: ProjectLandmarkChange,
    ) -> StorageFuture<Vec<ProjectLandmark>> {
        self.run(async move |mut connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .await
                .map_err(db)?;
            let root = registered(&transaction, &root).await?;
            match change {
                ProjectLandmarkChange::Save(mark) => {
                    if !mark.is_valid() {
                        return Err(failure(
                            StorageErrorKind::InvalidData,
                            "invalid file bookmark",
                        ));
                    }
                    transaction
                        .execute(
                            "INSERT INTO project_landmarks(root,path,line,column_index,name) \
                         VALUES (?1,?2,?3,?4,?5) ON CONFLICT(root,path,line) DO UPDATE SET \
                         column_index=excluded.column_index,name=excluded.name",
                            params![
                                root.clone(),
                                mark.path,
                                i64::from(mark.line),
                                i64::from(mark.column),
                                mark.name
                            ],
                        )
                        .await
                        .map_err(db)?;
                }
                ProjectLandmarkChange::Remove { path, line } => {
                    transaction
                        .execute(
                            "DELETE FROM project_landmarks WHERE root=?1 AND path=?2 AND line=?3",
                            params![root.clone(), path, i64::from(line)],
                        )
                        .await
                        .map_err(db)?;
                }
            }
            // Checking the snapshot before commit lets users rename a bookmark at the limit.
            let bookmarks = load(&transaction, root).await?;
            transaction.commit().await.map_err(db)?;
            Ok(bookmarks)
        })
    }
}

async fn load(connection: &Connection, root: Vec<u8>) -> Result<Vec<ProjectLandmark>> {
    let mut statement = connection
        .prepare(
            "SELECT path,line,column_index,name FROM project_landmarks WHERE root=?1 \
         ORDER BY name COLLATE NOCASE,path,line",
        )
        .await
        .map_err(db)?;
    let mut rows = statement.query([root]).await.map_err(db)?;
    let mut bookmarks = Vec::new();
    while let Some(row) = rows.next().await.map_err(db)? {
        if bookmarks.len() >= MAX_PROJECT_LANDMARKS {
            return Err(failure(
                StorageErrorKind::Conflict,
                "too many file bookmarks",
            ));
        }
        let bookmark = ProjectLandmark {
            path: row.get(0).map_err(db)?,
            line: u32::try_from(row.get::<i64>(1).map_err(db)?).map_err(invalid)?,
            column: u32::try_from(row.get::<i64>(2).map_err(db)?).map_err(invalid)?,
            name: row.get(3).map_err(db)?,
        };
        if !bookmark.is_valid() {
            return Err(failure(
                StorageErrorKind::InvalidData,
                "invalid file bookmark",
            ));
        }
        bookmarks.push(bookmark);
    }
    Ok(bookmarks)
}
