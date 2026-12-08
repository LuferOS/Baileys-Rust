//! Pure builders for whatsmeow-style message payloads: secret-encrypted
//! add-ons (poll votes, encrypted reactions, event responses) and peer data
//! operation requests (on-demand history sync, placeholder resend, app state
//! key requests).
//!
//! Everything here is network free so it can be unit tested. The socket level
//! helpers that actually send these payloads live in `Socket/peer.rs`.

use crate::proto::message::{
    peer_data_operation_request_message::{
        HistorySyncOnDemandRequest, PlaceholderMessageResendRequest,
    },
    protocol_message, AppStateSyncKeyId, AppStateSyncKeyRequest, EncEventResponseMessage,
    EncReactionMessage, EventResponseMessage, PeerDataOperationRequestMessage,
    PeerDataOperationRequestType, PollEncValue, PollUpdateMessage, PollUpdateMessageMetadata,
    PollVoteMessage, ProtocolMessage, ReactionMessage,
};
use crate::proto::Message;
use crate::types::WaMessageKey;
use crate::utils::crypto::{aes_decrypt_gcm, aes_encrypt_gcm, hkdf, sha256, CryptoError};
use crate::utils::generics::now_millis;
use crate::wa_binary::jid_normalized_user;
use prost::Message as ProstMessage;
use rand::{rngs::OsRng, RngCore};
use thiserror::Error;

/// HKDF "modification type" strings, see whatsmeow `msgsecret.go`.
pub const ENC_SECRET_POLL_VOTE: &str = "Poll Vote";
pub const ENC_SECRET_REACTION: &str = "Enc Reaction";
pub const ENC_SECRET_EVENT_RESPONSE: &str = "Event Response";

#[derive(Debug, Error)]
pub enum MessageBuilderError {
    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("protobuf decode error: {0}")]
    ProtoDecode(#[from] prost::DecodeError),
    #[error("missing field: {0}")]
    MissingField(&'static str),
}

/// Derives the per-modification AES-GCM key from the original message secret.
///
/// `useCaseSecret = origMsgID || nonAD(origSender) || nonAD(modificationSender) || type`,
/// key = HKDF-SHA256(ikm = secret, salt = none, info = useCaseSecret, 32).
pub fn derive_msg_secret_key(
    orig_msg_secret: &[u8],
    orig_msg_id: &str,
    orig_sender: &str,
    modification_sender: &str,
    use_case: &str,
) -> Result<Vec<u8>, CryptoError> {
    let mut info = Vec::new();
    info.extend_from_slice(orig_msg_id.as_bytes());
    info.extend_from_slice(jid_normalized_user(Some(orig_sender)).as_bytes());
    info.extend_from_slice(jid_normalized_user(Some(modification_sender)).as_bytes());
    info.extend_from_slice(use_case.as_bytes());
    hkdf(orig_msg_secret, 32, None, &info)
}

/// AAD is only used for poll votes and event responses: `origMsgID \0 modificationSender`.
pub fn msg_secret_aad(use_case: &str, orig_msg_id: &str, modification_sender: &str) -> Vec<u8> {
    if use_case == ENC_SECRET_POLL_VOTE || use_case == ENC_SECRET_EVENT_RESPONSE {
        format!(
            "{}\0{}",
            orig_msg_id,
            jid_normalized_user(Some(modification_sender))
        )
        .into_bytes()
    } else {
        Vec::new()
    }
}

/// Encrypts `plaintext` for a secret-protected add-on. Returns `(ciphertext, iv)`.
pub fn encrypt_msg_secret(
    plaintext: &[u8],
    orig_msg_secret: &[u8],
    orig_msg_id: &str,
    orig_sender: &str,
    modification_sender: &str,
    use_case: &str,
) -> Result<(Vec<u8>, Vec<u8>), CryptoError> {
    let mut iv = [0u8; 12];
    OsRng.fill_bytes(&mut iv);
    let key = derive_msg_secret_key(
        orig_msg_secret,
        orig_msg_id,
        orig_sender,
        modification_sender,
        use_case,
    )?;
    let aad = msg_secret_aad(use_case, orig_msg_id, modification_sender);
    let ct = aes_encrypt_gcm(plaintext, &key, &iv, &aad)?;
    Ok((ct, iv.to_vec()))
}

/// Inverse of [`encrypt_msg_secret`].
pub fn decrypt_msg_secret(
    enc_payload: &[u8],
    enc_iv: &[u8],
    orig_msg_secret: &[u8],
    orig_msg_id: &str,
    orig_sender: &str,
    modification_sender: &str,
    use_case: &str,
) -> Result<Vec<u8>, CryptoError> {
    let key = derive_msg_secret_key(
        orig_msg_secret,
        orig_msg_id,
        orig_sender,
        modification_sender,
        use_case,
    )?;
    let aad = msg_secret_aad(use_case, orig_msg_id, modification_sender);
    aes_decrypt_gcm(enc_payload, &key, enc_iv, &aad)
}

/// SHA-256 of every option name (whatsmeow `HashPollOptions`).
pub fn hash_poll_options(option_names: &[String]) -> Vec<Vec<u8>> {
    option_names
        .iter()
        .map(|n| sha256(n.as_bytes()))
        .collect()
}

/// Everything needed to refer to the original message of an add-on.
#[derive(Debug, Clone)]
pub struct SecretTarget<'a> {
    /// Key of the original (poll / event / target) message.
    pub key: &'a WaMessageKey,
    /// JID of the original message's author (non-AD form is derived).
    pub orig_sender: &'a str,
    /// `messageContextInfo.messageSecret` of the original message.
    pub message_secret: &'a [u8],
}

