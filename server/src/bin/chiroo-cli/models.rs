use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Kb {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) public: bool,
    pub(crate) metadata: Value,
    #[serde(default)]
    pub(crate) indexes: Option<Value>,
    #[serde(default)]
    pub(crate) language: Option<String>,
    #[serde(default)]
    pub(crate) acl: bool,
    #[serde(rename = "createdAt")]
    pub(crate) created_at: String,
    #[serde(rename = "updatedAt")]
    pub(crate) updated_at: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct KbRequest {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) public: bool,
    pub(crate) metadata: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) indexes: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) language: Option<String>,
    pub(crate) acl: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Doc {
    pub(crate) id: String,
    #[serde(rename = "kbId")]
    pub(crate) kb_id: String,
    pub(crate) title: String,
    pub(crate) url: String,
    pub(crate) version: String,
    #[serde(rename = "mimeType")]
    pub(crate) mime_type: String,
    pub(crate) metadata: Value,
    #[serde(rename = "createdAt")]
    pub(crate) created_at: String,
    #[serde(rename = "updatedAt")]
    pub(crate) updated_at: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Paged<T> {
    pub(crate) items: Vec<T>,
    #[serde(rename = "nextCursor", default)]
    pub(crate) next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct VersionListItem {
    pub(crate) id: String,
    pub(crate) version: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct ReindexRequest {
    pub(crate) mode: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ReindexResponse {
    #[serde(rename = "reindexed")]
    pub(crate) reindexed: bool,
    pub(crate) chunks: usize,
}

#[derive(Debug, Deserialize)]
pub(crate) struct User {
    pub(crate) id: String,
    pub(crate) username: String,
    pub(crate) admin: bool,
    pub(crate) locked: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct UpdateUserRequest {
    pub(crate) admin: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct SetLockedRequest {
    pub(crate) locked: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Banner {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) body: String,
    #[serde(default)]
    pub(crate) link: Option<String>,
    #[serde(default, rename = "linkTitle")]
    pub(crate) link_title: Option<String>,
    #[serde(default)]
    pub(crate) icon: Option<String>,
    pub(crate) sticky: bool,
    #[serde(default)]
    pub(crate) duration: Option<i64>,
    #[serde(rename = "startsAt", default)]
    pub(crate) starts_at: Option<String>,
    #[serde(rename = "endsAt", default)]
    pub(crate) ends_at: Option<String>,
    #[serde(default)]
    pub(crate) active: bool,
    #[serde(rename = "createdAt")]
    pub(crate) created_at: String,
    #[serde(rename = "updatedAt")]
    pub(crate) updated_at: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct BannerRequest {
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) link: Option<String>,
    #[serde(rename = "linkTitle")]
    pub(crate) link_title: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) sticky: bool,
    pub(crate) duration: Option<i64>,
    #[serde(rename = "startsAt")]
    pub(crate) starts_at: Option<String>,
    #[serde(rename = "endsAt")]
    pub(crate) ends_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct CreateUserRequest {
    #[serde(rename = "ssoId")]
    pub(crate) sso_id: String,
    #[serde(rename = "ssoProvider")]
    pub(crate) sso_provider: String,
    pub(crate) username: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) email: Option<String>,
}
