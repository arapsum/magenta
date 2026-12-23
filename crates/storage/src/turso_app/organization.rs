use magenta_core::{
    ProjectColor, ProjectGroup, ProjectOrganization, ProjectOrganizationChange,
    ProjectOrganizationStore, ProjectPreferences, StorageErrorKind, StorageFuture,
};

use super::{
    Connection, Result, TransactionBehavior, TursoAppStore, db, params, records, scalar_i64,
};
use crate::{database_error, failure};

pub(super) fn migrate_project_preferences(transaction: &rusqlite::Transaction<'_>) -> Result<()> {
    for (column, add_column) in [
        (
            "color",
            "ALTER TABLE project_preferences ADD COLUMN color TEXT",
        ),
        (
            "hidden",
            // Materialize the default in existing rows for subsequent Turso upserts.
            "ALTER TABLE project_preferences ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;
             UPDATE project_preferences SET hidden=0;",
        ),
    ] {
        let exists: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('project_preferences') WHERE name=?1)",
                [column],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        if !exists {
            transaction
                .execute_batch(add_column)
                .map_err(database_error)?;
        }
    }
    Ok(())
}

impl ProjectOrganizationStore for TursoAppStore {
    fn project_organization(&self) -> StorageFuture<ProjectOrganization> {
        self.run(async |mut connection| {
            let transaction = connection.transaction().await.map_err(db)?;
            let result = load_organization(&transaction).await?;
            transaction.commit().await.map_err(db)?;
            Ok(result)
        })
    }

    fn update_project_organization(
        &self,
        change: ProjectOrganizationChange,
    ) -> StorageFuture<ProjectOrganization> {
        self.run(async move |mut connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .await
                .map_err(db)?;
            update_organization(&transaction, change).await?;
            let organization = load_organization(&transaction).await?;
            transaction.commit().await.map_err(db)?;
            Ok(organization)
        })
    }
}

async fn load_organization(connection: &Connection) -> Result<ProjectOrganization> {
    let mut organization = ProjectOrganization::default();
    let mut statement = connection
        .prepare("SELECT name,collapsed FROM project_groups ORDER BY name COLLATE NOCASE")
        .await
        .map_err(db)?;
    let mut rows = statement.query(()).await.map_err(db)?;
    while let Some(row) = rows.next().await.map_err(db)? {
        organization.groups.push(ProjectGroup {
            name: row.get(0).map_err(db)?,
            collapsed: row.get::<i64>(1).map_err(db)? != 0,
        });
    }
    let mut statement = connection
        .prepare(
            "SELECT root,pinned,display_name,group_name,color,hidden FROM project_preferences \
             WHERE pinned=1 OR display_name IS NOT NULL OR group_name IS NOT NULL \
               OR color IS NOT NULL OR hidden=1",
        )
        .await
        .map_err(db)?;
    let mut rows = statement.query(()).await.map_err(db)?;
    while let Some(row) = rows.next().await.map_err(db)? {
        let color: Option<String> = row.get(4).map_err(db)?;
        organization.preferences.insert(
            records::decode_path(row.get(0).map_err(db)?)?,
            ProjectPreferences {
                pinned: row.get::<i64>(1).map_err(db)? != 0,
                display_name: row.get(2).map_err(db)?,
                group: row.get(3).map_err(db)?,
                color: color.as_deref().map(parse_color).transpose()?,
                hidden: row.get::<i64>(5).map_err(db)? != 0,
            },
        );
    }
    Ok(organization)
}

