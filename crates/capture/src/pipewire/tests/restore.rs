use std::sync::{Arc, Mutex};

use crate::CaptureError;
use crate::pipewire::backend;
use crate::pipewire::portal::runtime;
use crate::pipewire::restore::{PortalFailure, open_restoring};

type Scripted = Result<&'static str, PortalFailure>;
type Calls = Arc<Mutex<Vec<Option<String>>>>;

fn fake_portal(
    script: Vec<Scripted>,
) -> (
    impl FnMut(Option<String>) -> std::future::Ready<Scripted>,
    Calls,
) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&calls);
    let mut script = script.into_iter();
    let portal = move |token: Option<String>| {
        seen.lock().unwrap().push(token);
        std::future::ready(script.next().expect("the script ran short"))
    };
    (portal, calls)
}

fn restoring(
    token: Option<&str>,
    script: Vec<Scripted>,
) -> (
    Result<&'static str, CaptureError>,
    bool,
    Vec<Option<String>>,
) {
    let (portal, calls) = fake_portal(script);
    let (result, rejected) = runtime()
        .unwrap()
        .block_on(open_restoring(token.map(str::to_owned), portal));
    let calls = calls.lock().unwrap().clone();
    (result.map_err(PortalFailure::into_error), rejected, calls)
}

#[test]
fn a_valid_token_restores_without_asking() {
    let (result, rejected, calls) = restoring(Some("old"), vec![Ok("open")]);
    assert_eq!(result.unwrap(), "open");
    assert!(!rejected);
    assert_eq!(
        calls,
        vec![Some("old".to_owned())],
        "no request without a token"
    );
}

#[test]
fn a_rejected_token_asks_once_without_it() {
    let (result, rejected, calls) = restoring(
        Some("expired"),
        vec![
            Err(PortalFailure::Portal(backend(
                "ScreenCast portal: invalid session",
            ))),
            Ok("new"),
        ],
    );
    assert_eq!(result.unwrap(), "new");
    assert!(rejected, "the saved token must be forgotten");
    assert_eq!(calls, vec![Some("expired".to_owned()), None]);
}

#[test]
fn a_rejected_token_is_forgotten_even_if_the_dialog_is_then_cancelled() {
    let (result, rejected, calls) = restoring(
        Some("expired"),
        vec![
            Err(PortalFailure::Portal(backend(
                "ScreenCast portal: invalid session",
            ))),
            Err(PortalFailure::Dialog(CaptureError::PermissionDenied)),
        ],
    );
    assert_eq!(result.unwrap_err(), CaptureError::PermissionDenied);
    assert!(rejected);
    assert_eq!(calls.len(), 2, "a single dialog: no insisting");
}

#[test]
fn a_cancelled_dialog_or_a_missing_portal_never_asks_twice() {
    let (result, rejected, calls) = restoring(
        Some("old"),
        vec![Err(PortalFailure::Dialog(CaptureError::PermissionDenied))],
    );
    assert_eq!(result.unwrap_err(), CaptureError::PermissionDenied);
    assert!(
        !rejected,
        "closing the dialog does not invalidate the token"
    );
    assert_eq!(calls.len(), 1);
    let (_, rejected, calls) = restoring(
        Some("old"),
        vec![Err(PortalFailure::Dialog(backend(
            "the dialog did not finish",
        )))],
    );
    assert!(!rejected);
    assert_eq!(calls.len(), 1);
    let (result, rejected, calls) = restoring(
        Some("old"),
        vec![Err(PortalFailure::Portal(CaptureError::Unsupported(
            "no portal".into(),
        )))],
    );
    assert!(matches!(result, Err(CaptureError::Unsupported(_))));
    assert!(!rejected);
    assert_eq!(calls.len(), 1);
    let (_, rejected, calls) = restoring(
        None,
        vec![Err(PortalFailure::Portal(backend(
            "ScreenCast portal: error",
        )))],
    );
    assert!(!rejected);
    assert_eq!(calls, vec![None]);
}