fn target_id<'a>(t: &SecretTarget<'a>) -> Result<&'a str, MessageBuilderError> {
    t.key
        .id
        .as_deref()
        .ok_or(MessageBuilderError::MissingField("key.id"))
}

/// whatsmeow `EncryptPollVote`: encrypts a [`PollVoteMessage`] into a [`PollUpdateMessage`].
pub fn encrypt_poll_vote(
    vote: &PollVoteMessage,
    poll: &SecretTarget<'_>,
    voter_jid: &str,
) -> Result<PollUpdateMessage, MessageBuilderError> {
    let (ct, iv) = encrypt_msg_secret(
        &vote.encode_to_vec(),
        poll.message_secret,
        target_id(poll)?,
        poll.orig_sender,
        voter_jid,
        ENC_SECRET_POLL_VOTE,
    )?;
    Ok(PollUpdateMessage {
        poll_creation_message_key: Some(poll.key.to_proto()),
        vote: Some(PollEncValue {
            enc_payload: Some(ct),
            enc_iv: Some(iv),
        }),
        metadata: Some(PollUpdateMessageMetadata {}),
        sender_timestamp_ms: Some(now_millis() as i64),
    })
}

/// whatsmeow `BuildPollVote`: hashes the option names and wraps the encrypted vote
/// in a [`Message`]. An empty `selected_option_names` clears the vote.
pub fn build_poll_vote_message(
    poll: &SecretTarget<'_>,
    voter_jid: &str,
    selected_option_names: &[String],
) -> Result<Message, MessageBuilderError> {
    let vote = PollVoteMessage {
        selected_options: hash_poll_options(selected_option_names),
    };
    Ok(Message {
        poll_update_message: Some(encrypt_poll_vote(&vote, poll, voter_jid)?),
        ..Default::default()
    })
}

/// whatsmeow `EncryptReaction`. The inner reaction does not carry the key (it is
/// the `target_message_key` of the wrapper instead).
pub fn encrypt_reaction(
    text: &str,
    target: &SecretTarget<'_>,
    reactor_jid: &str,
) -> Result<EncReactionMessage, MessageBuilderError> {
    let reaction = ReactionMessage {
        key: None,
        text: Some(text.to_string()),
        grouping_key: None,
        sender_timestamp_ms: Some(now_millis() as i64),
    };
    let (ct, iv) = encrypt_msg_secret(
        &reaction.encode_to_vec(),
        target.message_secret,
        target_id(target)?,
        target.orig_sender,
        reactor_jid,
        ENC_SECRET_REACTION,
    )?;
    Ok(EncReactionMessage {
        target_message_key: Some(target.key.to_proto()),
        enc_payload: Some(ct),
        enc_iv: Some(iv),
    })
}