async fn update_organization(
    connection: &Connection,
    change: ProjectOrganizationChange,
) -> Result<()> {
    use ProjectOrganizationChange as Change;

    match change {
        Change::SetPinned { root, pinned } => {
            let root = registered(connection, &root).await?;
            connection
                .execute(
                    "INSERT INTO project_preferences(root,pinned) VALUES (?1,?2) \
                     ON CONFLICT(root) DO UPDATE SET pinned=excluded.pinned",
                    params![root, pinned],
                )
                .await
                .map_err(db)?;
        }
        Change::SetDisplayName { root, name } => {
            let root = registered(connection, &root).await?;
            connection
                .execute(
                    "INSERT INTO project_preferences(root,display_name) VALUES (?1,?2) \
                     ON CONFLICT(root) DO UPDATE SET display_name=excluded.display_name",
                    params![root, name],
                )
                .await
                .map_err(db)?;
        }
        Change::SetColor { root, color } => {
            let root = registered(connection, &root).await?;
            connection
                .execute(
                    "INSERT INTO project_preferences(root,color) VALUES (?1,?2) \
                     ON CONFLICT(root) DO UPDATE SET color=excluded.color",
                    params![root, color.map(color_name)],
                )
                .await
                .map_err(db)?;
        }
        Change::SetHidden { root, hidden } => {
            let root = registered(connection, &root).await?;
            connection
                .execute(
                    "INSERT INTO project_preferences(root,hidden) VALUES (?1,?2) \
                     ON CONFLICT(root) DO UPDATE SET hidden=excluded.hidden",
                    params![root, hidden],
                )
                .await
                .map_err(db)?;
        }
        Change::CreateGroup { name, project } => {
            require_group_name(connection, &name, None).await?;
            connection
                .execute(
                    "INSERT INTO project_groups(name) VALUES (?1)",
                    [name.clone()],
                )
                .await
                .map_err(db)?;
            if let Some(root) = project {
                set_group(connection, &root, Some(name)).await?;
            }
        }
        Change::RenameGroup { name, new_name } => {
            require_group_name(connection, &new_name, Some(&name)).await?;
            let changed = connection
                .execute(
                    "UPDATE project_groups SET name=?2 WHERE name=?1",
                    params![name, new_name],
                )
                .await
                .map_err(db)?;
            if changed == 0 {
                return Err(failure(
                    StorageErrorKind::NotFound,
                    "project group no longer exists",
                ));
            }
        }
        Change::SetGroupCollapsed { name, collapsed } => {
            connection
                .execute(
                    "UPDATE project_groups SET collapsed=?2 WHERE name=?1",
                    params![name, collapsed],
                )
                .await
                .map_err(db)?;
        }
        Change::SetProjectGroup { root, group } => {
            set_group(connection, &root, group).await?;
        }
        Change::DeleteGroup { name } => {
            connection
                .execute("DELETE FROM project_groups WHERE name=?1", [name])
                .await
                .map_err(db)?;
        }
    }
    Ok(())
}

const fn color_name(color: ProjectColor) -> &'static str {
    match color {
        ProjectColor::Blue => "blue",
        ProjectColor::Teal => "teal",
        ProjectColor::Green => "green",
        ProjectColor::Amber => "amber",
        ProjectColor::Rose => "rose",
        ProjectColor::Violet => "violet",
    }
}

fn parse_color(name: &str) -> Result<ProjectColor> {
    Ok(match name {
        "blue" => ProjectColor::Blue,
        "teal" => ProjectColor::Teal,
        "green" => ProjectColor::Green,
        "amber" => ProjectColor::Amber,
        "rose" => ProjectColor::Rose,
        "violet" => ProjectColor::Violet,
        _ => {
            return Err(failure(
                StorageErrorKind::InvalidData,
                "unknown project color",
            ));
        }
    })
}

pub(super) async fn registered(connection: &Connection, root: &std::path::Path) -> Result<Vec<u8>> {
    let root = records::encode_path(root);
    if scalar_i64(
        connection,
        "SELECT EXISTS(SELECT 1 FROM projects WHERE root=?1)",
        [root.clone()],
    )
    .await?
        == 0
    {
        return Err(failure(
            StorageErrorKind::NotFound,
            "project is no longer registered",
        ));
    }
    Ok(root)
}

async fn set_group(
    connection: &Connection,
    root: &std::path::Path,
    group: Option<String>,
) -> Result<()> {
    let root = registered(connection, root).await?;
    connection
        .execute(
            "INSERT INTO project_preferences(root,group_name) VALUES (?1,?2) \
             ON CONFLICT(root) DO UPDATE SET group_name=excluded.group_name",
            params![root, group],
        )
        .await
        .map_err(db)?;
    Ok(())
}

async fn require_group_name(
    connection: &Connection,
    name: &str,
    excluding: Option<&str>,
) -> Result<()> {
    let exists = scalar_i64(
        connection,
        "SELECT EXISTS(SELECT 1 FROM project_groups \
         WHERE name=?1 COLLATE NOCASE AND (?2 IS NULL OR name<>?2))",
        params![name, excluding],
    )
    .await?;
    if exists == 0 {
        Ok(())
    } else {
        Err(failure(
            StorageErrorKind::Conflict,
            "a project group with this name already exists",
        ))
    }
}
