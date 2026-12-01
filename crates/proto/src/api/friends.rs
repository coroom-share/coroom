use serde::{Deserialize, Serialize};

use crate::signal::Activity;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Friend {
    pub id: u64,
    pub username: String,
    pub display_name: String,
    pub online: bool,
    #[serde(default, skip_serializing_if = "is_idle")]
    pub activity: Activity,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<u64>,
}

fn is_idle(activity: &Activity) -> bool {
    *activity == Activity::Idle
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FriendRequest {
    pub id: u64,
    pub user: Friend,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Friends {
    pub friends: Vec<Friend>,
    pub incoming: Vec<FriendRequest>,
    pub outgoing: Vec<FriendRequest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddFriend {
    pub username: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddFriendResult {
    pub accepted: bool,
    pub user: Friend,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayUsage {
    pub day: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub month: String,
    pub bytes: u64,
    pub quota_bytes: Option<u64>,
    pub relay_enabled: bool,
    pub days: Vec<DayUsage>,
}
