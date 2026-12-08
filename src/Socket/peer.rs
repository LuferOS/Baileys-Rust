//! Peer messages, history requests, poll votes, encrypted reactions and explicit
//! read receipts: extra `impl MessagesSocket` blocks, built on `relay_message`
//! and `send_receipt` without touching `messages_send.rs`.

use super::messages_send::{
    build_receipt_node, MessageReceiptType, MessageRelayOptions, MessagesSendError,
    MessagesSocket,
};
use crate::proto::Message;
use crate::types::WaMessageKey;
use crate::utils::message_builders::{
    build_app_state_sync_key_request, build_encrypted_reaction_message, build_history_sync_request,
    build_poll_vote_message, build_unavailable_message_request, MessageBuilderError, SecretTarget,
};
use crate::utils::messages::aggregate_message_keys_not_from_me;
use crate::wa_binary::{
    jid_decode, jid_normalized_user, BinaryNode, BinaryNodeAttributes, JidServer,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PeerError {
    #[error("send error: {0}")]
    Send(#[from] MessagesSendError),
    #[error("message builder error: {0}")]
    Builder(#[from] MessageBuilderError),
    #[error("not authenticated: missing own jid")]
    NotAuthenticated,
    #[error("poll/target message key is missing remote_jid or id")]
    IncompleteKey,
}

/// Receipt node for [`MessagesSocket::mark_read`] (whatsmeow `MarkRead`).
///
/// `participant` is only attached for non one-to-one chats, `timestamp` (unix
/// seconds) overrides the default of "now".
pub fn build_mark_read_node(
    chat: &str,
    participant: Option<&str>,
    ids: &[String],
    timestamp: Option<u64>,
    receipt_type: MessageReceiptType,
) -> Result<BinaryNode, MessagesSendError> {
    let is_one_to_one = matches!(
        jid_decode(chat).map(|d| d.server),
        Some(JidServer::SWhatsappNet) | Some(JidServer::CUs) | Some(JidServer::Lid)
    );
    let participant = if is_one_to_one { None } else { participant };
    let mut node = build_receipt_node(chat, participant, ids, receipt_type)?;
    if let Some(ts) = timestamp {
        if node.attrs.contains_key("t") {
            node.attrs.insert("t".to_string(), ts.to_string());
        }
    }
    Ok(node)
}

/// Author of a message key: own JID for outgoing, otherwise participant / chat.
fn key_author(key: &WaMessageKey, me_id: &str) -> String {
    if key.from_me == Some(true) {
        return jid_normalized_user(Some(me_id));
    }
    jid_normalized_user(
        key.participant
            .as_deref()
            .filter(|s| !s.is_empty())
            .or(key.remote_jid.as_deref()),
    )
}

impl MessagesSocket {
    // ----------------------------------------------------------------- read

    /// whatsmeow `MarkRead`: explicit read receipt for `ids` in `chat`.
    ///
    /// `sender` is the author in group / broadcast chats. `timestamp` is unix
    /// seconds (default: now).
    pub async fn mark_read(
        &self,
        chat: &str,
        sender: Option<&str>,
        ids: &[String],
        timestamp: Option<u64>,
    ) -> Result<(), MessagesSendError> {
        self.mark_read_with_type(chat, sender, ids, timestamp, MessageReceiptType::Read)
    }

    /// Like [`Self::mark_read`] with an explicit receipt type (`Read`, `ReadSelf`,
    /// `Played`, `PlayedSelf`).
    pub fn mark_read_with_type(
        &self,
        chat: &str,
        sender: Option<&str>,
        ids: &[String],
        timestamp: Option<u64>,
        receipt_type: MessageReceiptType,
    ) -> Result<(), MessagesSendError> {
        let node = build_mark_read_node(chat, sender, ids, timestamp, receipt_type)?;
        self.socket.send_node(&node)?;
        Ok(())
    }

    /// Baileys `readMessages`: sends `read` receipts for incoming message keys
    /// (outgoing ones are skipped), or `read-self` when the account disabled
    /// read receipts in its privacy settings.
    pub async fn read_messages(&self, keys: &[WaMessageKey]) -> Result<(), MessagesSendError> {
        let receipt_type = match self.socket.fetch_privacy_settings().await {
            Ok(settings) => match settings.get("readreceipts").map(|s| s.as_str()) {
                Some("none") => MessageReceiptType::ReadSelf,
                _ => MessageReceiptType::Read,
            },
            Err(_) => MessageReceiptType::Read,
        };
        self.read_messages_with_type(keys, receipt_type)
    }

    /// [`Self::read_messages`] without the privacy lookup.
    pub fn read_messages_with_type(
        &self,
        keys: &[WaMessageKey],
        receipt_type: MessageReceiptType,
    ) -> Result<(), MessagesSendError> {
        for agg in aggregate_message_keys_not_from_me(keys) {
            self.mark_read_with_type(
                &agg.jid,
                agg.participant.as_deref(),
                &agg.message_ids,
                None,
                receipt_type,
            )?;
        }
        Ok(())
    }

    // ----------------------------------------------------------------- peer

    /// whatsmeow `SendPeerMessage`: sends `message` to our own account (devices
    /// that are not this one) with `category="peer"`. Returns the message id.
    pub async fn send_peer_message(
        &self,
        message: &Message,
        extra_attributes: &[(&str, &str)],
    ) -> Result<String, PeerError> {
        let creds = self.socket.creds().await;
        let me = creds.me.as_ref().ok_or(PeerError::NotAuthenticated)?;
        let me_jid = jid_normalized_user(Some(&me.id));

        let mut attrs = BinaryNodeAttributes::new();
        attrs.insert("category".to_string(), "peer".to_string());
        for (k, v) in extra_attributes {
            attrs.insert((*k).to_string(), (*v).to_string());
        }
        let meta = BinaryNode {
            tag: "meta".to_string(),
            attrs: BinaryNodeAttributes::from([("appdata".to_string(), "default".to_string())]),
            content: None,
        };
        let id = self
            .relay_message(
                &me_jid,
                message,
                MessageRelayOptions {
                    additional_attributes: attrs,
                    additional_nodes: vec![meta],
                    ..Default::default()
                },
            )
            .await?;
        Ok(id)
    }

    /// whatsmeow `BuildHistorySyncRequest` + `SendPeerMessage`: asks the primary
    /// phone for `count` messages older than `oldest_msg_key`.
    pub async fn request_history_sync(
        &self,
        oldest_msg_key: &WaMessageKey,
        oldest_msg_timestamp: i64,
        count: i32,
    ) -> Result<String, PeerError> {
        let msg = build_history_sync_request(oldest_msg_key, oldest_msg_timestamp, count);
        self.send_peer_message(
            &msg,
            &[("push_priority", "high_force"), ("privacy_sensitive", "1")],
        )
        .await
    }

    /// whatsmeow `BuildUnavailableMessageRequest` + `SendPeerMessage`
    /// (Baileys `requestPlaceholderResend`).
    pub async fn request_placeholder_resend(
        &self,
        keys: &[WaMessageKey],
    ) -> Result<String, PeerError> {
        let msg = build_unavailable_message_request(keys);
        self.send_peer_message(&msg, &[("push_priority", "high_force")])
            .await
    }

    /// Asks the primary device to re-share app state sync keys (needed after
    /// `AppStateError::MissingKey`). `key_ids` are the raw (not base64) key ids.
    pub async fn request_app_state_sync_keys(
        &self,
        key_ids: &[Vec<u8>],
    ) -> Result<String, PeerError> {
        let msg = build_app_state_sync_key_request(key_ids);
        self.send_peer_message(&msg, &[("push_priority", "high")])
            .await
    }

    // ---------------------------------------------------------------- polls

    /// Own JID in the addressing form of `author` (LID for LID authors).
    async fn own_jid_for(&self, author: &str) -> Result<String, PeerError> {
        let creds = self.socket.creds().await;
        let me = creds.me.as_ref().ok_or(PeerError::NotAuthenticated)?;
        let is_lid = matches!(jid_decode(author).map(|d| d.server), Some(JidServer::Lid));
        let jid = if is_lid {
            me.lid.as_deref().unwrap_or(&me.id)
        } else {
            &me.id
        };
        Ok(jid_normalized_user(Some(jid)))
    }

    /// whatsmeow `BuildPollVote` + `SendMessage`: votes for `selected_options`
    /// (option *names*, hashed on the wire) in a poll. Empty slice clears the vote.
    ///
    /// `poll_message_secret` is the poll's `messageContextInfo.messageSecret`.
    /// Returns the id of the vote message.
    pub async fn send_poll_vote(
        &self,
        chat: &str,
        poll_msg_key: &WaMessageKey,
        poll_message_secret: &[u8],
        selected_options: &[String],
    ) -> Result<String, PeerError> {
        if poll_msg_key.id.is_none() {
            return Err(PeerError::IncompleteKey);
        }
        let creds = self.socket.creds().await;
        let me_id = creds
            .me
            .as_ref()
            .map(|m| m.id.clone())
            .ok_or(PeerError::NotAuthenticated)?;
        let creator = key_author(poll_msg_key, &me_id);
        let voter = self.own_jid_for(&creator).await?;
        let mut key = poll_msg_key.clone();
        if key.remote_jid.is_none() {
            key.remote_jid = Some(chat.to_string());
        }
        let target = SecretTarget {
            key: &key,
            orig_sender: &creator,
            message_secret: poll_message_secret,
        };
        let msg = build_poll_vote_message(&target, &voter, selected_options)?;
        let meta = BinaryNode {
            tag: "meta".to_string(),
            attrs: BinaryNodeAttributes::from([("polltype".to_string(), "vote".to_string())]),
            content: None,
        };
        let id = self
            .relay_message(
                chat,
                &msg,
                MessageRelayOptions {
                    additional_nodes: vec![meta],
                    ..Default::default()
                },
            )
            .await?;
        Ok(id)
    }

    /// whatsmeow `EncryptReaction` + send: reacts to a message that carries a
    /// `messageSecret` (e.g. in a community announcement group / secret-protected
    /// messages). Returns the id of the reaction message.
    pub async fn send_encrypted_reaction(
        &self,
        chat: &str,
        target_key: &WaMessageKey,
        target_message_secret: &[u8],
        text: &str,
    ) -> Result<String, PeerError> {
        if target_key.id.is_none() {
            return Err(PeerError::IncompleteKey);
        }
        let creds = self.socket.creds().await;
        let me = creds.me.as_ref().ok_or(PeerError::NotAuthenticated)?;
        let creator = key_author(target_key, &me.id);
        let reactor = jid_normalized_user(Some(me.lid.as_deref().unwrap_or(&me.id)));
        let mut key = target_key.clone();
        if key.remote_jid.is_none() {
            key.remote_jid = Some(chat.to_string());
        }
        let target = SecretTarget {
            key: &key,
            orig_sender: &creator,
            message_secret: target_message_secret,
        };
        let msg = build_encrypted_reaction_message(text, &target, &reactor)?;
        let id = self
            .relay_message(chat, &msg, MessageRelayOptions::default())
            .await?;
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wa_binary::BinaryNodeData;

    #[test]
    fn mark_read_node_dm_and_group() {
        let ids = vec!["A".to_string(), "B".to_string()];
        let n = build_mark_read_node(
            "573001111111@s.whatsapp.net",
            Some("573001111111@s.whatsapp.net"),
            &ids,
            Some(1700000000),
            MessageReceiptType::Read,
        )
        .unwrap();
        assert_eq!(n.tag, "receipt");
        assert_eq!(n.attrs.get("type").unwrap(), "read");
        assert_eq!(n.attrs.get("id").unwrap(), "A");
        assert_eq!(n.attrs.get("t").unwrap(), "1700000000");
        assert!(!n.attrs.contains_key("participant"));
        assert!(matches!(n.content, Some(BinaryNodeData::List(_))));

        let g = build_mark_read_node(
            "120363000000000000@g.us",
            Some("573002222222@s.whatsapp.net"),
            &ids[..1],
            None,
            MessageReceiptType::ReadSelf,
        )
        .unwrap();
        assert_eq!(g.attrs.get("type").unwrap(), "read-self");
        assert_eq!(g.attrs.get("participant").unwrap(), "573002222222@s.whatsapp.net");
        assert!(g.attrs.contains_key("t"));
        assert!(build_mark_read_node("x@g.us", None, &[], None, MessageReceiptType::Read).is_err());
    }

    #[test]
    fn key_author_rules() {
        let me = "573009999999:3@s.whatsapp.net";
        let own = WaMessageKey {
            from_me: Some(true),
            ..Default::default()
        };
        assert_eq!(key_author(&own, me), "573009999999@s.whatsapp.net");
        let grp = WaMessageKey {
            remote_jid: Some("1@g.us".to_string()),
            participant: Some("573001111111:2@s.whatsapp.net".to_string()),
            ..Default::default()
        };
        assert_eq!(key_author(&grp, me), "573001111111@s.whatsapp.net");
        let dm = WaMessageKey {
            remote_jid: Some("573001111111@s.whatsapp.net".to_string()),
            ..Default::default()
        };
        assert_eq!(key_author(&dm, me), "573001111111@s.whatsapp.net");
    }
}
