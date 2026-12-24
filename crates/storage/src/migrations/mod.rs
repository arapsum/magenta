mod titles;
mod v1_to_v2;
mod v2_to_v3;
mod v3_to_v4;
mod v4_to_v5;
mod v5_to_v6;
mod v6_to_v7;
mod v7_to_v8;
mod v8_to_v9;
mod v9_to_v10;

pub use titles::add_pending_titles;
pub use v9_to_v10::backfill_agent_workspace;

use magenta_core::StorageErrorKind;
use rusqlite::Transaction;

use crate::{Result, bookmarks, database_error, failure, history};

pub fn apply(version: i64, transaction: &Transaction<'_>) -> Result<()> {
    match version {
        1 => {
            v1_to_v2::apply(transaction)?;
            v2_to_v3::apply(transaction)?;
            v3_to_v4::apply(transaction)?;
            v4_to_v5::apply(transaction)?;
            v5_to_v6::apply(transaction)?;
            v6_to_v7::apply(transaction)?;
            v7_to_v8::apply(transaction)?;
            v8_to_v9::apply(transaction)
        }
        2 => {
            v2_to_v3::apply(transaction)?;
            v3_to_v4::apply(transaction)?;
            v4_to_v5::apply(transaction)?;
            v5_to_v6::apply(transaction)?;
            v6_to_v7::apply(transaction)?;
            v7_to_v8::apply(transaction)?;
            v8_to_v9::apply(transaction)
        }
        3 => {
            v3_to_v4::apply(transaction)?;
            v4_to_v5::apply(transaction)?;
            v5_to_v6::apply(transaction)?;
            v6_to_v7::apply(transaction)?;
            v7_to_v8::apply(transaction)?;
            v8_to_v9::apply(transaction)
        }
        4 => {
            v4_to_v5::apply(transaction)?;
            v5_to_v6::apply(transaction)?;
            v6_to_v7::apply(transaction)?;
            v7_to_v8::apply(transaction)?;
            v8_to_v9::apply(transaction)
        }
        5 => {
            v5_to_v6::apply(transaction)?;
            v6_to_v7::apply(transaction)?;
            v7_to_v8::apply(transaction)?;
            v8_to_v9::apply(transaction)
        }
        6 => {
            v6_to_v7::apply(transaction)?;
            v7_to_v8::apply(transaction)?;
            v8_to_v9::apply(transaction)
        }
        7 => {
            v7_to_v8::apply(transaction)?;
            v8_to_v9::apply(transaction)
        }
        8 => v8_to_v9::apply(transaction),
        9..=12 => Ok(()),
        13 => return Ok(()),
        _ => Err(failure(
            StorageErrorKind::UnsupportedVersion,
            "unsupported database schema version",
        )),
    }?;
    if version < 10 {
        v9_to_v10::apply(transaction)?;
    }
    if version < 11 {
        transaction
            .execute_batch(history::SCHEMA)
            .map_err(database_error)?;
    }
    if version < 12 {
        transaction
            .execute_batch(bookmarks::SCHEMA)
            .map_err(database_error)?;
    }
    add_pending_titles(transaction)?;
    transaction
        .pragma_update(None, "user_version", 13)
        .map_err(database_error)
}