/// Convenience wrapper: encrypted reaction wrapped in a [`Message`].
pub fn build_encrypted_reaction_message(
    text: &str,
    target: &SecretTarget<'_>,
    reactor_jid: &str,
) -> Result<Message, MessageBuilderError> {
    Ok(Message {
        enc_reaction_message: Some(encrypt_reaction(text, target, reactor_jid)?),
        ..Default::default()
    })
}

/// whatsmeow `DecryptReaction`. The returned reaction has its `key` filled from
/// `enc.target_message_key` when the payload omitted it.
pub fn decrypt_reaction(
    enc: &EncReactionMessage,
    message_secret: &[u8],
    orig_sender: &str,
    reactor_jid: &str,
) -> Result<ReactionMessage, MessageBuilderError> {
    let key = enc
        .target_message_key
        .as_ref()
        .ok_or(MessageBuilderError::MissingField("target_message_key"))?;
    let id = key
        .id
        .as_deref()
        .ok_or(MessageBuilderError::MissingField("target_message_key.id"))?;
    let plain = decrypt_msg_secret(
        enc.enc_payload.as_deref().unwrap_or_default(),
        enc.enc_iv.as_deref().unwrap_or_default(),
        message_secret,
        id,
        orig_sender,
        reactor_jid,
        ENC_SECRET_REACTION,
    )?;
    let mut reaction = ReactionMessage::decode(plain.as_slice())?;
    if reaction.key.is_none() {
        reaction.key = Some(key.clone());
    }
    Ok(reaction)
}

/// Encrypts an event response (RSVP) for an event message.
pub fn encrypt_event_response(
    response: &EventResponseMessage,
    event: &SecretTarget<'_>,
    responder_jid: &str,
) -> Result<EncEventResponseMessage, MessageBuilderError> {
    let (ct, iv) = encrypt_msg_secret(
        &response.encode_to_vec(),
        event.message_secret,
        target_id(event)?,
        event.orig_sender,
        responder_jid,
        ENC_SECRET_EVENT_RESPONSE,
    )?;
    Ok(EncEventResponseMessage {
        event_creation_message_key: Some(event.key.to_proto()),
        enc_payload: Some(ct),
        enc_iv: Some(iv),
    })
}

/// Generic decrypt of an encrypted event response using the secret of the event message.
pub fn decrypt_enc_event_response(
    enc: &EncEventResponseMessage,
    message_secret: &[u8],
    orig_sender: &str,
    responder_jid: &str,
) -> Result<EventResponseMessage, MessageBuilderError> {
    let id = enc
        .event_creation_message_key
        .as_ref()
        .and_then(|k| k.id.as_deref())
        .ok_or(MessageBuilderError::MissingField(
            "event_creation_message_key.id",
        ))?;
    let plain = decrypt_msg_secret(
        enc.enc_payload.as_deref().unwrap_or_default(),
        enc.enc_iv.as_deref().unwrap_or_default(),
        message_secret,
        id,
        orig_sender,
        responder_jid,
        ENC_SECRET_EVENT_RESPONSE,
    )?;
    Ok(EventResponseMessage::decode(plain.as_slice())?)
}

fn peer_data_protocol_message(req: PeerDataOperationRequestMessage) -> Message {
    Message {
        protocol_message: Some(
            ProtocolMessage {
                r#type: Some(protocol_message::Type::PeerDataOperationRequestMessage as i32),
                peer_data_operation_request_message: Some(req),
                ..Default::default()
            }
            .into(),
        ),
        ..Default::default()
    }
}

/// whatsmeow `BuildHistorySyncRequest`: asks the primary device for `count` messages
/// older than `oldest_msg_key`. `oldest_msg_timestamp_ms` is the oldest known
/// message's timestamp (whatsmeow passes unix seconds here despite the name; the
/// value is forwarded as is).
pub fn build_history_sync_request(
    oldest_msg_key: &WaMessageKey,
    oldest_msg_timestamp_ms: i64,
    count: i32,
) -> Message {
    peer_data_protocol_message(PeerDataOperationRequestMessage {
        peer_data_operation_request_type: Some(PeerDataOperationRequestType::HistorySyncOnDemand as i32),
        history_sync_on_demand_request: Some(HistorySyncOnDemandRequest {
            chat_jid: oldest_msg_key.remote_jid.clone(),
            oldest_msg_id: oldest_msg_key.id.clone(),
            oldest_msg_from_me: Some(oldest_msg_key.from_me.unwrap_or(false)),
            on_demand_msg_count: Some(count),
            oldest_msg_timestamp_ms: Some(oldest_msg_timestamp_ms),
            ..Default::default()
        }),
        ..Default::default()
    })
}

