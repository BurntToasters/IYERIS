//! Explicit recovery-record review actions for the Rune shell.
//!
//! Listing records never changes them. Completion only runs from the user's
//! per-record review command; core refuses completion while staged, backup, or
//! retained data remains and this module never removes that data.

use iyeris_core::CoreError;
use iyeris_core::recovery::RecoveryRecord;

#[derive(Clone, Debug)]
pub(crate) enum RecoveryCommand {
    Refresh,
    Complete(String),
}

pub(crate) enum RecoveryResponse {
    Refreshed(Result<Vec<RecoveryRecord>, CoreError>),
    Completed {
        record_id: String,
        result: Result<Vec<RecoveryRecord>, CoreError>,
    },
    Failed(String),
}

pub(crate) async fn execute(command: RecoveryCommand) -> RecoveryResponse {
    match tokio::task::spawn_blocking(move || match command {
        RecoveryCommand::Refresh => {
            RecoveryResponse::Refreshed(iyeris_core::recovery::list_transfer_recovery())
        }
        RecoveryCommand::Complete(record_id) => {
            let result = iyeris_core::recovery::complete_transfer_recovery(record_id.clone())
                .and_then(|()| iyeris_core::recovery::list_transfer_recovery());
            RecoveryResponse::Completed { record_id, result }
        }
    })
    .await
    {
        Ok(response) => response,
        Err(error) => RecoveryResponse::Failed(format!("Recovery task failed: {error}")),
    }
}
