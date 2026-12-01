use http::StatusCode;
use tracing::info;

use coroom_transport::proto::api::{CreateInvitation, CreatedInvitation, Invitation};

use crate::ServerState;
use crate::api::{
    Handled, as_u64, bad_request, body, created, db_error, empty, fail, id, internal, not_found, ok,
};
use crate::auth::{self, INVITATION_MAX_HOURS, INVITATION_TTL_HOURS};
use crate::clock;
use crate::config::Registration;
use crate::db::{InvitationRow, SessionRow};
use crate::routes::Request;

const NOTE_MAX_CHARS: usize = 120;
const HINT_CHARS: usize = 4;

fn invitation_dto(row: &InvitationRow, now: i64) -> Invitation {
    Invitation {
        id: as_u64(row.id),
        hint: row.hint.clone(),
        note: row.note.clone(),
        created_at: row.created_at,
        expires_at: row.expires_at,
        state: row.state(now).to_owned(),
        used_by: row.used_by.clone(),
    }
}

pub(super) async fn invitations(state: &ServerState) -> Handled {
    let now = clock::now();
    let rows = state.db.list_invitations().await.map_err(db_error)?;
    let invitations: Vec<Invitation> = rows.iter().map(|row| invitation_dto(row, now)).collect();
    ok(&serde_json::json!({ "invitations": invitations }))
}

pub(super) async fn create(state: &ServerState, request: &Request, admin: &SessionRow) -> Handled {
    if state.config.registration == Registration::Admin {
        return Err(fail(
            StatusCode::FORBIDDEN,
            "invitations_disabled",
            "invitations are disabled (COROOM_REGISTRATION=admin): create the user directly",
        ));
    }
    let create: CreateInvitation = if request.body.is_empty() {
        CreateInvitation::default()
    } else {
        body(request)?
    };
    let hours = create.hours.unwrap_or(INVITATION_TTL_HOURS);
    if !(1..=INVITATION_MAX_HOURS).contains(&hours) {
        return Err(bad_request(format!(
            "the validity must be between 1 and {INVITATION_MAX_HOURS} hours"
        )));
    }
    let note: String = create
        .note
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(NOTE_MAX_CHARS)
        .collect();
    let code = auth::new_invitation_code().ok_or_else(|| internal("no randomness"))?;
    let skip = code.chars().count().saturating_sub(HINT_CHARS);
    let hint: String = code.chars().skip(skip).collect();
    let expires_at = clock::now() + i64::from(hours) * 3600;
    let row = state
        .db
        .create_invitation(
            &auth::invitation_hash(&code),
            &hint,
            &note,
            admin.user.id,
            expires_at,
        )
        .await
        .map_err(db_error)?;
    info!(invitation = row.id, "invitation created");
    created(&CreatedInvitation {
        code,
        invitation: invitation_dto(&row, clock::now()),
    })
}

pub(super) async fn revoke(state: &ServerState, segment: &str) -> Handled {
    let invitation = id(segment)?;
    if !state
        .db
        .revoke_invitation(invitation)
        .await
        .map_err(db_error)?
    {
        return Err(not_found(
            "not_found",
            "that invitation does not exist or was already used",
        ));
    }
    empty()
}
