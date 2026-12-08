use super::groups::extract_group_metadata;
use super::messages_send::{
    MessageReceiptType, MessageRelayOptions, MessagesSendError, MessagesSocket, RetryParticipant,
};
use super::chats::parse_presence_update;
use super::socket::SocketError;
use crate::defaults::{
    DEFAULT_MAX_MSG_RETRY_COUNT, KEY_BUNDLE_TYPE, MIN_PREKEY_COUNT, STATUS_EXPIRY_SECONDS,
};
use crate::proto::message::{protocol_message, ProtocolMessage};
use crate::proto::{web_message_info, AdvSignedDeviceIdentity, Message};
use crate::types::{LidMapping, PresenceUpdate, SocketEvent, WaMessage, WaMessageKey};
use crate::utils::messages_media::MediaDownloadOptions;
use crate::utils::process_message::{process_message, ProcessMessageEvent};
use crate::utils::normalize_message_content;
use crate::utils::{
    build_ack_stanza, decode_message_node, decrypt_message_node, encode_big_endian,
    encode_signed_device_identity, extract_addressing_context,
    extract_e2e_session_from_retry_receipt, get_next_pre_keys, get_next_pre_keys_node,
    unix_timestamp_seconds, xmpp_pre_key, xmpp_signed_pre_key, CryptoError, DecodeMessageError,
    NackReason, SignalUtilsError, MISSING_KEYS_ERROR_TEXT, NO_MESSAGE_FOUND_ERROR_TEXT,
};
use crate::wa_binary::{
    are_jids_same_user, get_all_binary_node_children, get_binary_node_child,
    get_binary_node_child_string, get_binary_node_child_uint, get_binary_node_children,
    is_jid_group, is_jid_newsletter, is_jid_status_broadcast, is_lid_user, is_pn_user, jid_decode,
    jid_normalized_user, BinaryNode, BinaryNodeAttributes, BinaryNodeData, S_WHATSAPP_NET,
};
use prost::Message as ProstMessage;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::{broadcast, mpsc, Mutex as AsyncMutex};