/// whatsmeow `BuildUnavailableMessageRequest`: asks the primary device to resend
/// messages that could not be decrypted / are only placeholders.
pub fn build_unavailable_message_request(keys: &[WaMessageKey]) -> Message {
    peer_data_protocol_message(PeerDataOperationRequestMessage {
        peer_data_operation_request_type: Some(
            PeerDataOperationRequestType::PlaceholderMessageResend as i32,
        ),
        placeholder_message_resend_request: keys
            .iter()
            .map(|k| PlaceholderMessageResendRequest {
                message_key: Some(k.to_proto()),
            })
            .collect(),
        ..Default::default()
    })
}

/// whatsmeow `BuildAppStateKeyRequest`-like helper: asks the primary device to
/// (re)share app state sync keys for the given raw key ids.
pub fn build_app_state_sync_key_request(key_ids: &[Vec<u8>]) -> Message {
    Message {
        protocol_message: Some(
            ProtocolMessage {
                r#type: Some(protocol_message::Type::AppStateSyncKeyRequest as i32),
                app_state_sync_key_request: Some(AppStateSyncKeyRequest {
                    key_ids: key_ids
                        .iter()
                        .map(|k| AppStateSyncKeyId {
                            key_id: Some(k.clone()),
                        })
                        .collect(),
                }),
                ..Default::default()
            }
            .into(),
        ),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::process_message::{
        decrypt_event_response, decrypt_poll_vote, EventDecryptContext, PollDecryptContext,
    };

    const CREATOR: &str = "573001111111@s.whatsapp.net";
    const VOTER: &str = "573002222222:7@s.whatsapp.net";

    fn poll_key() -> WaMessageKey {
        WaMessageKey {
            remote_jid: Some("120363000000000000@g.us".to_string()),
            from_me: Some(false),
            id: Some("POLL_MSG_1".to_string()),
            participant: Some(CREATOR.to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn poll_vote_roundtrip_with_existing_decrypt() {
        let secret = [7u8; 32];
        let key = poll_key();
        let target = SecretTarget {
            key: &key,
            orig_sender: CREATOR,
            message_secret: &secret,
        };
        let options = ["Yes".to_string(), "No".to_string()];
        let msg = build_poll_vote_message(&target, VOTER, &options[..1]).unwrap();
        let upd = msg.poll_update_message.unwrap();
        assert_eq!(
            upd.poll_creation_message_key.unwrap().id.as_deref(),
            Some("POLL_MSG_1")
        );
        let enc = upd.vote.unwrap();
        let decoded = decrypt_poll_vote(
            enc.enc_payload.as_deref().unwrap(),
            enc.enc_iv.as_deref().unwrap(),
            &PollDecryptContext {
                poll_creator_jid: CREATOR,
                poll_msg_id: "POLL_MSG_1",
                poll_enc_key: &secret,
                // device suffix is stripped on the encrypt side
                voter_jid: "573002222222@s.whatsapp.net",
            },
        )
        .unwrap();
        assert_eq!(decoded.selected_options, hash_poll_options(&options[..1]));
        assert_eq!(decoded.selected_options[0], sha256(b"Yes"));
    }

    #[test]
    fn poll_vote_wrong_secret_fails() {
        let key = poll_key();
        let target = SecretTarget {
            key: &key,
            orig_sender: CREATOR,
            message_secret: &[1u8; 32],
        };
        let upd = encrypt_poll_vote(&PollVoteMessage::default(), &target, VOTER).unwrap();
        let enc = upd.vote.unwrap();
        assert!(decrypt_poll_vote(
            enc.enc_payload.as_deref().unwrap(),
            enc.enc_iv.as_deref().unwrap(),
            &PollDecryptContext {
                poll_creator_jid: CREATOR,
                poll_msg_id: "POLL_MSG_1",
                poll_enc_key: &[2u8; 32],
                voter_jid: "573002222222@s.whatsapp.net",
            },
        )
        .is_err());
    }

    #[test]
    fn reaction_roundtrip() {
        let secret = [9u8; 32];
        let key = poll_key();
        let target = SecretTarget {
            key: &key,
            orig_sender: CREATOR,
            message_secret: &secret,
        };
        let enc = encrypt_reaction("👍", &target, VOTER).unwrap();
        assert_eq!(enc.enc_iv.as_ref().unwrap().len(), 12);
        let reaction = decrypt_reaction(&enc, &secret, CREATOR, VOTER).unwrap();
        assert_eq!(reaction.text.as_deref(), Some("👍"));
        assert_eq!(reaction.key.unwrap().id.as_deref(), Some("POLL_MSG_1"));
        assert!(decrypt_reaction(&enc, &secret, CREATOR, CREATOR).is_err());
    }

    #[test]
    fn event_response_roundtrip() {
        let secret = [3u8; 32];
        let key = WaMessageKey {
            id: Some("EVT_1".to_string()),
            ..poll_key()
        };
        let target = SecretTarget {
            key: &key,
            orig_sender: CREATOR,
            message_secret: &secret,
        };
        let resp = EventResponseMessage {
            response: Some(1),
            timestamp_ms: Some(1234),
            ..Default::default()
        };
        let enc = encrypt_event_response(&resp, &target, VOTER).unwrap();
        let back = decrypt_enc_event_response(&enc, &secret, CREATOR, VOTER).unwrap();
        assert_eq!(back, resp);
        // and with the pre-existing decrypt helper
        let back2 = decrypt_event_response(
            enc.enc_payload.as_deref().unwrap(),
            enc.enc_iv.as_deref().unwrap(),
            &EventDecryptContext {
                event_creator_jid: CREATOR,
                event_msg_id: "EVT_1",
                event_enc_key: &secret,
                responder_jid: "573002222222@s.whatsapp.net",
            },
        )
        .unwrap();
        assert_eq!(back2, resp);
    }

    #[test]
    fn history_sync_request_shape() {
        let key = WaMessageKey {
            remote_jid: Some("573001111111@s.whatsapp.net".to_string()),
            from_me: Some(true),
            id: Some("OLDEST".to_string()),
            ..Default::default()
        };
        let msg = build_history_sync_request(&key, 1_700_000_000, 50);
        let pm = msg.protocol_message.unwrap();
        assert_eq!(
            pm.r#type,
            Some(protocol_message::Type::PeerDataOperationRequestMessage as i32)
        );
        let req = pm.peer_data_operation_request_message.unwrap();
        assert_eq!(
            req.peer_data_operation_request_type,
            Some(PeerDataOperationRequestType::HistorySyncOnDemand as i32)
        );
        let h = req.history_sync_on_demand_request.unwrap();
        assert_eq!(h.chat_jid.as_deref(), Some("573001111111@s.whatsapp.net"));
        assert_eq!(h.oldest_msg_id.as_deref(), Some("OLDEST"));
        assert_eq!(h.oldest_msg_from_me, Some(true));
        assert_eq!(h.on_demand_msg_count, Some(50));
        assert_eq!(h.oldest_msg_timestamp_ms, Some(1_700_000_000));
    }

    #[test]
    fn unavailable_request_and_key_request_shape() {
        let k1 = poll_key();
        let msg = build_unavailable_message_request(std::slice::from_ref(&k1));
        let req = msg
            .protocol_message
            .unwrap()
            .peer_data_operation_request_message
            .unwrap();
        assert_eq!(
            req.peer_data_operation_request_type,
            Some(PeerDataOperationRequestType::PlaceholderMessageResend as i32)
        );
        assert_eq!(req.placeholder_message_resend_request.len(), 1);
        assert_eq!(
            req.placeholder_message_resend_request[0]
                .message_key
                .as_ref()
                .unwrap()
                .id
                .as_deref(),
            Some("POLL_MSG_1")
        );

        let m = build_app_state_sync_key_request(&[vec![1, 2, 3]]);
        let pm = m.protocol_message.unwrap();
        assert_eq!(
            pm.r#type,
            Some(protocol_message::Type::AppStateSyncKeyRequest as i32)
        );
        assert_eq!(
            pm.app_state_sync_key_request.unwrap().key_ids[0].key_id,
            Some(vec![1, 2, 3])
        );
    }
}
