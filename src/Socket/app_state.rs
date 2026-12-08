//! Socket level app state (syncd) support, equivalent to whatsmeow
//! `SendAppState` / `FetchAppState` / `Build*` and Baileys `appPatch` /
//! `resyncAppState` / `chatModify`.
//!
//! The wire encoding / decoding (`encode_syncd_patch`, `decode_patches`, ...)
//! lives in `Utils/chat_utils.rs`; this module wires it to the socket and to the
//! key store (`app-state-sync-key`, `app-state-sync-version`).

use super::messages_send::{MessagesSendError, MessagesSocket};
use super::socket::SocketError;
use crate::proto::message::AppStateSyncKeyData;
use crate::proto::sync_action_value::SyncActionMessage;
use crate::proto::{SyncdPatch, SyncdVersion};
use crate::types::{
    ChatModification, ChatMutation, LabelActionBody, LastMessageList, LtHashState,
    StarMessageTarget, SyncActionEvent, WaMessageKey, WaPatchCreate, WaPatchName,
};
use crate::utils::chat_utils::{
    chat_modification_to_app_patch, decode_patches, decode_syncd_snapshot, encode_syncd_patch,
    extract_syncd_patches, new_lt_hash_state, process_sync_action, ChatUtilsError,
};
use crate::utils::messages_media::MediaDownloadOptions;
use crate::utils::use_multi_file_auth_state::{AuthStateError, MultiFileAuthState};
use crate::wa_binary::{
    get_binary_node_child, BinaryNode, BinaryNodeAttributes, BinaryNodeData, S_WHATSAPP_NET,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use prost::Message as ProstMessage;
use serde_json::Value;
use std::collections::HashMap;
use thiserror::Error;
use tokio::sync::Mutex as AsyncMutex;

/// Key store category holding `LtHashState` per collection name.
pub const APP_STATE_SYNC_VERSION_KEY: &str = "app-state-sync-version";
/// Key store category holding base64(AppStateSyncKeyData) per base64 key id.
pub const APP_STATE_SYNC_KEY_KEY: &str = "app-state-sync-key";

/// Serialises app state operations (fetch + send) so version/hash never race.
static APP_STATE_LOCK: AsyncMutex<()> = AsyncMutex::const_new(());

#[derive(Debug, Error)]
pub enum AppStateError {
    #[error("socket error: {0}")]
    Socket(#[from] SocketError),
    #[error("send error: {0}")]
    Send(#[from] MessagesSendError),
    #[error("app state utils error: {0}")]
    Utils(ChatUtilsError),
    #[error("auth state error: {0}")]
    Auth(#[from] AuthStateError),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("not authenticated: missing own jid")]
    NotAuthenticated,
    #[error("no app state sync key available (my_app_state_key_id unset)")]
    NoSyncKey,
    #[error("missing app state sync key {0}; request it from the primary device")]
    MissingKey(String),
    #[error("app state server error {code}: {text}")]
    Server { code: u32, text: String },
}

impl From<ChatUtilsError> for AppStateError {
    fn from(e: ChatUtilsError) -> Self {
        match e {
            ChatUtilsError::MissingKey(id) => AppStateError::MissingKey(id),
            other => AppStateError::Utils(other),
        }
    }
}

// ---------------------------------------------------------------------------
// Pure node builders / parsers
// ---------------------------------------------------------------------------

fn app_state_iq(collection: BinaryNode) -> BinaryNode {
    BinaryNode {
        tag: "iq".to_string(),
        attrs: BinaryNodeAttributes::from([
            ("to".to_string(), S_WHATSAPP_NET.to_string()),
            ("xmlns".to_string(), "w:sync:app:state".to_string()),
            ("type".to_string(), "set".to_string()),
        ]),
        content: Some(BinaryNodeData::List(vec![BinaryNode {
            tag: "sync".to_string(),
            attrs: BinaryNodeAttributes::new(),
            content: Some(BinaryNodeData::List(vec![collection])),
        }])),
    }
}

/// IQ requesting patches (or a snapshot when `return_snapshot`) of a collection.
pub fn build_app_state_fetch_node(
    name: WaPatchName,
    version: u64,
    return_snapshot: bool,
) -> BinaryNode {
    app_state_iq(BinaryNode {
        tag: "collection".to_string(),
        attrs: BinaryNodeAttributes::from([
            ("name".to_string(), name.as_str().to_string()),
            ("version".to_string(), version.to_string()),
            ("return_snapshot".to_string(), return_snapshot.to_string()),
        ]),
        content: None,
    })
}

/// IQ uploading one encoded patch. `current_version` is the version the patch
/// was built on top of (i.e. the stored version before the patch).
pub fn build_app_state_patch_node(
    name: WaPatchName,
    current_version: u64,
    patch: &SyncdPatch,
) -> BinaryNode {
    app_state_iq(BinaryNode {
        tag: "collection".to_string(),
        attrs: BinaryNodeAttributes::from([
            ("name".to_string(), name.as_str().to_string()),
            ("version".to_string(), current_version.to_string()),
            ("return_snapshot".to_string(), "false".to_string()),
        ]),
        content: Some(BinaryNodeData::List(vec![BinaryNode {
            tag: "patch".to_string(),
            attrs: BinaryNodeAttributes::new(),
            content: Some(BinaryNodeData::Bytes(patch.encode_to_vec())),
        }])),
    })
}

/// Inspects the response of a patch upload. `Ok(())` when accepted, otherwise
/// the server error carried by the collection (e.g. 409 conflict).
pub fn parse_app_state_patch_response(res: &BinaryNode) -> Result<(), AppStateError> {
    let sync = get_binary_node_child(Some(res), "sync");
    let collection = get_binary_node_child(sync, "collection");
    let Some(col) = collection else {
        return Ok(());
    };
    if col.attrs.get("type").map(|s| s.as_str()) == Some("error") {
        let err_child = get_binary_node_child(Some(col), "error");
        let attrs = err_child.map(|e| &e.attrs).unwrap_or(&col.attrs);
        let code = attrs
            .get("code")
            .and_then(|c| c.parse::<u32>().ok())
            .unwrap_or(500);
        let text = attrs.get("text").cloned().unwrap_or_default();
        return Err(AppStateError::Server { code, text });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Pure patch builders (whatsmeow BuildArchive / BuildPin / BuildMute / ...)
// ---------------------------------------------------------------------------

type PatchResult = Result<WaPatchCreate, ChatUtilsError>;

/// whatsmeow `BuildArchive`.
pub fn build_archive_patch(jid: &str, archive: bool, last: LastMessageList) -> PatchResult {
    chat_modification_to_app_patch(
        ChatModification::Archive {
            archive,
            last_messages: last,
        },
        jid,
    )
}

/// whatsmeow `BuildPin`.
pub fn build_pin_patch(jid: &str, pin: bool) -> PatchResult {
    chat_modification_to_app_patch(ChatModification::Pin(pin), jid)
}

/// whatsmeow `BuildMute`. `until_ms` is the absolute end time in unix ms
/// (`Some(-1)` = forever, `None` = unmute).
pub fn build_mute_patch(jid: &str, until_ms: Option<i64>) -> PatchResult {
    chat_modification_to_app_patch(ChatModification::Mute(until_ms), jid)
}

/// whatsmeow `BuildStar`.
pub fn build_star_patch(jid: &str, messages: Vec<StarMessageTarget>, star: bool) -> PatchResult {
    chat_modification_to_app_patch(ChatModification::Star { messages, star }, jid)
}

/// whatsmeow `BuildMarkChatAsRead`.
pub fn build_mark_chat_as_read_patch(
    jid: &str,
    read: bool,
    last: LastMessageList,
) -> PatchResult {
    chat_modification_to_app_patch(
        ChatModification::MarkRead {
            mark_read: read,
            last_messages: last,
        },
        jid,
    )
}

/// whatsmeow `BuildDeleteForMe`.
pub fn build_delete_for_me_patch(
    jid: &str,
    key: WaMessageKey,
    timestamp: i64,
    delete_media: bool,
) -> PatchResult {
    chat_modification_to_app_patch(
        ChatModification::DeleteForMe {
            key,
            timestamp,
            delete_media,
        },
        jid,
    )
}

/// Clear all messages of a chat (keeps the chat).
pub fn build_clear_chat_patch(jid: &str, last: LastMessageList) -> PatchResult {
    chat_modification_to_app_patch(ChatModification::Clear { last_messages: last }, jid)
}

/// Delete a chat.
pub fn build_delete_chat_patch(jid: &str, last: LastMessageList) -> PatchResult {
    chat_modification_to_app_patch(ChatModification::Delete { last_messages: last }, jid)
}

/// whatsmeow `BuildLabelChat`.
pub fn build_label_chat_patch(jid: &str, label_id: &str, labeled: bool) -> PatchResult {
    let label_id = label_id.to_string();
    chat_modification_to_app_patch(
        if labeled {
            ChatModification::AddChatLabel { label_id }
        } else {
            ChatModification::RemoveChatLabel { label_id }
        },
        jid,
    )
}

/// whatsmeow `BuildLabelMessage`.
pub fn build_label_message_patch(
    jid: &str,
    message_id: &str,
    label_id: &str,
    labeled: bool,
) -> PatchResult {
    let (message_id, label_id) = (message_id.to_string(), label_id.to_string());
    chat_modification_to_app_patch(
        if labeled {
            ChatModification::AddMessageLabel {
                message_id,
                label_id,
            }
        } else {
            ChatModification::RemoveMessageLabel {
                message_id,
                label_id,
            }
        },
        jid,
    )
}

/// Create / edit / delete a label (whatsmeow `BuildLabelEdit`).
pub fn build_label_edit_patch(label: LabelActionBody) -> PatchResult {
    chat_modification_to_app_patch(ChatModification::AddLabel(label), "")
}

// ---------------------------------------------------------------------------
// Key store helpers
// ---------------------------------------------------------------------------

async fn load_app_state_sync_key(
    auth: &MultiFileAuthState,
    key_id: String,
) -> Option<AppStateSyncKeyData> {
    let map = auth
        .get_keys(APP_STATE_SYNC_KEY_KEY, std::slice::from_ref(&key_id))
        .await;
    let value = map.get(&key_id)?.as_ref()?;
    let bytes = BASE64.decode(value.as_str()?).ok()?;
    AppStateSyncKeyData::decode(bytes.as_slice()).ok()
}

/// Result of [`MessagesSocket::fetch_app_state`]: mutations per collection.
pub type AppStateMutations = HashMap<WaPatchName, Vec<ChatMutation>>;

impl MessagesSocket {
    /// Stored app state (version + LT hash) of a collection, if any.
    pub async fn get_app_state_version(&self, name: WaPatchName) -> Option<LtHashState> {
        let id = name.as_str().to_string();
        let map = self
            .auth
            .get_keys(APP_STATE_SYNC_VERSION_KEY, std::slice::from_ref(&id))
            .await;
        let value = map.get(&id)?.clone()?;
        serde_json::from_value(value).ok()
    }

    /// Persists the app state of a collection.
    pub async fn set_app_state_version(
        &self,
        name: WaPatchName,
        state: &LtHashState,
    ) -> Result<(), AppStateError> {
        let mut entries: HashMap<String, Option<Value>> = HashMap::new();
        entries.insert(
            name.as_str().to_string(),
            Some(serde_json::to_value(state)?),
        );
        let mut batch = HashMap::new();
        batch.insert(APP_STATE_SYNC_VERSION_KEY.to_string(), entries);
        self.auth.set_keys(batch).await?;
        Ok(())
    }

    async fn fetch_app_state_inner(
        &self,
        name: WaPatchName,
        full_sync: bool,
    ) -> Result<Vec<ChatMutation>, AppStateError> {
        let stored = if full_sync {
            None
        } else {
            self.get_app_state_version(name).await
        };
        let minimum_version = stored.as_ref().map(|s| s.version);
        let mut state = stored.unwrap_or_else(new_lt_hash_state);
        let opts = MediaDownloadOptions::default();
        let auth: &MultiFileAuthState = &self.auth;
        let mut key_fn = |id: String| load_app_state_sync_key(auth, id);
        let mut all = Vec::new();

        loop {
            let before = state.version;
            let node = build_app_state_fetch_node(name, state.version, state.version == 0);
            let res = self.socket.query(node, None).await?;
            let mut extracted = extract_syncd_patches(&res, &opts).await?;
            let Some(mut col) = extracted.remove(&name) else {
                break;
            };

            if let Some(snapshot) = col.snapshot.as_ref() {
                let r =
                    decode_syncd_snapshot(name, snapshot, &mut key_fn, minimum_version, true)
                        .await?;
                state = r.state;
                all.extend(r.mutation_map.into_values());
            }
            if !col.patches.is_empty() {
                let r = decode_patches(
                    name,
                    &mut col.patches,
                    &state,
                    &mut key_fn,
                    &opts,
                    minimum_version,
                    true,
                )
                .await?;
                state = r.state;
                all.extend(r.mutation_map.into_values());
            }

            self.set_app_state_version(name, &state).await?;
            if !col.has_more_patches || state.version == before {
                break;
            }
        }
        Ok(all)
    }

    /// whatsmeow `FetchAppState` / Baileys `resyncAppState`: pulls the given
    /// collections (all when `names` is empty), applies snapshot + patches,
    /// persists the new version/hash and returns the decoded mutations.
    ///
    /// With `full_sync` the stored state is ignored and a snapshot is requested;
    /// all mutations are returned. Otherwise only mutations newer than the
    /// stored version are returned.
    pub async fn fetch_app_state(
        &self,
        names: &[WaPatchName],
        full_sync: bool,
    ) -> Result<AppStateMutations, AppStateError> {
        let _guard = APP_STATE_LOCK.lock().await;
        let names: &[WaPatchName] = if names.is_empty() {
            &WaPatchName::ALL
        } else {
            names
        };
        let mut out = HashMap::new();
        for &name in names {
            let muts = self.fetch_app_state_inner(name, full_sync).await?;
            out.insert(name, muts);
        }
        Ok(out)
    }

    /// Resyncs every collection and converts the mutations to
    /// [`SyncActionEvent`]s (contacts, mute, archive, pin, ...).
    pub async fn resync_app_state(
        &self,
        full_sync: bool,
    ) -> Result<Vec<SyncActionEvent>, AppStateError> {
        let creds = self.socket.creds().await;
        let me_name = creds.me.as_ref().and_then(|m| m.name.clone());
        let unarchive = creds.account_settings.unarchive_chats;
        let result = self.fetch_app_state(&[], full_sync).await?;
        let mut events = Vec::new();
        for name in WaPatchName::ALL {
            if let Some(muts) = result.get(&name) {
                for m in muts {
                    events.extend(process_sync_action(
                        m,
                        me_name.as_deref(),
                        full_sync,
                        unarchive,
                    ));
                }
            }
        }
        Ok(events)
    }

    async fn send_app_state_patch_locked(
        &self,
        patch: &WaPatchCreate,
    ) -> Result<(), AppStateError> {
        let name = patch.patch_type;
        let creds = self.socket.creds().await;
        let key_id = creds
            .my_app_state_key_id
            .clone()
            .filter(|s| !s.is_empty())
            .ok_or(AppStateError::NoSyncKey)?;

        let mut retried = false;
        loop {
            let initial = match self.get_app_state_version(name).await {
                Some(s) => s,
                None => {
                    self.fetch_app_state_inner(name, true).await?;
                    self.get_app_state_version(name)
                        .await
                        .unwrap_or_else(new_lt_hash_state)
                }
            };
            let auth: &MultiFileAuthState = &self.auth;
            let encoded = encode_syncd_patch(patch.clone(), &key_id, &initial, |id: String| {
                load_app_state_sync_key(auth, id)
            })
            .await?;
            let node = build_app_state_patch_node(name, initial.version, &encoded.patch);
            let outcome = match self.socket.query(node, None).await {
                Ok(res) => parse_app_state_patch_response(&res),
                Err(e) => Err(AppStateError::Socket(e)),
            };
            match outcome {
                Ok(()) => {
                    self.set_app_state_version(name, &encoded.state).await?;
                    return Ok(());
                }
                Err(AppStateError::Server { code: 409, .. }) if !retried => {
                    retried = true;
                    self.fetch_app_state_inner(name, false).await?;
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// whatsmeow `SendAppState` / Baileys `appPatch`: encodes, uploads and stores
    /// the new collection state. Performs an initial sync of the collection when
    /// nothing is stored and one resync + retry on a 409 conflict.
    pub async fn send_app_state_patch(&self, patch: WaPatchCreate) -> Result<(), AppStateError> {
        let _guard = APP_STATE_LOCK.lock().await;
        self.send_app_state_patch_locked(&patch).await
    }

    /// Baileys `chatModify`: builds and sends the patch for any [`ChatModification`].
    pub async fn chat_modify(
        &self,
        jid: &str,
        modification: ChatModification,
    ) -> Result<(), AppStateError> {
        let patch = chat_modification_to_app_patch(modification, jid)?;
        self.send_app_state_patch(patch).await
    }

    pub async fn archive_chat(
        &self,
        jid: &str,
        archive: bool,
        last_messages: LastMessageList,
    ) -> Result<(), AppStateError> {
        self.send_app_state_patch(build_archive_patch(jid, archive, last_messages)?)
            .await
    }

    pub async fn pin_chat(&self, jid: &str, pin: bool) -> Result<(), AppStateError> {
        self.send_app_state_patch(build_pin_patch(jid, pin)?).await
    }

    /// Mutes until the absolute unix-ms time `until_ms`; `None` unmutes.
    pub async fn mute_chat(&self, jid: &str, until_ms: Option<i64>) -> Result<(), AppStateError> {
        self.send_app_state_patch(build_mute_patch(jid, until_ms)?)
            .await
    }

    /// Mutes for `duration_ms` from now.
    pub async fn mute_chat_for(&self, jid: &str, duration_ms: i64) -> Result<(), AppStateError> {
        let until = crate::utils::generics::now_millis() as i64 + duration_ms;
        self.mute_chat(jid, Some(until)).await
    }

    /// Mutes forever (`mute_end_timestamp = -1`).
    pub async fn mute_chat_forever(&self, jid: &str) -> Result<(), AppStateError> {
        self.mute_chat(jid, Some(-1)).await
    }

    pub async fn star_messages(
        &self,
        jid: &str,
        messages: Vec<StarMessageTarget>,
        star: bool,
    ) -> Result<(), AppStateError> {
        self.send_app_state_patch(build_star_patch(jid, messages, star)?)
            .await
    }

    /// App-state level mark read / unread of a whole chat (whatsmeow
    /// `BuildMarkChatAsRead`). For per-message read receipts see
    /// [`MessagesSocket::mark_read`].
    pub async fn mark_chat_as_read(
        &self,
        jid: &str,
        read: bool,
        last_messages: Vec<SyncActionMessage>,
    ) -> Result<(), AppStateError> {
        self.send_app_state_patch(build_mark_chat_as_read_patch(
            jid,
            read,
            LastMessageList::Messages(last_messages),
        )?)
        .await
    }

    pub async fn delete_message_for_me(
        &self,
        jid: &str,
        key: WaMessageKey,
        timestamp: i64,
        delete_media: bool,
    ) -> Result<(), AppStateError> {
        self.send_app_state_patch(build_delete_for_me_patch(jid, key, timestamp, delete_media)?)
            .await
    }

    pub async fn clear_chat(
        &self,
        jid: &str,
        last_messages: LastMessageList,
    ) -> Result<(), AppStateError> {
        self.send_app_state_patch(build_clear_chat_patch(jid, last_messages)?)
            .await
    }

    pub async fn delete_chat(
        &self,
        jid: &str,
        last_messages: LastMessageList,
    ) -> Result<(), AppStateError> {
        self.send_app_state_patch(build_delete_chat_patch(jid, last_messages)?)
            .await
    }

    pub async fn label_chat(
        &self,
        jid: &str,
        label_id: &str,
        labeled: bool,
    ) -> Result<(), AppStateError> {
        self.send_app_state_patch(build_label_chat_patch(jid, label_id, labeled)?)
            .await
    }

    pub async fn label_message(
        &self,
        jid: &str,
        message_id: &str,
        label_id: &str,
        labeled: bool,
    ) -> Result<(), AppStateError> {
        self.send_app_state_patch(build_label_message_patch(jid, message_id, label_id, labeled)?)
            .await
    }
}

/// Stamps `version` on a patch (the server includes it on downloaded patches;
/// MAC validation needs it). Useful for local verification.
pub fn with_patch_version(mut patch: SyncdPatch, version: u64) -> SyncdPatch {
    patch.version = Some(SyncdVersion {
        version: Some(version),
    });
    patch
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::chat_utils::{decode_syncd_patch, expand_app_state_keys};

    fn star_target() -> StarMessageTarget {
        StarMessageTarget {
            id: "MSG1".to_string(),
            from_me: true,
        }
    }

    #[test]
    fn fetch_and_patch_node_shapes() {
        let n = build_app_state_fetch_node(WaPatchName::RegularLow, 5, false);
        assert_eq!(n.tag, "iq");
        assert_eq!(n.attrs.get("xmlns").unwrap(), "w:sync:app:state");
        assert_eq!(n.attrs.get("type").unwrap(), "set");
        let sync = get_binary_node_child(Some(&n), "sync").unwrap();
        let col = get_binary_node_child(Some(sync), "collection").unwrap();
        assert_eq!(col.attrs.get("name").unwrap(), "regular_low");
        assert_eq!(col.attrs.get("version").unwrap(), "5");
        assert_eq!(col.attrs.get("return_snapshot").unwrap(), "false");

        let patch = SyncdPatch::default();
        let n = build_app_state_patch_node(WaPatchName::Regular, 9, &patch);
        let sync = get_binary_node_child(Some(&n), "sync").unwrap();
        let col = get_binary_node_child(Some(sync), "collection").unwrap();
        assert_eq!(col.attrs.get("version").unwrap(), "9");
        assert_eq!(col.attrs.get("return_snapshot").unwrap(), "false");
        let p = get_binary_node_child(Some(col), "patch").unwrap();
        assert!(matches!(p.content, Some(BinaryNodeData::Bytes(_))));
    }

    #[test]
    fn patch_response_parsing() {
        let ok = BinaryNode {
            tag: "iq".to_string(),
            attrs: BinaryNodeAttributes::new(),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: "sync".to_string(),
                attrs: BinaryNodeAttributes::new(),
                content: Some(BinaryNodeData::List(vec![BinaryNode {
                    tag: "collection".to_string(),
                    attrs: BinaryNodeAttributes::from([("name".to_string(), "regular".to_string())]),
                    content: None,
                }])),
            }])),
        };
        assert!(parse_app_state_patch_response(&ok).is_ok());

        let conflict = BinaryNode {
            tag: "iq".to_string(),
            attrs: BinaryNodeAttributes::new(),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: "sync".to_string(),
                attrs: BinaryNodeAttributes::new(),
                content: Some(BinaryNodeData::List(vec![BinaryNode {
                    tag: "collection".to_string(),
                    attrs: BinaryNodeAttributes::from([
                        ("type".to_string(), "error".to_string()),
                        ("code".to_string(), "409".to_string()),
                    ]),
                    content: None,
                }])),
            }])),
        };
        assert!(matches!(
            parse_app_state_patch_response(&conflict),
            Err(AppStateError::Server { code: 409, .. })
        ));
    }

    #[test]
    fn builders_produce_expected_indexes() {
        let p = build_pin_patch("123@s.whatsapp.net", true).unwrap();
        assert_eq!(p.index, vec!["pin_v1", "123@s.whatsapp.net"]);
        assert_eq!(p.patch_type, WaPatchName::RegularLow);
        assert!(p.sync_action.pin_action.unwrap().pinned.unwrap());

        let m = build_mute_patch("123@s.whatsapp.net", Some(-1)).unwrap();
        assert_eq!(m.index, vec!["mute", "123@s.whatsapp.net"]);
        assert_eq!(m.patch_type, WaPatchName::RegularHigh);
        let ma = m.sync_action.mute_action.unwrap();
        assert_eq!(ma.muted, Some(true));
        assert_eq!(ma.mute_end_timestamp, Some(-1));
        let un = build_mute_patch("123@s.whatsapp.net", None).unwrap();
        assert_eq!(un.sync_action.mute_action.unwrap().muted, Some(false));

        let s = build_star_patch("123@s.whatsapp.net", vec![star_target()], true).unwrap();
        assert_eq!(s.index[0], "star");
        assert_eq!(s.index[2], "MSG1");
        assert_eq!(s.index[3], "1");
        assert!(build_star_patch("123@s.whatsapp.net", vec![], true).is_err());

        let d = build_delete_for_me_patch(
            "123@s.whatsapp.net",
            WaMessageKey {
                id: Some("X".to_string()),
                from_me: Some(false),
                ..Default::default()
            },
            1700000000,
            true,
        )
        .unwrap();
        assert_eq!(d.index[0], "deleteMessageForMe");
        assert_eq!(d.index[3], "0");

        let l = build_label_chat_patch("123@s.whatsapp.net", "7", true).unwrap();
        assert_eq!(l.index.len(), 3);
        assert_eq!(l.index[1], "7");
        let lm = build_label_message_patch("123@s.whatsapp.net", "MSG", "7", false).unwrap();
        assert_eq!(lm.index.len(), 6);
        assert!(!lm.sync_action.label_association_action.unwrap().labeled.unwrap());

        let a = build_archive_patch(
            "123@s.whatsapp.net",
            true,
            LastMessageList::Range(Default::default()),
        )
        .unwrap();
        assert_eq!(a.index[0], "archive");
    }

    #[tokio::test]
    async fn encoded_patch_decodes_with_same_key() {
        let key_data = AppStateSyncKeyData {
            key_data: Some(vec![5u8; 32]),
            ..Default::default()
        };
        let key_id_bytes = vec![0xAA, 0xBB, 0xCC];
        let key_id = BASE64.encode(&key_id_bytes);
        let patch = build_pin_patch("123@s.whatsapp.net", true).unwrap();
        let initial = new_lt_hash_state();

        let kd = key_data.clone();
        let encoded = encode_syncd_patch(patch.clone(), &key_id, &initial, move |_| {
            let kd = kd.clone();
            async move { Some(kd) }
        })
        .await
        .unwrap();
        assert_eq!(encoded.state.version, 1);

        let wire = with_patch_version(encoded.patch.clone(), encoded.state.version);
        // protobuf roundtrip like it would go over the wire
        let wire = SyncdPatch::decode(wire.encode_to_vec().as_slice()).unwrap();
        let mut seen = Vec::new();
        let kd = key_data.clone();
        let (hash, _map) = decode_syncd_patch(
            &wire,
            patch.patch_type,
            &initial,
            move |_| {
                let kd = kd.clone();
                async move { Some(kd) }
            },
            |m| seen.push(m),
            true,
        )
        .await
        .unwrap();
        assert_eq!(hash, encoded.state.hash);
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].index, vec!["pin_v1", "123@s.whatsapp.net"]);
        let _ = expand_app_state_keys(&[5u8; 32]).unwrap();

        // state survives json storage
        let json = serde_json::to_value(&encoded.state).unwrap();
        let back: LtHashState = serde_json::from_value(json).unwrap();
        assert_eq!(back, encoded.state);
    }
}