#[derive(Debug, Error)]
pub enum MessagesRecvError {
    #[error("socket error: {0}")]
    Socket(#[from] SocketError),
    #[error("messages send error: {0}")]
    MessagesSend(#[from] MessagesSendError),
    #[error("decode message error: {0}")]
    DecodeMessage(#[from] DecodeMessageError),
    #[error("signal utils error: {0}")]
    SignalUtils(#[from] SignalUtilsError),
    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("not authenticated")]
    NotAuthenticated,
    #[error("missing call info in call node")]
    MissingCallInfo,
    #[error("invalid buffer in link code companion reg")]
    InvalidLinkCodeBuffer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaCallEvent {
    pub chat_id: String,
    pub from: String,
    pub caller_pn: Option<String>,
    pub id: String,
    pub timestamp_secs: u64,
    pub offline: bool,
    pub status: String,
    pub is_video: bool,
    pub is_group: bool,
    pub group_jid: Option<String>,
    pub latency_ms: Option<u64>,
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum RecvEvent {
    MessageUpsert {
        message: WaMessage,
        is_offline: bool,
    },
    MessageStatusUpdate {
        key: WaMessageKey,
        status: i32,
        timestamp: Option<u64>,
    },
    MessageReceiptUpdate {
        key: WaMessageKey,
        user_jid: String,
        status: i32,
        timestamp: Option<u64>,
    },
    Call(WaCallEvent),
    MessageAck {
        key: WaMessageKey,
        status: i32,
        timestamp: Option<u64>,
        phash: Option<String>,
    },
    BadAck {
        key: WaMessageKey,
        error: String,
    },
    /// Event produced by automatic `process_message` (revokes, edits, reactions, app-state key
    /// shares, history, group stub events, ...). `ProcessMessageEvent::MessageUpsert` is never
    /// wrapped here: it is already delivered as [`RecvEvent::MessageUpsert`].
    Processed(ProcessMessageEvent),
    /// Presence (`presence`) or chat state (`chatstate`, typing/recording) update.
    PresenceUpdate(PresenceUpdate),
}

/// Cheap check: does `process_message` produce anything for this message besides the upsert?
pub fn needs_processing(msg: &WaMessage) -> bool {
    if msg.message_stub_type.is_some() {
        return true;
    }
    let Some(content) = msg.message.as_ref().map(normalize_message_content) else {
        return false;
    };
    content.protocol_message.is_some()
        || content.reaction_message.is_some()
        || content.enc_event_response_message.is_some()
}

pub fn get_status_from_receipt_type(receipt_type: Option<&str>) -> Option<i32> {
    match receipt_type {
        None => Some(web_message_info::Status::DeliveryAck as i32),
        Some("read") | Some("read-self") => Some(web_message_info::Status::Read as i32),
        Some("played") | Some("played-self") => Some(web_message_info::Status::Played as i32),
        Some("sender") => Some(web_message_info::Status::ServerAck as i32),
        _ => None,
    }
}

pub fn get_call_status_from_node(node: &BinaryNode) -> String {
    match node.tag.as_str() {
        "offer" | "offer_notice" => "offer".to_string(),
        "terminate" => {
            if node.attrs.get("reason").map(|s| s.as_str()) == Some("timeout") {
                "timeout".to_string()
            } else {
                "terminate".to_string()
            }
        }
        "reject" => "reject".to_string(),
        "accept" => "accept".to_string(),
        other => other.to_string(),
    }
}

pub fn parse_call_event(node: &BinaryNode) -> Result<WaCallEvent, MessagesRecvError> {
    let info_child = get_all_binary_node_children(node)
        .first()
        .ok_or(MessagesRecvError::MissingCallInfo)?;

    let status = get_call_status_from_node(info_child);
    let call_id = info_child
        .attrs
        .get("call-id")
        .cloned()
        .unwrap_or_default();
    let from = info_child
        .attrs
        .get("from")
        .or_else(|| info_child.attrs.get("call-creator"))
        .cloned()
        .unwrap_or_default();

    let latency_ms = if status == "relaylatency" {
        info_child
            .attrs
            .get("latency")
            .or_else(|| info_child.attrs.get("latency_ms"))
            .or_else(|| info_child.attrs.get("latency-ms"))
            .and_then(|v| v.parse::<u64>().ok())
    } else {
        None
    };

    let is_video = get_binary_node_child(Some(info_child), "video").is_some();
    let group_jid = info_child.attrs.get("group-jid").cloned();
    let is_group = info_child.attrs.get("type").map(|s| s.as_str()) == Some("group")
        || group_jid.is_some();

    Ok(WaCallEvent {
        chat_id: node.attrs.get("from").cloned().unwrap_or_default(),
        from,
        caller_pn: info_child.attrs.get("caller_pn").cloned(),
        id: call_id,
        timestamp_secs: node
            .attrs
            .get("t")
            .and_then(|t| t.parse::<u64>().ok())
            .unwrap_or(0),
        offline: node.attrs.contains_key("offline"),
        status,
        is_video,
        is_group,
        group_jid,
        latency_ms,
    })
}

pub fn handle_group_notification_node(
    full_node: &BinaryNode,
    child: &BinaryNode,
    msg: &mut WaMessage,
) {
    let acting_participant_lid = full_node.attrs.get("participant").cloned();
    let acting_participant_pn = full_node.attrs.get("participant_pn").cloned();

    let affected_participant_lid = get_binary_node_child(Some(child), "participant")
        .and_then(|p| p.attrs.get("jid").cloned())
        .or_else(|| acting_participant_lid.clone());
    let affected_participant_pn = get_binary_node_child(Some(child), "participant")
        .and_then(|p| p.attrs.get("phone_number").cloned())
        .or_else(|| acting_participant_pn.clone());

    match child.tag.as_str() {
        "create" => {
            if let Ok(metadata) = extract_group_metadata(child) {
                msg.message_stub_type = Some(web_message_info::StubType::GroupCreate as i32);
                msg.message_stub_parameters = vec![metadata.subject];
                msg.key.participant = metadata.owner;
                msg.key.participant_alt = metadata.owner_pn;
            }
        }
        "ephemeral" | "not_ephemeral" => {
            let expiration = child
                .attrs
                .get("expiration")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0);
            msg.message = Some(Message {
                protocol_message: Some(
                    ProtocolMessage {
                        r#type: Some(protocol_message::Type::EphemeralSetting as i32),
                        ephemeral_expiration: Some(expiration),
                        ..Default::default()
                    }
                    .into(),
                ),
                ..Default::default()
            });
        }
        "modify" => {
            let old_numbers: Vec<String> = get_binary_node_children(Some(child), "participant")
                .into_iter()
                .filter_map(|p| p.attrs.get("jid").cloned())
                .collect();
            msg.message_stub_parameters = old_numbers;
            msg.message_stub_type =
                Some(web_message_info::StubType::GroupParticipantChangeNumber as i32);
        }
        "promote" | "demote" | "remove" | "add" | "leave" => {
            let mut stub_type = match child.tag.as_str() {
                "promote" => web_message_info::StubType::GroupParticipantPromote as i32,
                "demote" => web_message_info::StubType::GroupParticipantDemote as i32,
                "remove" => web_message_info::StubType::GroupParticipantRemove as i32,
                "add" => web_message_info::StubType::GroupParticipantAdd as i32,
                _ => web_message_info::StubType::GroupParticipantLeave as i32,
            };

            let participants: Vec<serde_json::Value> =
                get_binary_node_children(Some(child), "participant")
                    .into_iter()
                    .filter_map(|p| {
                        let jid = p.attrs.get("jid")?.clone();
                        let phone_number = p
                            .attrs
                            .get("phone_number")
                            .filter(|pn| is_lid_user(Some(&jid)) && is_pn_user(Some(pn)))
                            .cloned();
                        let lid = p
                            .attrs
                            .get("lid")
                            .filter(|l| is_pn_user(Some(&jid)) && is_lid_user(Some(l)))
                            .cloned();
                        Some(serde_json::json!({
                            "id": jid,
                            "phoneNumber": phone_number,
                            "lid": lid,
                            "admin": p.attrs.get("type")
                        }))
                    })
                    .collect();

            if participants.len() == 1 && child.tag == "remove" {
                if let Some(first_id) = participants[0].get("id").and_then(|v| v.as_str()) {
                    if are_jids_same_user(Some(first_id), acting_participant_lid.as_deref())
                        || are_jids_same_user(Some(first_id), acting_participant_pn.as_deref())
                    {
                        stub_type = web_message_info::StubType::GroupParticipantLeave as i32;
                    }
                }
            }

            msg.message_stub_type = Some(stub_type);
            msg.message_stub_parameters = participants
                .into_iter()
                .map(|p| p.to_string())
                .collect();
        }
        "subject" => {
            msg.message_stub_type = Some(web_message_info::StubType::GroupChangeSubject as i32);
            if let Some(subj) = child.attrs.get("subject") {
                msg.message_stub_parameters = vec![subj.clone()];
            }
        }
        "description" => {
            msg.message_stub_type = Some(web_message_info::StubType::GroupChangeDescription as i32);
            if let Some(desc) = get_binary_node_child_string(Some(child), "body") {
                msg.message_stub_parameters = vec![desc];
            }
        }
        "announcement" | "not_announcement" => {
            msg.message_stub_type = Some(web_message_info::StubType::GroupChangeAnnounce as i32);
            msg.message_stub_parameters = vec![if child.tag == "announcement" {
                "on".to_string()
            } else {
                "off".to_string()
            }];
        }
        "locked" | "unlocked" => {
            msg.message_stub_type = Some(web_message_info::StubType::GroupChangeRestrict as i32);
            msg.message_stub_parameters = vec![if child.tag == "locked" {
                "on".to_string()
            } else {
                "off".to_string()
            }];
        }
        "invite" => {
            msg.message_stub_type = Some(web_message_info::StubType::GroupChangeInviteLink as i32);
            if let Some(code) = child.attrs.get("code") {
                msg.message_stub_parameters = vec![code.clone()];
            }
        }
        "member_add_mode" => {
            if let Some(mode) = match &child.content {
                Some(BinaryNodeData::String(s)) => Some(s.clone()),
                Some(BinaryNodeData::Bytes(b)) => Some(String::from_utf8_lossy(b).into_owned()),
                _ => None,
            } {
                msg.message_stub_type = Some(web_message_info::StubType::GroupMemberAddMode as i32);
                msg.message_stub_parameters = vec![mode];
            }
        }
        "membership_approval_mode" => {
            if let Some(group_join) = get_binary_node_child(Some(child), "group_join") {
                if let Some(state) = group_join.attrs.get("state") {
                    msg.message_stub_type =
                        Some(web_message_info::StubType::GroupMembershipJoinApprovalMode as i32);
                    msg.message_stub_parameters = vec![state.clone()];
                }
            }
        }
        "created_membership_requests" => {
            msg.message_stub_type = Some(
                web_message_info::StubType::GroupMembershipJoinApprovalRequestNonAdminAdd as i32,
            );
            let mut params = vec![
                serde_json::json!({
                    "lid": affected_participant_lid,
                    "pn": affected_participant_pn
                })
                .to_string(),
                "created".to_string(),
            ];
            if let Some(method) = child.attrs.get("request_method") {
                params.push(method.clone());
            }
            msg.message_stub_parameters = params;
        }
        "revoked_membership_requests" => {
            let is_denied = are_jids_same_user(
                affected_participant_lid.as_deref(),
                acting_participant_lid.as_deref(),
            );
            msg.message_stub_type = Some(
                web_message_info::StubType::GroupMembershipJoinApprovalRequestNonAdminAdd as i32,
            );
            msg.message_stub_parameters = vec![
                serde_json::json!({
                    "lid": affected_participant_lid,
                    "pn": affected_participant_pn
                })
                .to_string(),
                if is_denied {
                    "revoked".to_string()
                } else {
                    "rejected".to_string()
                },
            ];
        }
        _ => {}
    }
}

/// Capacity of the [`RecvEvent`] broadcast channel.
pub const RECV_EVENT_CHANNEL_CAPACITY: usize = 8192;
/// Retry receipts with a higher retry count are ignored (matches WhatsApp Web / whatsmeow).
const MAX_RETRY_RESENDS: u32 = 5;
/// Maximum number of `(message id, participant)` entries tracked by [`RetryResendTracker`].
const RETRY_TRACKER_CAPACITY: usize = 4096;
/// How long a [`RetryResendTracker`] entry is remembered.
const RETRY_TRACKER_TTL: std::time::Duration = std::time::Duration::from_secs(15 * 60);

struct RetryTrackEntry {
    first_seen: std::time::Instant,
    resends: u32,
    in_flight: bool,
}

/// Local, peer-independent bookkeeping of retry resends per `(message id, participant)`:
/// caps the number of resends and dedupes jobs that are still running.
#[derive(Default)]
struct RetryResendTracker {
    entries: HashMap<String, RetryTrackEntry>,
}

impl RetryResendTracker {
    fn key(message_id: &str, participant: &str) -> String {
        format!("{message_id}\u{0}{participant}")
    }

    /// Registers a resend attempt. Returns the `count` to send (`max(peer, local)`), or `None`
    /// when the local cap is reached or a job for the same key is already running.
    fn try_begin(
        &mut self,
        key: &str,
        peer_count: u32,
        max_resends: u32,
        now: std::time::Instant,
    ) -> Option<u32> {
        self.entries
            .retain(|_, e| e.in_flight || now.duration_since(e.first_seen) < RETRY_TRACKER_TTL);
        if !self.entries.contains_key(key) && self.entries.len() >= RETRY_TRACKER_CAPACITY {
            let oldest = self
                .entries
                .iter()
                .filter(|(_, e)| !e.in_flight)
                .min_by_key(|(_, e)| e.first_seen)
                .map(|(k, _)| k.clone());
            let k = oldest?;
            self.entries.remove(&k);
        }
        let entry = self
            .entries
            .entry(key.to_string())
            .or_insert_with(|| RetryTrackEntry {
                first_seen: now,
                resends: 0,
                in_flight: false,
            });
        if entry.in_flight || entry.resends >= max_resends {
            return None;
        }
        entry.resends += 1;
        entry.in_flight = true;
        Some(peer_count.max(entry.resends))
    }

    fn finish(&mut self, key: &str) {
        if let Some(e) = self.entries.get_mut(key) {
            e.in_flight = false;
        }
    }
}

/// Clears the in-flight flag of a tracker entry when the retry job ends (even on panic).
struct RetryInflightGuard {
    tracker: Arc<std::sync::Mutex<RetryResendTracker>>,
    key: String,
}

impl Drop for RetryInflightGuard {
    fn drop(&mut self) {
        if let Ok(mut t) = self.tracker.lock() {
            t.finish(&self.key);
        }
    }
}

/// Whether a `w:gp2` notification child (by tag) can change the participant list, addressing
/// mode or ephemeral setting that [`MessagesSocket`] caches for group sends.
pub fn group_notification_changes_participants(tag: &str) -> bool {
    !matches!(
        tag,
        "subject"
            | "description"
            | "announcement"
            | "not_announcement"
            | "locked"
            | "unlocked"
            | "invite"
            | "membership_approval_mode"
            | "created_membership_requests"
            | "revoked_membership_requests"
    )
}

/// Whether two JIDs (PN or LID, any device) belong to the same account. When one side is a
/// LID and the other a phone number, the LID is resolved through the LID↔PN mapping store;
/// an unknown mapping counts as a mismatch.
async fn same_account(messages: &MessagesSocket, a: &str, b: &str) -> bool {
    if jid_decode(a).is_none() || jid_decode(b).is_none() {
        return false;
    }
    if are_jids_same_user(Some(a), Some(b)) {
        return true;
    }
    let (lid, pn) = match (is_lid_user(Some(a)), is_lid_user(Some(b))) {
        (true, false) => (a, b),
        (false, true) => (b, a),
        _ => return false,
    };
    let lid_user = jid_normalized_user(Some(lid));
    match messages
        .signal_repository
        .lid_mapping
        .get_pn_for_lid(&lid_user)
        .await
    {
        Some(mapped_pn) => are_jids_same_user(Some(&mapped_pn), Some(pn)),
        None => false,
    }
}

struct RetryJob {
    chat_hint: Option<String>,
    participant: String,
    message_id: String,
    count: u32,
    bundle: Option<crate::types::E2ESession>,
    registration_id: Option<u64>,
}

/// Answers a retry receipt: refreshes the session with the retrying device and re-sends the
/// original message (from the recent-sent cache) encrypted for that device only.
async fn handle_retry_job(
    messages: Arc<MessagesSocket>,
    job: RetryJob,
) -> Result<(), MessagesSendError> {
    let Some((chat, msg)) = messages.get_recent_sent_message(&job.message_id) else {
        return Ok(());
    };
    let is_group_or_status = is_jid_group(Some(&chat)) || is_jid_status_broadcast(&chat);
    // The receipt must refer to the chat we actually sent this message to.
    if let Some(hint) = job.chat_hint.as_deref() {
        let consistent = if is_group_or_status {
            hint == chat
        } else {
            same_account(&messages, hint, &chat).await
        };
        if !consistent {
            return Ok(());
        }
    }
    // In a 1:1 chat only the recipient's devices or our own devices may ask for a resend.
    if !is_group_or_status {
        let is_own_device = messages.socket.me_jids().is_some_and(|me| {
            are_jids_same_user(Some(&job.participant), Some(&me.id))
                || me
                    .lid
                    .as_deref()
                    .is_some_and(|lid| are_jids_same_user(Some(&job.participant), Some(lid)))
        });
        if !is_own_device && !same_account(&messages, &job.participant, &chat).await {
            return Ok(());
        }
    }

    // In a group, the retrying device must belong to a cached participant (when we have a cache).
    if is_jid_group(Some(&chat)) {
        if let Some(cached) = messages.socket.group_cache().get(&chat) {
            let mut is_member = cached
                .participants
                .iter()
                .any(|p| are_jids_same_user(Some(&job.participant), Some(p)));
            if !is_member {
                for p in &cached.participants {
                    if same_account(&messages, &job.participant, p).await {
                        is_member = true;
                        break;
                    }
                }
            }
            if !is_member {
                return Ok(());
            }
        }
    }

    let repo = &messages.signal_repository;
    if let Some(bundle) = &job.bundle {
        let _ = repo.inject_e2e_session(&job.participant, bundle).await;
    } else {
        if let Some(received_reg_id) = job.registration_id {
            if let Some(info) = repo.get_session_info(&job.participant).await {
                if info.registration_id != 0 && u64::from(info.registration_id) != received_reg_id {
                    let _ = repo
                        .delete_session(std::slice::from_ref(&job.participant))
                        .await;
                }
            }
        }
        if !repo.validate_session(&job.participant).await.exists {
            messages
                .assert_sessions(std::slice::from_ref(&job.participant), true)
                .await?;
        }
    }

    messages
        .relay_message(
            &chat,
            &msg,
            MessageRelayOptions {
                message_id: Some(job.message_id),
                participant: Some(RetryParticipant {
                    jid: job.participant,
                    count: job.count,
                }),
                ..Default::default()
            },
        )
        .await?;
    Ok(())
}

fn worker_index(key: Option<&str>, workers: usize) -> usize {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    key.unwrap_or("").hash(&mut h);
    (h.finish() % workers as u64) as usize
}

pub struct MessagesRecvSocket {
    pub messages: Arc<MessagesSocket>,
    retry_counts: AsyncMutex<HashMap<String, u32>>,
    retry_tracker: Arc<std::sync::Mutex<RetryResendTracker>>,
    max_msg_retry_count: u32,
    send_active_receipts: AtomicBool,
    process_messages: AtomicBool,
    process_history: AtomicBool,
    events_tx: broadcast::Sender<RecvEvent>,
}

impl MessagesRecvSocket {
    pub fn new(messages: Arc<MessagesSocket>) -> Self {
        let (events_tx, _) = broadcast::channel(RECV_EVENT_CHANNEL_CAPACITY);
        Self {
            messages,
            retry_counts: AsyncMutex::new(HashMap::new()),
            retry_tracker: Arc::new(std::sync::Mutex::new(RetryResendTracker::default())),
            max_msg_retry_count: DEFAULT_MAX_MSG_RETRY_COUNT,
            send_active_receipts: AtomicBool::new(false),
            process_messages: AtomicBool::new(true),
            process_history: AtomicBool::new(false),
            events_tx,
        }
    }

    /// Enables/disables automatic `process_message` on received messages (default: enabled).
    pub fn set_process_messages(&self, enabled: bool) {
        self.process_messages.store(enabled, Ordering::SeqCst);
    }

    /// Enables/disables downloading and processing of history sync notifications
    /// (default: disabled).
    pub fn set_process_history(&self, enabled: bool) {
        self.process_history.store(enabled, Ordering::SeqCst);
    }

    async fn run_process_message(&self, msg: &WaMessage) {
        let creds = self.messages.socket.creds().await;
        let messages = Arc::clone(&self.messages);
        let result = process_message(
            msg,
            self.process_history.load(Ordering::SeqCst),
            None,
            &creds,
            &self.messages.signal_repository,
            &self.messages.auth,
            &MediaDownloadOptions::default(),
            |key: WaMessageKey| {
                let messages = Arc::clone(&messages);
                async move {
                    let id = key.id?;
                    messages
                        .get_recent_sent_message(&id)
                        .map(|(_, m)| (*m).clone())
                }
            },
        )
        .await;
        match result {
            Ok(events) => {
                for event in events {
                    match event {
                        ProcessMessageEvent::MessageUpsert { .. } => {}
                        ProcessMessageEvent::CredsAppStateKeyUpdate(ref key_id) => {
                            let key_id = key_id.clone();
                            self.messages
                                .socket
                                .update_creds(|c| c.my_app_state_key_id = Some(key_id))
                                .await;
                            let _ = self.events_tx.send(RecvEvent::Processed(event));
                        }
                        other => {
                            let _ = self.events_tx.send(RecvEvent::Processed(other));
                        }
                    }
                }
            }
            Err(err) => eprintln!("[process_message] failed: {err}"),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<RecvEvent> {
        self.events_tx.subscribe()
    }

    /// Spawns an ordered, parallel node dispatcher.
    ///
    /// Every `SocketEvent::Node` from `rx` is routed to one of `workers` tasks by a hash of its
    /// `from` attribute, so nodes of the same chat are processed strictly in order while
    /// different chats run in parallel. Broadcast lag is logged and skipped; the task ends when
    /// the channel closes (the worker tasks then drain and stop).
    pub fn spawn_node_dispatcher(
        self: &Arc<Self>,
        mut rx: broadcast::Receiver<SocketEvent>,
        workers: usize,
    ) -> tokio::task::JoinHandle<()> {
        let workers = workers.max(1);
        let mut senders: Vec<mpsc::UnboundedSender<BinaryNode>> = Vec::with_capacity(workers);
        for _ in 0..workers {
            let (tx, mut wrx) = mpsc::unbounded_channel::<BinaryNode>();
            let this = Arc::clone(self);
            tokio::spawn(async move {
                while let Some(node) = wrx.recv().await {
                    // Run each node in its own task (awaited, so per-chat order is kept) so a
                    // panic is isolated and does not kill this worker.
                    let recv = Arc::clone(&this);
                    let tag = node.tag.clone();
                    let joined =
                        tokio::spawn(async move { recv.process_node(&node).await }).await;
                    match joined {
                        Ok(Ok(())) => {}
                        Ok(Err(err)) => {
                            eprintln!("[dispatch] process_node({tag}) failed: {err}");
                        }
                        Err(err) => {
                            eprintln!("[dispatch] process_node({tag}) panicked: {err}");
                        }
                    }
                }
            });
            senders.push(tx);
        }
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(SocketEvent::Node(node)) => {
                        let idx = worker_index(node.attrs.get("from").map(|s| s.as_str()), workers);
                        if senders[idx].send(node).is_err() {
                            eprintln!("[dispatch] worker {idx} channel closed, node dropped");
                        }
                    }
                    Ok(_) => {}
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        eprintln!("[dispatch] node stream lagged, skipped {n} events");
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        })
    }

    pub fn set_send_active_receipts(&self, active: bool) {
        self.send_active_receipts.store(active, Ordering::SeqCst);
    }

    pub async fn send_message_ack(
        &self,
        node: &BinaryNode,
        error_code: Option<u16>,
    ) -> Result<(), MessagesRecvError> {
        let me = self.messages.socket.me_jids();
        let me_id = me.as_ref().map(|m| m.id.as_str()).unwrap_or("");
        let stanza = build_ack_stanza(node, error_code, me_id);
        self.messages.socket.send_node(&stanza)?;
        Ok(())
    }

    pub async fn reject_call_fast(
        &self,
        call_id: &str,
        call_from: &str,
        call_creator: Option<&str>,
    ) -> Result<(), MessagesRecvError> {
        let me_id = self
            .messages
            .socket
            .me_jids()
            .map(|m| m.id)
            .ok_or(MessagesRecvError::NotAuthenticated)?;
        let creator = call_creator.unwrap_or(call_from);
        let stanza = BinaryNode {
            tag: "call".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("from".to_string(), me_id),
                ("to".to_string(), call_from.to_string()),
            ]),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: "reject".to_string(),
                attrs: BinaryNodeAttributes::from([
                    ("call-id".to_string(), call_id.to_string()),
                    ("call-creator".to_string(), creator.to_string()),
                    ("count".to_string(), "0".to_string()),
                ]),
                content: None,
            }])),
        };
        let _ = self.messages.socket.query(stanza, Some(2_000)).await;
        Ok(())
    }

    pub async fn terminate_call(&self, call_id: &str, to: &str) -> Result<(), MessagesRecvError> {
        let me_id = self
            .messages
            .socket
            .me_jids()
            .map(|m| m.id)
            .ok_or(MessagesRecvError::NotAuthenticated)?;
        let stanza = BinaryNode {
            tag: "call".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("from".to_string(), me_id),
                ("to".to_string(), to.to_string()),
            ]),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: "terminate".to_string(),
                attrs: BinaryNodeAttributes::from([
                    ("call-id".to_string(), call_id.to_string()),
                    ("reason".to_string(), "user_ended".to_string()),
                ]),
                content: None,
            }])),
        };
        let _ = self.messages.socket.query(stanza, Some(2_000)).await;
        Ok(())
    }

    pub async fn reject_call(
        &self,
        call_id: &str,
        call_from: &str,
    ) -> Result<(), MessagesRecvError> {
        let me_id = self
            .messages
            .socket
            .me_jids()
            .map(|m| m.id)
            .ok_or(MessagesRecvError::NotAuthenticated)?;

        let stanza = BinaryNode {
            tag: "call".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("from".to_string(), me_id),
                ("to".to_string(), call_from.to_string()),
            ]),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: "reject".to_string(),
                attrs: BinaryNodeAttributes::from([
                    ("call-id".to_string(), call_id.to_string()),
                    ("call-creator".to_string(), call_from.to_string()),
                    ("count".to_string(), "0".to_string()),
                ]),
                content: None,
            }])),
        };
        self.messages.socket.query(stanza, None).await?;
        Ok(())
    }

    pub async fn send_retry_request(
        &self,
        node: &BinaryNode,
        force_include_keys: bool,
    ) -> Result<(), MessagesRecvError> {
        let creds = self.messages.socket.creds().await;
        let me = creds
            .me
            .as_ref()
            .ok_or(MessagesRecvError::NotAuthenticated)?;
        let decoded = decode_message_node(node, &me.id, me.lid.as_deref().unwrap_or(""))?;
        let msg_id = decoded.full_message.key.id.clone().unwrap_or_default();
        let retry_key = format!(
            "{}:{}",
            msg_id,
            decoded
                .full_message
                .key
                .participant
                .as_deref()
                .unwrap_or("")
        );

        let retry_count = {
            let mut counts = self.retry_counts.lock().await;
            let count = counts.get(&retry_key).copied().unwrap_or(0);
            if count >= self.max_msg_retry_count {
                counts.remove(&retry_key);
                return Ok(());
            }
            let next = count + 1;
            counts.insert(retry_key, next);
            next
        };

        let mut receipt_attrs = BinaryNodeAttributes::from([
            ("id".to_string(), msg_id),
            ("type".to_string(), "retry".to_string()),
            (
                "to".to_string(),
                node.attrs.get("from").cloned().unwrap_or_default(),
            ),
        ]);
        if let Some(recipient) = node.attrs.get("recipient") {
            receipt_attrs.insert("recipient".to_string(), recipient.clone());
        }
        if let Some(participant) = node.attrs.get("participant") {
            receipt_attrs.insert("participant".to_string(), participant.clone());
        }

        let mut content = vec![
            BinaryNode {
                tag: "retry".to_string(),
                attrs: BinaryNodeAttributes::from([
                    ("count".to_string(), retry_count.to_string()),
                    (
                        "id".to_string(),
                        node.attrs.get("id").cloned().unwrap_or_default(),
                    ),
                    (
                        "t".to_string(),
                        node.attrs.get("t").cloned().unwrap_or_default(),
                    ),
                    ("v".to_string(), "1".to_string()),
                    ("error".to_string(), "0".to_string()),
                ]),
                content: None,
            },
            BinaryNode {
                tag: "registration".to_string(),
                attrs: BinaryNodeAttributes::new(),
                content: Some(BinaryNodeData::Bytes(encode_big_endian(
                    creds.registration_id,
                    4,
                ))),
            },
        ];

        if retry_count > 1 || force_include_keys {
            let next_prekeys = get_next_pre_keys(&self.messages.auth, 1).await?;
            if let Some((&key_id, key_pair)) = next_prekeys.pre_keys.iter().next() {
                let mut keys_children = vec![
                    BinaryNode {
                        tag: "type".to_string(),
                        attrs: BinaryNodeAttributes::new(),
                        content: Some(BinaryNodeData::Bytes(KEY_BUNDLE_TYPE.to_vec())),
                    },
                    BinaryNode {
                        tag: "identity".to_string(),
                        attrs: BinaryNodeAttributes::new(),
                        content: Some(BinaryNodeData::Bytes(
                            creds.signed_identity_key.public.clone(),
                        )),
                    },
                    xmpp_pre_key(key_pair, key_id),
                    xmpp_signed_pre_key(&creds.signed_pre_key),
                ];

                if let Some(account_bytes) = &creds.account {
                    if let Ok(account) = AdvSignedDeviceIdentity::decode(account_bytes.as_slice()) {
                        keys_children.push(BinaryNode {
                            tag: "device-identity".to_string(),
                            attrs: BinaryNodeAttributes::new(),
                            content: Some(BinaryNodeData::Bytes(encode_signed_device_identity(
                                &account, true,
                            ))),
                        });
                    }
                }

                content.push(BinaryNode {
                    tag: "keys".to_string(),
                    attrs: BinaryNodeAttributes::new(),
                    content: Some(BinaryNodeData::List(keys_children)),
                });
            }
        }

        let receipt = BinaryNode {
            tag: "receipt".to_string(),
            attrs: receipt_attrs,
            content: Some(BinaryNodeData::List(content)),
        };

        self.messages.socket.send_node(&receipt)?;
        Ok(())
    }

    pub async fn handle_message(&self, node: &BinaryNode) -> Result<(), MessagesRecvError> {
        if let Some(enc_node) = get_binary_node_child(Some(node), "enc") {
            if enc_node.attrs.get("type").map(|s| s.as_str()) == Some("msmsg") {
                self.send_message_ack(node, Some(NackReason::MissingMessageSecret as u16))
                    .await?;
                return Ok(());
            }
        }

        let me = self
            .messages
            .socket
            .me_jids()
            .ok_or(MessagesRecvError::NotAuthenticated)?;
        let me_lid = me.lid.as_deref().unwrap_or("");

        let decoded =
            decrypt_message_node(node, &me.id, me_lid, &self.messages.signal_repository).await?;
        let msg = decoded.full_message;

        if let Some(alt) = msg
            .key
            .participant_alt
            .as_deref()
            .or(msg.key.remote_jid_alt.as_deref())
        {
            if let (Some(alt_decoded), Some(primary)) = (
                jid_decode(alt),
                msg.key
                    .participant
                    .as_deref()
                    .or(msg.key.remote_jid.as_deref()),
            ) {
                if alt_decoded.server.as_str() == "lid" {
                    if self
                        .messages
                        .signal_repository
                        .lid_mapping
                        .get_pn_for_lid(alt)
                        .await
                        .is_none()
                    {
                        let _ = self
                            .messages
                            .signal_repository
                            .lid_mapping
                            .store_lid_pn_mappings(&[LidMapping {
                                lid: alt.to_string(),
                                pn: primary.to_string(),
                            }])
                            .await;
                        let _ = self
                            .messages
                            .signal_repository
                            .migrate_session(primary, alt)
                            .await;
                    }
                } else {
                    let _ = self
                        .messages
                        .signal_repository
                        .lid_mapping
                        .store_lid_pn_mappings(&[LidMapping {
                            lid: primary.to_string(),
                            pn: alt.to_string(),
                        }])
                        .await;
                    let _ = self
                        .messages
                        .signal_repository
                        .migrate_session(alt, primary)
                        .await;
                }
            }
        }

        let is_ciphertext_stub =
            msg.message_stub_type == Some(web_message_info::StubType::Ciphertext as i32);

        if is_ciphertext_stub && msg.category.as_deref() != Some("peer") {
            let first_param = msg.message_stub_parameters.first().map(|s| s.as_str());
            if first_param == Some(MISSING_KEYS_ERROR_TEXT) {
                self.send_message_ack(node, Some(NackReason::ParsingError as u16))
                    .await?;
                return Ok(());
            }
            if first_param == Some(NO_MESSAGE_FOUND_ERROR_TEXT) {
                self.send_message_ack(node, None).await?;
            } else {
                let is_expired_status = msg
                    .key
                    .remote_jid
                    .as_deref()
                    .is_some_and(is_jid_status_broadcast)
                    && unix_timestamp_seconds().saturating_sub(msg.message_timestamp.unwrap_or(0))
                        > u64::from(STATUS_EXPIRY_SECONDS);

                if is_expired_status {
                    self.send_message_ack(node, None).await?;
                    return Ok(());
                }

                let has_enc = get_binary_node_child(Some(node), "enc").is_some();
                let _ = self.send_retry_request(node, !has_enc).await;
                self.send_message_ack(node, Some(NackReason::UnhandledError as u16))
                    .await?;
            }
        } else if let (Some(remote_jid), Some(msg_id)) =
            (msg.key.remote_jid.as_deref(), msg.key.id.as_deref())
        {
            if is_jid_newsletter(Some(remote_jid)) {
                self.send_message_ack(node, None).await?;
            } else {
                let mut receipt_type = MessageReceiptType::Delivery;
                let mut participant = msg.key.participant.as_deref();
                if decoded.category.as_deref() == Some("peer") {
                    receipt_type = MessageReceiptType::PeerMsg;
                } else if msg.key.from_me == Some(true) {
                    receipt_type = MessageReceiptType::Sender;
                    if is_lid_user(Some(remote_jid))
                        || is_lid_user(msg.key.remote_jid_alt.as_deref())
                    {
                        participant = Some(decoded.author.as_str());
                    }
                } else if !self.send_active_receipts.load(Ordering::SeqCst) {
                    receipt_type = MessageReceiptType::Inactive;
                }

                let _ = self.messages.send_receipt(
                    remote_jid,
                    participant,
                    &[msg_id.to_string()],
                    receipt_type,
                );
            }
        }

        let to_process = (!is_ciphertext_stub
            && self.process_messages.load(Ordering::SeqCst)
            && needs_processing(&msg))
        .then(|| msg.clone());

        let _ = self.events_tx.send(RecvEvent::MessageUpsert {
            message: msg,
            is_offline: node.attrs.contains_key("offline"),
        });

        if let Some(msg) = to_process {
            self.run_process_message(&msg).await;
        }

        Ok(())
    }

    pub async fn handle_receipt(&self, node: &BinaryNode) -> Result<(), MessagesRecvError> {
        let me = self.messages.socket.me_jids();
        let me = me.as_ref();
        let from = node.attrs.get("from").cloned().unwrap_or_default();
        let is_lid = from.contains("lid");
        let my_jid = me.and_then(|m| {
            if is_lid {
                m.lid.as_deref()
            } else {
                Some(m.id.as_str())
            }
        });

        let participant_or_from = node
            .attrs
            .get("participant")
            .map(|s| s.as_str())
            .unwrap_or(from.as_str());
        let is_node_from_me = are_jids_same_user(Some(participant_or_from), my_jid);

        let remote_jid = if !is_node_from_me || is_jid_group(Some(&from)) {
            Some(from.clone())
        } else {
            node.attrs.get("recipient").cloned()
        };

        let receipt_type = node.attrs.get("type").map(|s| s.as_str());
        let from_me = !node.attrs.contains_key("recipient")
            || ((receipt_type == Some("retry") || receipt_type == Some("sender"))
                && is_node_from_me);

        let mut ids = Vec::new();
        if let Some(id) = node.attrs.get("id") {
            ids.push(id.clone());
        }
        if let Some(BinaryNodeData::List(children)) = &node.content {
            if let Some(first) = children.first() {
                for item in get_binary_node_children(Some(first), "item") {
                    if let Some(id) = item.attrs.get("id") {
                        ids.push(id.clone());
                    }
                }
            }
        }

        let timestamp = node.attrs.get("t").and_then(|t| t.parse::<u64>().ok());

        if let Some(status) = get_status_from_receipt_type(receipt_type) {
            if status >= web_message_info::Status::ServerAck as i32 || !is_node_from_me {
                let is_group_or_status = is_jid_group(remote_jid.as_deref())
                    || remote_jid
                        .as_deref()
                        .is_some_and(is_jid_status_broadcast);

                if is_group_or_status {
                    if let Some(participant) = node.attrs.get("participant") {
                        let user_jid = jid_normalized_user(Some(participant));
                        for id in &ids {
                            let _ = self.events_tx.send(RecvEvent::MessageReceiptUpdate {
                                key: WaMessageKey {
                                    remote_jid: remote_jid.clone(),
                                    id: Some(id.clone()),
                                    from_me: Some(from_me),
                                    participant: Some(participant.clone()),
                                    ..Default::default()
                                },
                                user_jid: user_jid.clone(),
                                status,
                                timestamp,
                            });
                        }
                    }
                } else {
                    for id in &ids {
                        let _ = self.events_tx.send(RecvEvent::MessageStatusUpdate {
                            key: WaMessageKey {
                                remote_jid: remote_jid.clone(),
                                id: Some(id.clone()),
                                from_me: Some(from_me),
                                participant: node.attrs.get("participant").cloned(),
                                ..Default::default()
                            },
                            status,
                            timestamp,
                        });
                    }
                }
            }
        }

        if receipt_type == Some("retry") {
            let participant = node
                .attrs
                .get("participant")
                .cloned()
                .unwrap_or_else(|| from.clone());
            let retry_child = get_binary_node_child(Some(node), "retry");
            let retry_id = retry_child
                .and_then(|c| c.attrs.get("id").cloned())
                .or_else(|| node.attrs.get("id").cloned());
            let retry_count = retry_child
                .and_then(|c| c.attrs.get("count"))
                .and_then(|c| c.parse::<u32>().ok())
                .unwrap_or(1);

            if let Some(retry_id) = retry_id {
                if retry_count > MAX_RETRY_RESENDS {
                    eprintln!(
                        "[retry] giving up on {retry_id}: retry count {retry_count} > {MAX_RETRY_RESENDS}"
                    );
                } else {
                    let key = RetryResendTracker::key(&retry_id, &participant);
                    let begun = self.retry_tracker.lock().unwrap().try_begin(
                        &key,
                        retry_count,
                        MAX_RETRY_RESENDS,
                        std::time::Instant::now(),
                    );
                    let Some(count) = begun else {
                        eprintln!("[retry] skipping {retry_id}: resend cap reached or job in flight");
                        let _ = self.send_message_ack(node, None).await;
                        return Ok(());
                    };
                    let guard = RetryInflightGuard {
                        tracker: Arc::clone(&self.retry_tracker),
                        key,
                    };
                    // Everything below needs network / signal work: run it off the receive path so
                    // the receipt ack is not delayed.
                    let job = RetryJob {
                        chat_hint: remote_jid.clone(),
                        participant,
                        message_id: retry_id,
                        count,
                        bundle: extract_e2e_session_from_retry_receipt(node),
                        registration_id: get_binary_node_child_uint(node, "registration", 4),
                    };
                    let messages = Arc::clone(&self.messages);
                    tokio::spawn(async move {
                        let _guard = guard;
                        if let Err(err) = handle_retry_job(messages, job).await {
                            eprintln!("[retry] resend failed: {err}");
                        }
                    });
                }
            }
        }

        let _ = self.send_message_ack(node, None).await;
        Ok(())
    }

    pub async fn handle_notification(&self, node: &BinaryNode) -> Result<(), MessagesRecvError> {
        let node_type = node.attrs.get("type").map(|s| s.as_str()).unwrap_or("");
        let child = get_all_binary_node_children(node).first();

        match node_type {
            "w:gp2" => {
                if let Some(group_jid) = node.attrs.get("from") {
                    if get_all_binary_node_children(node)
                        .iter()
                        .any(|c| group_notification_changes_participants(&c.tag))
                    {
                        self.messages.invalidate_group_cache(group_jid);
                    }
                }
                if let Some(child_node) = child {
                    let me = self.messages.socket.me_jids();
                    let me_id = me.as_ref().map(|m| m.id.as_str());
                    let remote_jid = node.attrs.get("from").cloned();
                    let ctx = extract_addressing_context(node);
                    let from_me = are_jids_same_user(
                        node.attrs
                            .get("participant")
                            .map(|s| s.as_str())
                            .or(remote_jid.as_deref()),
                        me_id,
                    );

                    let mut msg = WaMessage {
                        key: WaMessageKey {
                            remote_jid,
                            from_me: Some(from_me),
                            participant: node.attrs.get("participant").cloned(),
                            participant_alt: ctx.sender_alt,
                            participant_username: node.attrs.get("participant_username").cloned(),
                            addressing_mode: Some(ctx.addressing_mode),
                            id: node.attrs.get("id").cloned(),
                            ..Default::default()
                        },
                        participant: node.attrs.get("participant").cloned(),
                        message_timestamp: node
                            .attrs
                            .get("t")
                            .and_then(|t| t.parse::<u64>().ok()),
                        ..Default::default()
                    };

                    handle_group_notification_node(node, child_node, &mut msg);

                    let to_process = (self.process_messages.load(Ordering::SeqCst)
                        && needs_processing(&msg))
                    .then(|| msg.clone());

                    let _ = self.events_tx.send(RecvEvent::MessageUpsert {
                        message: msg,
                        is_offline: node.attrs.contains_key("offline"),
                    });

                    if let Some(msg) = to_process {
                        self.run_process_message(&msg).await;
                    }
                }
            }
            "encrypt" => {
                if node.attrs.get("from").map(|s| s.as_str()) == Some(S_WHATSAPP_NET) {
                    if let Some(count_child) = get_binary_node_child(Some(node), "count") {
                        let count = count_child
                            .attrs
                            .get("value")
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(MIN_PREKEY_COUNT);
                        if count < MIN_PREKEY_COUNT {
                            if let Ok(prekeys_node) =
                                get_next_pre_keys_node(&self.messages.auth, MIN_PREKEY_COUNT as u32)
                                    .await
                            {
                                let _ = self.messages.socket.query(prekeys_node.node, None).await;
                            }
                        }
                    }
                }
            }
            "link_code_companion_reg" => {
                // Handled (and ACKed) asynchronously directly inside WaSocket so pairing works
                // even before MessagesRecvSocket starts receiving events.
                return Ok(());
            }
            _ => {}
        }

        let _ = self.send_message_ack(node, None).await;
        Ok(())
    }

    pub async fn handle_call(&self, node: &BinaryNode) -> Result<(), MessagesRecvError> {
        if let Ok(event) = parse_call_event(node) {
            let _ = self.events_tx.send(RecvEvent::Call(event));
        }
        let _ = self.send_message_ack(node, None).await;
        Ok(())
    }

    pub fn handle_message_ack(&self, node: &BinaryNode) {
        let key = WaMessageKey {
            remote_jid: node.attrs.get("from").cloned(),
            from_me: Some(true),
            id: node.attrs.get("id").cloned(),
            participant: node.attrs.get("participant").cloned(),
            ..Default::default()
        };

        if let Some(error) = node
            .attrs
            .get("error")
            .filter(|err| !err.is_empty() && err.as_str() != "0")
        {
            if let Some(from) = key.remote_jid.as_deref().filter(|j| is_jid_group(Some(j))) {
                // A failed group send may mean our cached participant list is stale.
                self.messages.invalidate_group_cache(from);
            }
            let _ = self.events_tx.send(RecvEvent::BadAck {
                key,
                error: error.clone(),
            });
            return;
        }

        let status = web_message_info::Status::ServerAck as i32;
        let timestamp = node.attrs.get("t").and_then(|t| t.parse::<u64>().ok());
        let phash = node.attrs.get("phash").cloned();

        let _ = self.events_tx.send(RecvEvent::MessageAck {
            key: key.clone(),
            status,
            timestamp,
            phash,
        });
        let _ = self.events_tx.send(RecvEvent::MessageStatusUpdate {
            key,
            status,
            timestamp,
        });
    }

    pub fn handle_bad_ack(&self, node: &BinaryNode) {
        self.handle_message_ack(node);
    }

    pub async fn process_node(&self, node: &BinaryNode) -> Result<(), MessagesRecvError> {
        match node.tag.as_str() {
            "message" => self.handle_message(node).await,
            "receipt" => self.handle_receipt(node).await,
            "notification" => self.handle_notification(node).await,
            "call" => self.handle_call(node).await,
            "presence" | "chatstate" => {
                if let Some(update) = parse_presence_update(node) {
                    let _ = self.events_tx.send(RecvEvent::PresenceUpdate(update));
                }
                Ok(())
            }
            "ack" if node.attrs.get("class").map(|s| s.as_str()) == Some("message") => {
                self.handle_message_ack(node);
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn retry_tracker_caps_regardless_of_peer_count_and_dedupes() {
        use std::time::Instant;
        let mut t = RetryResendTracker::default();
        let now = Instant::now();
        let key = RetryResendTracker::key("ID", "1@s.whatsapp.net");
        for n in 1..=MAX_RETRY_RESENDS {
            assert_eq!(t.try_begin(&key, 1, MAX_RETRY_RESENDS, now), Some(n));
            // Still running: a duplicate is refused.
            assert_eq!(t.try_begin(&key, 1, MAX_RETRY_RESENDS, now), None);
            t.finish(&key);
        }
        // Peer keeps claiming count=1, local cap still applies.
        assert_eq!(t.try_begin(&key, 1, MAX_RETRY_RESENDS, now), None);
        // A different participant has its own budget; peer count wins when higher.
        let other = RetryResendTracker::key("ID", "2@s.whatsapp.net");
        assert_eq!(t.try_begin(&other, 4, MAX_RETRY_RESENDS, now), Some(4));
    }

    #[test]
    fn retry_tracker_is_bounded_and_expires() {
        use std::time::Instant;
        let mut t = RetryResendTracker::default();
        let now = Instant::now();
        for i in 0..(RETRY_TRACKER_CAPACITY + 10) {
            let k = RetryResendTracker::key(&format!("m{i}"), "p");
            assert!(t.try_begin(&k, 1, MAX_RETRY_RESENDS, now).is_some());
            t.finish(&k);
        }
        assert!(t.entries.len() <= RETRY_TRACKER_CAPACITY);
        let later = now + RETRY_TRACKER_TTL + std::time::Duration::from_secs(1);
        let k = RetryResendTracker::key("fresh", "p");
        assert_eq!(t.try_begin(&k, 1, MAX_RETRY_RESENDS, later), Some(1));
        assert_eq!(t.entries.len(), 1);
    }

    use super::*;

    #[test]
    fn needs_processing_predicate() {
        let plain = WaMessage {
            message: Some(Message {
                conversation: Some("hi".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert!(!needs_processing(&plain));
        assert!(!needs_processing(&WaMessage::default()));
        let proto = WaMessage {
            message: Some(Message {
                protocol_message: Some(Box::new(ProtocolMessage::default())),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert!(needs_processing(&proto));
        let stub = WaMessage {
            message_stub_type: Some(web_message_info::StubType::GroupParticipantAdd as i32),
            ..Default::default()
        };
        assert!(needs_processing(&stub));
    }

    #[tokio::test]
    async fn app_state_key_share_updates_creds_and_emits() {
        use crate::proto::message::{
            AppStateSyncKey, AppStateSyncKeyData, AppStateSyncKeyId, AppStateSyncKeyShare,
        };
        use crate::signal::LibSignalRepository;
        use crate::types::{init_auth_creds, ContactInfo, SocketConfig};
        use crate::utils::use_multi_file_auth_state;

        let dir = std::env::temp_dir().join(format!(
            "baileys_rs_keyshare_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let auth = Arc::new(use_multi_file_auth_state(&dir).await.unwrap());
        let repo = Arc::new(LibSignalRepository::new(Arc::clone(&auth), None));
        let mut creds = init_auth_creds().unwrap();
        creds.me = Some(ContactInfo {
            id: "573001111111:1@s.whatsapp.net".to_string(),
            name: None,
            lid: None,
        });
        let socket = crate::socket::WaSocket::new(SocketConfig::default(), creds);
        let mut creds_rx = socket.subscribe();
        let messages = Arc::new(MessagesSocket::new(socket, auth, repo));
        let recv = MessagesRecvSocket::new(messages);
        let mut rx = recv.subscribe();

        let msg = WaMessage {
            key: WaMessageKey {
                remote_jid: Some("573001111111@s.whatsapp.net".to_string()),
                from_me: Some(true),
                id: Some("SHARE_1".to_string()),
                ..Default::default()
            },
            message: Some(Message {
                protocol_message: Some(
                    ProtocolMessage {
                        r#type: Some(protocol_message::Type::AppStateSyncKeyShare as i32),
                        app_state_sync_key_share: Some(AppStateSyncKeyShare {
                            keys: vec![AppStateSyncKey {
                                key_id: Some(AppStateSyncKeyId {
                                    key_id: Some(vec![1, 2, 3]),
                                }),
                                key_data: Some(AppStateSyncKeyData {
                                    key_data: Some(vec![9; 32]),
                                    ..Default::default()
                                }),
                            }],
                        }),
                        ..Default::default()
                    }
                    .into(),
                ),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert!(needs_processing(&msg));
        recv.run_process_message(&msg).await;

        let expected = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [1u8, 2, 3]);
        assert_eq!(
            recv.messages.socket.creds().await.my_app_state_key_id.as_deref(),
            Some(expected.as_str())
        );
        assert!(matches!(
            creds_rx.try_recv(),
            Ok(SocketEvent::CredsUpdate(_))
        ));
        match rx.try_recv() {
            Ok(RecvEvent::Processed(ProcessMessageEvent::CredsAppStateKeyUpdate(id))) => {
                assert_eq!(id, expected)
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn test_receipt_status_and_call_parsing() {
        assert_eq!(
            get_status_from_receipt_type(None),
            Some(web_message_info::Status::DeliveryAck as i32)
        );
        assert_eq!(
            get_status_from_receipt_type(Some("read")),
            Some(web_message_info::Status::Read as i32)
        );
        assert_eq!(
            get_status_from_receipt_type(Some("played")),
            Some(web_message_info::Status::Played as i32)
        );

        let call_node = BinaryNode {
            tag: "call".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("from".to_string(), "573001111111@s.whatsapp.net".to_string()),
                ("t".to_string(), "1700000000".to_string()),
            ]),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: "offer".to_string(),
                attrs: BinaryNodeAttributes::from([
                    ("call-id".to_string(), "CALL_1".to_string()),
                    (
                        "call-creator".to_string(),
                        "573001111111@s.whatsapp.net".to_string(),
                    ),
                ]),
                content: Some(BinaryNodeData::List(vec![BinaryNode {
                    tag: "video".to_string(),
                    attrs: BinaryNodeAttributes::new(),
                    content: None,
                }])),
            }])),
        };

        let event = parse_call_event(&call_node).unwrap();
        assert_eq!(event.id, "CALL_1");
        assert_eq!(event.status, "offer");
        assert!(event.is_video);
        assert!(!event.is_group);
    }

    #[test]
    fn test_group_notification_subject_and_remove() {
        let full_node = BinaryNode {
            tag: "notification".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("from".to_string(), "1203630001@g.us".to_string()),
                (
                    "participant".to_string(),
                    "573001111111@s.whatsapp.net".to_string(),
                ),
            ]),
            content: None,
        };

        let subject_child = BinaryNode {
            tag: "subject".to_string(),
            attrs: BinaryNodeAttributes::from([(
                "subject".to_string(),
                "Nuevo Nombre".to_string(),
            )]),
            content: None,
        };
        let mut msg = WaMessage::default();
        handle_group_notification_node(&full_node, &subject_child, &mut msg);
        assert_eq!(
            msg.message_stub_type,
            Some(web_message_info::StubType::GroupChangeSubject as i32)
        );
        assert_eq!(msg.message_stub_parameters, vec!["Nuevo Nombre"]);

        let self_remove_child = BinaryNode {
            tag: "remove".to_string(),
            attrs: BinaryNodeAttributes::new(),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: "participant".to_string(),
                attrs: BinaryNodeAttributes::from([(
                    "jid".to_string(),
                    "573001111111@s.whatsapp.net".to_string(),
                )]),
                content: None,
            }])),
        };
        let mut leave_msg = WaMessage::default();
        handle_group_notification_node(&full_node, &self_remove_child, &mut leave_msg);
        assert_eq!(
            leave_msg.message_stub_type,
            Some(web_message_info::StubType::GroupParticipantLeave as i32)
        );
    }

    #[tokio::test]
    async fn test_message_ack_success_and_error_events() {
        use crate::signal::LibSignalRepository;
        use crate::types::{init_auth_creds, SocketConfig};
        use crate::utils::use_multi_file_auth_state;

        let dir = std::env::temp_dir().join(format!(
            "baileys_rs_ack_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let auth = Arc::new(use_multi_file_auth_state(&dir).await.unwrap());
        let repo = Arc::new(LibSignalRepository::new(Arc::clone(&auth), None));
        let socket =
            crate::socket::WaSocket::new(SocketConfig::default(), init_auth_creds().unwrap());
        let messages = Arc::new(MessagesSocket::new(socket, Arc::clone(&auth), repo));
        let recv = MessagesRecvSocket::new(messages);
        let mut rx = recv.subscribe();

        // Successful ACK (no `error` attr)
        let ok_ack = BinaryNode {
            tag: "ack".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("class".to_string(), "message".to_string()),
                ("from".to_string(), "573001112233@s.whatsapp.net".to_string()),
                ("id".to_string(), "MSG-OK-1".to_string()),
                ("t".to_string(), "1700000123".to_string()),
                ("phash".to_string(), "2:phashval".to_string()),
            ]),
            content: None,
        };
        recv.process_node(&ok_ack).await.unwrap();

        match rx.recv().await.unwrap() {
            RecvEvent::MessageAck {
                key,
                status,
                timestamp,
                phash,
            } => {
                assert_eq!(key.id.as_deref(), Some("MSG-OK-1"));
                assert_eq!(key.remote_jid.as_deref(), Some("573001112233@s.whatsapp.net"));
                assert_eq!(key.from_me, Some(true));
                assert_eq!(status, web_message_info::Status::ServerAck as i32);
                assert_eq!(timestamp, Some(1_700_000_123));
                assert_eq!(phash.as_deref(), Some("2:phashval"));
            }
            other => panic!("expected RecvEvent::MessageAck, got {other:?}"),
        }

        match rx.recv().await.unwrap() {
            RecvEvent::MessageStatusUpdate {
                key,
                status,
                timestamp,
            } => {
                assert_eq!(key.id.as_deref(), Some("MSG-OK-1"));
                assert_eq!(status, web_message_info::Status::ServerAck as i32);
                assert_eq!(timestamp, Some(1_700_000_123));
            }
            other => panic!("expected RecvEvent::MessageStatusUpdate, got {other:?}"),
        }

        // Error ACK
        let err_ack = BinaryNode {
            tag: "ack".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("class".to_string(), "message".to_string()),
                ("from".to_string(), "1203630001@g.us".to_string()),
                ("participant".to_string(), "573009998877@s.whatsapp.net".to_string()),
                ("id".to_string(), "MSG-ERR-1".to_string()),
                ("error".to_string(), "479".to_string()),
            ]),
            content: None,
        };
        recv.process_node(&err_ack).await.unwrap();

        match rx.recv().await.unwrap() {
            RecvEvent::BadAck { key, error } => {
                assert_eq!(key.id.as_deref(), Some("MSG-ERR-1"));
                assert_eq!(key.remote_jid.as_deref(), Some("1203630001@g.us"));
                assert_eq!(
                    key.participant.as_deref(),
                    Some("573009998877@s.whatsapp.net")
                );
                assert_eq!(error, "479");
            }
            other => panic!("expected RecvEvent::BadAck, got {other:?}"),
        }

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    async fn test_recv_socket() -> (Arc<MessagesRecvSocket>, std::path::PathBuf) {
        use crate::signal::LibSignalRepository;
        use crate::types::{init_auth_creds, SocketConfig};
        use crate::utils::use_multi_file_auth_state;

        let dir = std::env::temp_dir().join(format!(
            "baileys_rs_recv_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let auth = Arc::new(use_multi_file_auth_state(&dir).await.unwrap());
        let repo = Arc::new(LibSignalRepository::new(Arc::clone(&auth), None));
        let socket =
            crate::socket::WaSocket::new(SocketConfig::default(), init_auth_creds().unwrap());
        let messages = Arc::new(MessagesSocket::new(socket, auth, repo));
        (Arc::new(MessagesRecvSocket::new(messages)), dir)
    }

    #[tokio::test]
    async fn test_node_dispatcher_preserves_per_chat_order() {
        let (recv, dir) = test_recv_socket().await;
        let mut events = recv.subscribe();
        let (tx, rx) = broadcast::channel::<SocketEvent>(256);
        let handle = recv.spawn_node_dispatcher(rx, 4);

        for chat in ["a@s.whatsapp.net", "b@s.whatsapp.net", "c@g.us"] {
            for i in 0..20 {
                let node = BinaryNode {
                    tag: "ack".to_string(),
                    attrs: BinaryNodeAttributes::from([
                        ("class".to_string(), "message".to_string()),
                        ("from".to_string(), chat.to_string()),
                        ("id".to_string(), format!("{i}")),
                    ]),
                    content: None,
                };
                tx.send(SocketEvent::Node(node)).unwrap();
            }
        }

        let mut seen: HashMap<String, Vec<u32>> = HashMap::new();
        while seen.values().map(|v| v.len()).sum::<usize>() < 60 {
            let ev = tokio::time::timeout(std::time::Duration::from_secs(5), events.recv())
                .await
                .expect("timed out waiting for events")
                .unwrap();
            if let RecvEvent::MessageAck { key, .. } = ev {
                seen.entry(key.remote_jid.unwrap())
                    .or_default()
                    .push(key.id.unwrap().parse().unwrap());
            }
        }
        for ids in seen.values() {
            assert_eq!(ids, &(0..20).collect::<Vec<u32>>());
        }

        drop(tx);
        tokio::time::timeout(std::time::Duration::from_secs(5), handle)
            .await
            .expect("dispatcher should exit on Closed")
            .unwrap();
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn test_group_notification_invalidates_group_cache() {
        let (recv, dir) = test_recv_socket().await;
        let group = "1203630001@g.us";
        recv.messages
            .cache_group_metadata(group, vec!["1@s.whatsapp.net".to_string()], None, None);
        let notif = |child: &str| BinaryNode {
            tag: "notification".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("type".to_string(), "w:gp2".to_string()),
                ("from".to_string(), group.to_string()),
                ("id".to_string(), "N1".to_string()),
            ]),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: child.to_string(),
                attrs: BinaryNodeAttributes::from([("subject".to_string(), "x".to_string())]),
                content: None,
            }])),
        };
        recv.process_node(&notif("subject")).await.unwrap();
        assert!(recv.messages.get_group_cache_entry_for_test(group));
        recv.process_node(&notif("add")).await.unwrap();
        assert!(!recv.messages.get_group_cache_entry_for_test(group));
        assert!(group_notification_changes_participants("promote"));
        assert!(!group_notification_changes_participants("subject"));
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
