use std::future::Future;

use crate::CaptureError;

#[derive(Debug)]
pub(super) enum PortalFailure {
    Dialog(CaptureError),
    Portal(CaptureError),
}

impl PortalFailure {
    pub(super) fn into_error(self) -> CaptureError {
        match self {
            Self::Dialog(err) | Self::Portal(err) => err,
        }
    }

    fn error(&self) -> &CaptureError {
        match self {
            Self::Dialog(err) | Self::Portal(err) => err,
        }
    }

    fn worth_asking_again(&self) -> bool {
        matches!(self, Self::Portal(CaptureError::Backend(_)))
    }
}

pub(super) async fn open_restoring<T, F, Fut>(
    restore_token: Option<String>,
    mut open: F,
) -> (Result<T, PortalFailure>, bool)
where
    F: FnMut(Option<String>) -> Fut,
    Fut: Future<Output = Result<T, PortalFailure>>,
{
    let had_token = restore_token.is_some();
    match open(restore_token).await {
        Err(failure) if had_token && failure.worth_asking_again() => {
            tracing::warn!(
                error = %failure.error(),
                "the portal did not restore the saved choice; asking again"
            );
            (open(None).await, true)
        }
        other => (other, false),
    }
}
