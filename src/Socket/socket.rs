use super::caches::GroupMetadataCache;
use crate::defaults::{NOISE_WA_HEADER, TIME_MS_DAY, TIME_MS_WEEK};
use crate::proto::{handshake_message, HandshakeMessage};
use crate::socket::client::{
    WebSocketClient, WebSocketError, WebSocketEvent, WebSocketReceiver, WebSocketSender,
};
use crate::types::{
    AuthenticationCreds, ConnectionState, ConnectionUpdate, ContactInfo, DisconnectReason,
    LastDisconnect, SocketConfig, SocketEvent,
};
use crate::utils::{
    aes_decrypt_ctr, aes_encrypt_ctr, aes_encrypt_gcm, build_ack_stanza, build_pairing_qr_data,
    bytes_to_crockford, configure_successful_pairing, derive_pairing_code_key, generate_login_node,
    generate_md_tag_prefix, generate_registration_node, get_companion_platform_id,
    get_error_code_from_stream_error, hkdf, now_millis, CryptoError, Curve, NoiseError, NoiseFrame,
    NoiseHandler, ValidateConnectionError,
};
use crate::wa_binary::{
    assert_node_error_free, encode_binary_node, get_binary_node_child,
    get_binary_node_child_buffer, get_binary_node_children, jid_encode, BinaryNode,
    BinaryNodeAttributes, BinaryNodeData, BinaryNodeError, JidServer, S_WHATSAPP_NET,
};
use base64::engine::general_purpose::{STANDARD as BASE64, URL_SAFE_NO_PAD as BASE64_URL};
use base64::Engine;
use prost::Message;
use rand::{rngs::OsRng, RngCore};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, RwLock as StdRwLock};
use std::time::Duration;
use thiserror::Error;
use tokio::sync::{broadcast, oneshot, Mutex as AsyncMutex, Notify};
use tokio::time::timeout;

#[derive(Debug, Error)]
pub enum SocketError {
    #[error("websocket error: {0}")]
    WebSocket(#[from] WebSocketError),
    #[error("noise error: {0}")]
    Noise(#[from] NoiseError),
    #[error("binary node error: {0}")]
    BinaryNode(#[from] BinaryNodeError),
    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("validate connection error: {0}")]
    ValidateConnection(#[from] ValidateConnectionError),
    #[error("protobuf decode error: {0}")]
    ProtoDecode(#[from] prost::DecodeError),
    #[error("connection closed")]
    ConnectionClosed,
    #[error("socket already started")]
    AlreadyStarted,
    #[error("handshake failed: {0}")]
    HandshakeFailed(String),
    #[error("query timed out")]
    TimedOut,
    #[error("invalid phone number: expected digits")]
    InvalidPhoneNumber,
    #[error("invalid custom pairing code: must be exactly 8 alphanumeric chars")]
    InvalidPairingCode,
    #[error("invalid companion registration node: {0}")]
    InvalidCompanionReg(&'static str),
    #[error("background task failed: {0}")]
    TaskJoin(#[from] tokio::task::JoinError),
}

/// Cheap snapshot of the account's own JIDs (see [`WaSocket::me_jids`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeJids {
    pub id: String,
    pub lid: Option<String>,
}

struct ActiveSession {
    ws_sender: WebSocketSender,
    noise: NoiseHandler,
}

/// Upper bound of the keep-alive ping timeout.
const KEEP_ALIVE_PING_TIMEOUT_MS: u64 = 20_000;
/// Consecutive unanswered pings (with no inbound traffic) before the link is declared dead.
const KEEP_ALIVE_MAX_MISSED_PINGS: u32 = 2;

/// Registers a timed-out ping. Returns the new consecutive-miss count and whether the
/// connection should be ended. A timeout with inbound traffic since the ping resets the count.
fn keep_alive_register_ping(prev_misses: u32, no_traffic_since_ping: bool, max_misses: u32) -> (u32, bool) {
    if !no_traffic_since_ping {
        return (0, false);
    }
    let misses = prev_misses + 1;
    (misses, misses >= max_misses)
}

struct SocketInner {
    config: SocketConfig,
    uq_tag_id: String,
    epoch: AtomicU64,
    started: AtomicBool,
    closed: AtomicBool,
    qr_enabled: AtomicBool,
    qr_notify: Notify,
    last_date_recv_ms: AtomicU64,
    server_time_offset_ms: AtomicI64,
    session: StdMutex<Option<ActiveSession>>,
    creds: AsyncMutex<AuthenticationCreds>,
    me: StdRwLock<Option<MeJids>>,
    pending_queries: StdMutex<HashMap<String, oneshot::Sender<BinaryNode>>>,
    events_tx: broadcast::Sender<SocketEvent>,
    group_cache: GroupMetadataCache,
}

#[derive(Clone)]
pub struct WaSocket {
    inner: Arc<SocketInner>,
}

fn sanitize_phone_number(phone_number: &str) -> Result<String, SocketError> {
    let digits: String = phone_number
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        return Err(SocketError::InvalidPhoneNumber);
    }
    Ok(digits)
}

fn normalize_pairing_code(custom_pairing_code: Option<&str>) -> Result<String, SocketError> {
    match custom_pairing_code {
        Some(code) => {
            let trimmed = code.trim();
            if trimmed.len() != 8 || !trimmed.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err(SocketError::InvalidPairingCode);
            }
            Ok(trimmed.to_ascii_uppercase())
        }
        None => {
            let mut rand_bytes = [0u8; 5];
            OsRng.fill_bytes(&mut rand_bytes);
            Ok(bytes_to_crockford(&rand_bytes))
        }
    }
}

fn normalize_x25519_pub(key: &[u8]) -> Result<[u8; 32], SocketError> {
    let raw = if key.len() == 33 && key[0] == 5 {
        &key[1..]
    } else if key.len() == 32 {
        key
    } else {
        return Err(SocketError::Crypto(CryptoError::InvalidKeyLength));
    };
    raw.try_into()
        .map_err(|_| SocketError::Crypto(CryptoError::InvalidKeyLength))
}

fn compute_wrapped_companion_ephemeral(
    pairing_code: &str,
    ephemeral_pub: &[u8],
) -> Result<Vec<u8>, SocketError> {
    let mut salt = [0u8; 32];
    let mut iv = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut iv);
    let key = derive_pairing_code_key(pairing_code, &salt);
    let ciphered = aes_encrypt_ctr(ephemeral_pub, &key, &iv)?;
    let mut wrapped = Vec::with_capacity(salt.len() + iv.len() + ciphered.len());
    wrapped.extend_from_slice(&salt);
    wrapped.extend_from_slice(&iv);
    wrapped.extend_from_slice(&ciphered);
    Ok(wrapped)
}

struct CompanionFinishMaterial {
    wrapped_bundle: Vec<u8>,
    adv_secret_b64: String,
    companion_identity_pub: Vec<u8>,
}

fn compute_companion_finish_material(
    pairing_code: &str,
    pairing_ephemeral_priv: &[u8],
    signed_identity_priv: &[u8],
    signed_identity_pub: &[u8],
    primary_identity_pub: &[u8],
    wrapped_primary_ephemeral: &[u8],
) -> Result<CompanionFinishMaterial, SocketError> {
    if wrapped_primary_ephemeral.len() < 80 {
        return Err(SocketError::InvalidCompanionReg(
            "wrapped primary ephemeral pub shorter than 80 bytes",
        ));
    }
    let primary_identity_raw = normalize_x25519_pub(primary_identity_pub)?;
    let salt = &wrapped_primary_ephemeral[0..32];
    let iv = &wrapped_primary_ephemeral[32..48];
    let payload = &wrapped_primary_ephemeral[48..80];
    let secret_key = derive_pairing_code_key(pairing_code, salt);
    let code_pairing_pub = aes_decrypt_ctr(payload, &secret_key, iv)?;

    let companion_shared_key = Curve::shared_key(pairing_ephemeral_priv, &code_pairing_pub)?;
    let mut random = [0u8; 32];
    let mut link_code_salt = [0u8; 32];
    let mut encrypt_iv = [0u8; 12];
    OsRng.fill_bytes(&mut random);
    OsRng.fill_bytes(&mut link_code_salt);
    OsRng.fill_bytes(&mut encrypt_iv);

    let expanded = hkdf(
        &companion_shared_key,
        32,
        Some(&link_code_salt),
        b"link_code_pairing_key_bundle_encryption_key",
    )?;

    let mut encrypt_payload = Vec::with_capacity(
        signed_identity_pub.len() + primary_identity_raw.len() + random.len(),
    );
    encrypt_payload.extend_from_slice(signed_identity_pub);
    encrypt_payload.extend_from_slice(&primary_identity_raw);
    encrypt_payload.extend_from_slice(&random);

    let encrypted = aes_encrypt_gcm(&encrypt_payload, &expanded, &encrypt_iv, &[])?;
    let mut wrapped_bundle =
        Vec::with_capacity(link_code_salt.len() + encrypt_iv.len() + encrypted.len());
    wrapped_bundle.extend_from_slice(&link_code_salt);
    wrapped_bundle.extend_from_slice(&encrypt_iv);
    wrapped_bundle.extend_from_slice(&encrypted);

    let identity_shared = Curve::shared_key(signed_identity_priv, &primary_identity_raw)?;
    let mut identity_payload =
        Vec::with_capacity(companion_shared_key.len() + identity_shared.len() + random.len());
    identity_payload.extend_from_slice(&companion_shared_key);
    identity_payload.extend_from_slice(&identity_shared);
    identity_payload.extend_from_slice(&random);
    let adv_secret_b64 = BASE64.encode(hkdf(&identity_payload, 32, None, b"adv_secret")?);

    Ok(CompanionFinishMaterial {
        wrapped_bundle,
        adv_secret_b64,
        companion_identity_pub: signed_identity_pub.to_vec(),
    })
}

/// Default capacity of the socket event broadcast channel. Large enough to absorb bursts
/// (offline message sync) without receivers hitting `RecvError::Lagged`.
pub const DEFAULT_EVENT_CHANNEL_CAPACITY: usize = 8192;

fn me_jids_from_creds(creds: &AuthenticationCreds) -> Option<MeJids> {
    creds.me.as_ref().map(|m| MeJids {
        id: m.id.clone(),
        lid: m.lid.clone(),
    })
}

impl WaSocket {
    /// Creates an unconnected [`WaSocket`] so callers can subscribe via [`Self::subscribe`]
    /// before starting the WebSocket and Noise handshake with [`Self::start`].
    pub fn new(config: SocketConfig, creds: AuthenticationCreds) -> Self {
        let (events_tx, _) = Self::event_channel(DEFAULT_EVENT_CHANNEL_CAPACITY);
        Self::new_with_events(config, creds, events_tx)
    }

    pub fn event_channel(
        capacity: usize,
    ) -> (
        broadcast::Sender<SocketEvent>,
        broadcast::Receiver<SocketEvent>,
    ) {
        broadcast::channel(capacity.max(16))
    }

    pub fn new_with_events(
        config: SocketConfig,
        creds: AuthenticationCreds,
        events_tx: broadcast::Sender<SocketEvent>,
    ) -> Self {
        let generate_qr = config.generate_qr;
        let me = me_jids_from_creds(&creds);
        let inner = Arc::new(SocketInner {
            config,
            uq_tag_id: generate_md_tag_prefix(),
            epoch: AtomicU64::new(1),
            started: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            qr_enabled: AtomicBool::new(generate_qr),
            qr_notify: Notify::new(),
            last_date_recv_ms: AtomicU64::new(now_millis()),
            server_time_offset_ms: AtomicI64::new(0),
            session: StdMutex::new(None),
            creds: AsyncMutex::new(creds),
            me: StdRwLock::new(me),
            pending_queries: StdMutex::new(HashMap::new()),
            events_tx,
            group_cache: GroupMetadataCache::default(),
        });
        Self { inner }
    }

    pub async fn connect(
        config: SocketConfig,
        creds: AuthenticationCreds,
    ) -> Result<Self, SocketError> {
        let socket = Self::new(config, creds);
        socket.start().await?;
        Ok(socket)
    }

    pub async fn connect_with_events(
        config: SocketConfig,
        creds: AuthenticationCreds,
        events_tx: broadcast::Sender<SocketEvent>,
    ) -> Result<Self, SocketError> {
        let socket = Self::new_with_events(config, creds, events_tx);
        socket.start().await?;
        Ok(socket)
    }

    /// Starts the WebSocket connection, Noise handshake, and background loops for a socket
    /// created with [`Self::new`] or [`Self::new_with_events`].
    pub async fn start(&self) -> Result<(), SocketError> {
        if self.inner.closed.load(Ordering::SeqCst) {
            return Err(SocketError::ConnectionClosed);
        }
        if self.inner.started.swap(true, Ordering::SeqCst) {
            return Err(SocketError::AlreadyStarted);
        }

        let _ = self
            .inner
            .events_tx
            .send(SocketEvent::ConnectionUpdate(ConnectionUpdate {
                connection: Some(ConnectionState::Connecting),
                received_pending_notifications: Some(false),
                ..Default::default()
            }));

        match self.perform_handshake().await {
            Ok((active, ws_receiver, buffered_frames)) => {
                {
                    let mut guard = self.inner.session.lock().unwrap();
                    *guard = Some(active);
                }
                self.inner
                    .last_date_recv_ms
                    .store(now_millis(), Ordering::SeqCst);

                for frame in buffered_frames {
                    if let NoiseFrame::Node(node) = frame {
                        self.handle_incoming_node(node).await;
                    }
                }

                self.spawn_read_loop(ws_receiver);
                self.spawn_keep_alive_loop();
                Ok(())
            }
            Err(err) => {
                self.end(
                    Some(err.to_string()),
                    Some(DisconnectReason::ConnectionClosed as u16),
                )
                .await;
                Err(err)
            }
        }
    }

    async fn perform_handshake(
        &self,
    ) -> Result<(ActiveSession, WebSocketReceiver, Vec<NoiseFrame>), SocketError> {
        let creds = self.inner.creds.lock().await.clone();
        let config = self.inner.config.clone();

        let mut url = config.wa_websocket_url.clone();
        if url.starts_with("wss://") {
            if let Some(routing_info) = &creds.routing_info {
                let encoded = BASE64_URL.encode(routing_info);
                let sep = if url.contains('?') { '&' } else { '?' };
                url.push_str(&format!("{}ED={}", sep, encoded));
            }
        }

        let mut ws = WebSocketClient::new(url, config.clone());
        ws.connect().await?;
        let (ws_sender, mut ws_receiver) = ws.split().ok_or(SocketError::ConnectionClosed)?;

        let ephemeral_key_pair = Curve::generate_key_pair();
        let mut noise = NoiseHandler::new(
            ephemeral_key_pair.clone(),
            &NOISE_WA_HEADER,
            creds.routing_info.as_deref(),
        );

        let hello_msg = HandshakeMessage {
            client_hello: Some(handshake_message::ClientHello {
                ephemeral: Some(ephemeral_key_pair.public),
                ..Default::default()
            }),
            ..Default::default()
        };
        let hello_frame = noise.encode_frame(&hello_msg.encode_to_vec())?;
        if !ws_sender.send_bytes(hello_frame) {
            return Err(SocketError::ConnectionClosed);
        }

        let server_hello_raw =
            Self::wait_handshake_frame(&mut ws_receiver, &mut noise, config.connect_timeout_ms)
                .await?;
        let handshake = HandshakeMessage::decode(server_hello_raw.as_slice())?;
        let server_hello = handshake
            .server_hello
            .ok_or_else(|| SocketError::HandshakeFailed("missing serverHello".to_string()))?;

        let key_enc = noise.process_handshake(&server_hello, &creds.noise_key)?;

        let client_payload = if creds.registered {
            match &creds.me {
                Some(me) => generate_login_node(&me.id, &config)?,
                None => generate_registration_node(&creds.signal_creds(), &config),
            }
        } else {
            generate_registration_node(&creds.signal_creds(), &config)
        };
        let payload_enc = noise.encrypt(&client_payload.encode_to_vec())?;

        let client_finish = HandshakeMessage {
            client_finish: Some(handshake_message::ClientFinish {
                r#static: Some(key_enc),
                payload: Some(payload_enc),
                ..Default::default()
            }),
            ..Default::default()
        };
        let finish_frame = noise.encode_frame(&client_finish.encode_to_vec())?;
        if !ws_sender.send_bytes(finish_frame) {
            return Err(SocketError::ConnectionClosed);
        }

        noise.finish_init()?;
        let buffered_frames = noise.decode_frame(&[])?;

        Ok((ActiveSession { ws_sender, noise }, ws_receiver, buffered_frames))
    }

    async fn wait_handshake_frame(
        ws_receiver: &mut WebSocketReceiver,
        noise: &mut NoiseHandler,
        timeout_ms: u64,
    ) -> Result<Vec<u8>, SocketError> {
        let dur = Duration::from_millis(timeout_ms);
        timeout(dur, async {
            loop {
                match ws_receiver.recv().await {
                    Some(WebSocketEvent::Open) => continue,
                    Some(WebSocketEvent::Message(data)) => {
                        let frames = noise.decode_frame(&data)?;
                        for frame in frames {
                            if let NoiseFrame::Raw(raw) = frame {
                                return Ok(raw);
                            }
                        }
                    }
                    Some(WebSocketEvent::Error(err)) => {
                        return Err(SocketError::HandshakeFailed(err));
                    }
                    Some(WebSocketEvent::Close(reason)) => {
                        return Err(SocketError::HandshakeFailed(
                            reason.unwrap_or_else(|| "closed during handshake".to_string()),
                        ));
                    }
                    None => return Err(SocketError::ConnectionClosed),
                    _ => {}
                }
            }
        })
        .await
        .map_err(|_| SocketError::TimedOut)?
    }

    pub fn subscribe(&self) -> broadcast::Receiver<SocketEvent> {
        self.inner.events_tx.subscribe()
    }

    pub fn generate_message_tag(&self) -> String {
        let next = self.inner.epoch.fetch_add(1, Ordering::SeqCst);
        format!("{}{}", self.inner.uq_tag_id, next)
    }

    pub fn set_qr_enabled(&self, enabled: bool) {
        self.inner.qr_enabled.store(enabled, Ordering::SeqCst);
        if !enabled {
            self.inner.qr_notify.notify_waiters();
        }
    }

    pub fn is_qr_enabled(&self) -> bool {
        self.inner.qr_enabled.load(Ordering::SeqCst)
    }

    pub fn is_open(&self) -> bool {
        if self.inner.closed.load(Ordering::SeqCst) {
            return false;
        }
        let guard = self.inner.session.lock().unwrap();
        guard
            .as_ref()
            .map(|session| session.ws_sender.is_open())
            .unwrap_or(false)
    }

    pub fn peer_addr(&self) -> Option<std::net::SocketAddr> {
        let guard = self.inner.session.lock().unwrap();
        guard.as_ref().and_then(|s| s.ws_sender.peer_addr())
    }

    pub fn local_addr(&self) -> Option<std::net::SocketAddr> {
        let guard = self.inner.session.lock().unwrap();
        guard.as_ref().and_then(|s| s.ws_sender.local_addr())
    }

    /// Shared group metadata cache (participants / addressing mode / ephemeral) used by
    /// group sends; local group mutations should invalidate it.
    pub fn group_cache(&self) -> &GroupMetadataCache {
        &self.inner.group_cache
    }

    /// Drops the cached metadata of a group.
    pub fn invalidate_group_cache(&self, jid: &str) {
        self.inner.group_cache.invalidate(jid);
    }

    pub async fn ping_ms(&self, timeout_ms: Option<u64>) -> Result<f64, SocketError> {
        let start = std::time::Instant::now();
        let ping_iq = BinaryNode {
            tag: "iq".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("to".to_string(), S_WHATSAPP_NET.to_string()),
                ("type".to_string(), "get".to_string()),
                ("xmlns".to_string(), "w:p".to_string()),
            ]),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: "ping".to_string(),
                attrs: BinaryNodeAttributes::new(),
                content: None,
            }])),
        };
        self.query(ping_iq, timeout_ms.or(Some(3_000))).await?;
        Ok(start.elapsed().as_secs_f64() * 1000.0)
    }

    pub async fn creds(&self) -> AuthenticationCreds {
        self.inner.creds.lock().await.clone()
    }

    /// Cheap, lock-light accessor for the account's own JIDs. Prefer this over
    /// [`Self::creds`] on hot paths: it does not clone the whole credential set.
    pub fn me_jids(&self) -> Option<MeJids> {
        self.inner.me.read().unwrap().clone()
    }

    fn sync_me(&self, creds: &AuthenticationCreds) {
        *self.inner.me.write().unwrap() = me_jids_from_creds(creds);
    }

    /// Mutates the credentials under the creds lock, re-syncs [`Self::me_jids`] and emits
    /// `SocketEvent::CredsUpdate` with the new snapshot (persist it like any other update).
    pub async fn update_creds<F: FnOnce(&mut AuthenticationCreds)>(&self, f: F) {
        let mut creds = self.inner.creds.lock().await;
        f(&mut creds);
        self.sync_me(&creds);
        let snapshot = creds.clone();
        let _ = self
            .inner
            .events_tx
            .send(SocketEvent::CredsUpdate(Box::new(snapshot)));
    }

    pub async fn update_adv_secret_key(&self, adv_secret_key: String) {
        let mut creds = self.inner.creds.lock().await;
        creds.adv_secret_key = adv_secret_key;
        let snapshot = creds.clone();
        let _ = self
            .inner
            .events_tx
            .send(SocketEvent::CredsUpdate(Box::new(snapshot)));
    }

    pub fn send_raw_message(&self, data: &[u8]) -> Result<(), SocketError> {
        if self.inner.closed.load(Ordering::SeqCst) {
            return Err(SocketError::ConnectionClosed);
        }
        let (ws_sender, frame) = {
            let mut guard = self.inner.session.lock().unwrap();
            let session = guard.as_mut().ok_or(SocketError::ConnectionClosed)?;
            if !session.ws_sender.is_open() {
                return Err(SocketError::ConnectionClosed);
            }
            let frame = session.noise.encode_frame(data)?;
            (session.ws_sender.clone(), frame)
        };
        if !ws_sender.send_bytes(frame) {
            return Err(SocketError::ConnectionClosed);
        }
        Ok(())
    }

    pub fn send_node(&self, frame: &BinaryNode) -> Result<(), SocketError> {
        let buff = encode_binary_node(frame)?;
        self.send_raw_message(&buff)
    }

    pub async fn query(
        &self,
        mut node: BinaryNode,
        timeout_ms: Option<u64>,
    ) -> Result<BinaryNode, SocketError> {
        let msg_id = match node.attrs.get("id") {
            Some(id) if !id.is_empty() => id.clone(),
            _ => {
                let id = self.generate_message_tag();
                node.attrs.insert("id".to_string(), id.clone());
                id
            }
        };

        let (tx, rx) = oneshot::channel();
        self.inner
            .pending_queries
            .lock()
            .unwrap()
            .insert(msg_id.clone(), tx);

        if let Err(err) = self.send_node(&node) {
            self.inner.pending_queries.lock().unwrap().remove(&msg_id);
            return Err(err);
        }

        let wait_ms = timeout_ms.unwrap_or(self.inner.config.default_query_timeout_ms);
        let response = match timeout(Duration::from_millis(wait_ms), rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => return Err(SocketError::ConnectionClosed),
            Err(_) => {
                self.inner.pending_queries.lock().unwrap().remove(&msg_id);
                return Err(SocketError::TimedOut);
            }
        };

        assert_node_error_free(&response)?;
        Ok(response)
    }

    pub async fn send_passive_iq(&self, active: bool) -> Result<BinaryNode, SocketError> {
        let tag = if active { "active" } else { "passive" };
        self.query(
            BinaryNode {
                tag: "iq".to_string(),
                attrs: BinaryNodeAttributes::from([
                    ("to".to_string(), S_WHATSAPP_NET.to_string()),
                    ("xmlns".to_string(), "passive".to_string()),
                    ("type".to_string(), "set".to_string()),
                ]),
                content: Some(BinaryNodeData::List(vec![BinaryNode {
                    tag: tag.to_string(),
                    attrs: BinaryNodeAttributes::new(),
                    content: None,
                }])),
            },
            None,
        )
        .await
    }

    pub async fn request_pairing_code(
        &self,
        phone_number: &str,
        custom_pairing_code: Option<&str>,
    ) -> Result<String, SocketError> {
        self.set_qr_enabled(false);
        if !self.is_open() {
            return Err(SocketError::ConnectionClosed);
        }

        let phone_digits = sanitize_phone_number(phone_number)?;
        let pairing_code = normalize_pairing_code(custom_pairing_code)?;

        let (me_id, pairing_ephemeral_pub, noise_pub) = {
            let mut creds = self.inner.creds.lock().await;
            creds.pairing_code = Some(pairing_code.clone());
            let jid = jid_encode(Some(&phone_digits), &JidServer::SWhatsappNet, None, None);
            creds.me = Some(ContactInfo {
                id: jid.clone(),
                name: Some("~".to_string()),
                lid: None,
            });
            self.sync_me(&creds);
            let snapshot = creds.clone();
            let _ = self
                .inner
                .events_tx
                .send(SocketEvent::CredsUpdate(Box::new(snapshot)));
            (
                jid,
                creds.pairing_ephemeral_key_pair.public.clone(),
                creds.noise_key.public.clone(),
            )
        };

        let code_for_kdf = pairing_code.clone();
        let wrapped_ephemeral = tokio::task::spawn_blocking(move || {
            compute_wrapped_companion_ephemeral(&code_for_kdf, &pairing_ephemeral_pub)
        })
        .await??;

        let browser = &self.inner.config.browser;
        let node = BinaryNode {
            tag: "iq".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("to".to_string(), S_WHATSAPP_NET.to_string()),
                ("type".to_string(), "set".to_string()),
                ("id".to_string(), self.generate_message_tag()),
                ("xmlns".to_string(), "md".to_string()),
            ]),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: "link_code_companion_reg".to_string(),
                attrs: BinaryNodeAttributes::from([
                    ("jid".to_string(), me_id),
                    ("stage".to_string(), "companion_hello".to_string()),
                    (
                        "should_show_push_notification".to_string(),
                        "true".to_string(),
                    ),
                ]),
                content: Some(BinaryNodeData::List(vec![
                    BinaryNode {
                        tag: "link_code_pairing_wrapped_companion_ephemeral_pub".to_string(),
                        attrs: BinaryNodeAttributes::new(),
                        content: Some(BinaryNodeData::Bytes(wrapped_ephemeral)),
                    },
                    BinaryNode {
                        tag: "companion_server_auth_key_pub".to_string(),
                        attrs: BinaryNodeAttributes::new(),
                        content: Some(BinaryNodeData::Bytes(noise_pub)),
                    },
                    BinaryNode {
                        tag: "companion_platform_id".to_string(),
                        attrs: BinaryNodeAttributes::new(),
                        content: Some(BinaryNodeData::String(get_companion_platform_id(browser))),
                    },
                    BinaryNode {
                        tag: "companion_platform_display".to_string(),
                        attrs: BinaryNodeAttributes::new(),
                        content: Some(BinaryNodeData::String(format!(
                            "{} ({})",
                            browser[1], browser[0]
                        ))),
                    },
                    BinaryNode {
                        tag: "link_code_pairing_nonce".to_string(),
                        attrs: BinaryNodeAttributes::new(),
                        content: Some(BinaryNodeData::String("0".to_string())),
                    },
                ])),
            }])),
        };

        let response = self.query(node, Some(15_000)).await?;
        assert_node_error_free(&response)?;
        Ok(pairing_code)
    }

    pub fn get_unified_session_id(&self) -> String {
        let offset_ms = 3 * TIME_MS_DAY as i128;
        let now = now_millis() as i128
            + self.inner.server_time_offset_ms.load(Ordering::SeqCst) as i128;
        let id = (now + offset_ms).rem_euclid(TIME_MS_WEEK as i128);
        id.to_string()
    }

    pub fn send_unified_session(&self) -> Result<(), SocketError> {
        if !self.is_open() {
            return Ok(());
        }
        let node = BinaryNode {
            tag: "ib".to_string(),
            attrs: BinaryNodeAttributes::new(),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: "unified_session".to_string(),
                attrs: BinaryNodeAttributes::from([("id".to_string(), self.get_unified_session_id())]),
                content: None,
            }])),
        };
        self.send_node(&node)
    }

    pub async fn logout(&self, msg: Option<&str>) -> Result<(), SocketError> {
        let jid = { self.inner.creds.lock().await.me.as_ref().map(|m| m.id.clone()) };
        if let Some(jid) = jid {
            let _ = self.send_node(&BinaryNode {
                tag: "iq".to_string(),
                attrs: BinaryNodeAttributes::from([
                    ("to".to_string(), S_WHATSAPP_NET.to_string()),
                    ("type".to_string(), "set".to_string()),
                    ("id".to_string(), self.generate_message_tag()),
                    ("xmlns".to_string(), "md".to_string()),
                ]),
                content: Some(BinaryNodeData::List(vec![BinaryNode {
                    tag: "remove-companion-device".to_string(),
                    attrs: BinaryNodeAttributes::from([
                        ("jid".to_string(), jid),
                        ("reason".to_string(), "user_initiated".to_string()),
                    ]),
                    content: None,
                }])),
            });
        }
        self.end(
            Some(msg.unwrap_or("Intentional Logout").to_string()),
            Some(DisconnectReason::LoggedOut as u16),
        )
        .await;
        Ok(())
    }

    pub async fn end(&self, error: Option<String>, status_code: Option<u16>) {
        if self.inner.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        self.set_qr_enabled(false);
        let ws_sender = {
            let mut guard = self.inner.session.lock().unwrap();
            guard.take().map(|s| s.ws_sender)
        };
        if let Some(sender) = ws_sender {
            sender.close();
        }
        self.inner.pending_queries.lock().unwrap().clear();
        let _ = self
            .inner
            .events_tx
            .send(SocketEvent::ConnectionUpdate(ConnectionUpdate {
                connection: Some(ConnectionState::Close),
                last_disconnect: Some(LastDisconnect {
                    error,
                    status_code,
                    timestamp_ms: now_millis(),
                }),
                ..Default::default()
            }));
    }

    fn update_server_time_offset(&self, node: &BinaryNode) {
        if let Some(t_val) = node.attrs.get("t").and_then(|s| s.parse::<i64>().ok()) {
            if t_val > 0 {
                let local_ms = now_millis() as i64;
                let offset = t_val.saturating_mul(1000).saturating_sub(local_ms);
                self.inner
                    .server_time_offset_ms
                    .store(offset, Ordering::SeqCst);
            }
        }
    }

    fn spawn_read_loop(&self, mut ws_receiver: WebSocketReceiver) {
        let socket = self.clone();
        tokio::spawn(async move {
            while let Some(event) = ws_receiver.recv().await {
                if socket.inner.closed.load(Ordering::SeqCst) {
                    break;
                }
                match event {
                    WebSocketEvent::Message(data) => {
                        let decoded = {
                            let mut guard = socket.inner.session.lock().unwrap();
                            match guard.as_mut() {
                                Some(session) => session.noise.decode_frame(&data),
                                None => break,
                            }
                        };
                        match decoded {
                            Ok(frames) => {
                                socket
                                    .inner
                                    .last_date_recv_ms
                                    .store(now_millis(), Ordering::SeqCst);
                                for frame in frames {
                                    if let NoiseFrame::Node(node) = frame {
                                        socket.handle_incoming_node(node).await;
                                    }
                                }
                            }
                            Err(err) => {
                                socket
                                    .end(
                                        Some(err.to_string()),
                                        Some(DisconnectReason::BadSession as u16),
                                    )
                                    .await;
                                break;
                            }
                        }
                    }
                    WebSocketEvent::Error(err) => {
                        socket
                            .end(Some(err), Some(DisconnectReason::ConnectionClosed as u16))
                            .await;
                        break;
                    }
                    WebSocketEvent::Close(reason) => {
                        socket
                            .end(
                                reason.or_else(|| Some("Connection Terminated".to_string())),
                                Some(DisconnectReason::ConnectionClosed as u16),
                            )
                            .await;
                        break;
                    }
                    _ => {}
                }
            }
        });
    }

    fn spawn_keep_alive_loop(&self) {
        let socket = self.clone();
        let interval_ms = self.inner.config.keep_alive_interval_ms;
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_millis(interval_ms));
            ticker.tick().await;
            let mut missed_pings: u32 = 0;
            loop {
                ticker.tick().await;
                if socket.inner.closed.load(Ordering::SeqCst) {
                    break;
                }
                let last = socket.inner.last_date_recv_ms.load(Ordering::SeqCst);
                let diff = now_millis().saturating_sub(last);
                if diff > interval_ms + 5000 {
                    socket
                        .end(
                            Some("Connection was lost".to_string()),
                            Some(DisconnectReason::ConnectionLost as u16),
                        )
                        .await;
                    break;
                }
                if socket.is_open() {
                    let ping_node = BinaryNode {
                        tag: "iq".to_string(),
                        attrs: BinaryNodeAttributes::from([
                            ("id".to_string(), socket.generate_message_tag()),
                            ("to".to_string(), S_WHATSAPP_NET.to_string()),
                            ("type".to_string(), "get".to_string()),
                            ("xmlns".to_string(), "w:p".to_string()),
                        ]),
                        content: Some(BinaryNodeData::List(vec![BinaryNode {
                            tag: "ping".to_string(),
                            attrs: BinaryNodeAttributes::new(),
                            content: None,
                        }])),
                    };
                    // Short timeout: a dead link must be detected promptly instead of
                    // blocking this loop for the default 60 s query timeout.
                    let ping_timeout_ms = interval_ms.min(KEEP_ALIVE_PING_TIMEOUT_MS);
                    let sent_at = now_millis();
                    match socket.query(ping_node, Some(ping_timeout_ms)).await {
                        Err(SocketError::TimedOut) => {
                            // Any inbound traffic during the wait proves the link is alive.
                            let last = socket.inner.last_date_recv_ms.load(Ordering::SeqCst);
                            let (misses, end) = keep_alive_register_ping(
                                missed_pings,
                                last < sent_at,
                                KEEP_ALIVE_MAX_MISSED_PINGS,
                            );
                            missed_pings = misses;
                            if end && !socket.inner.closed.load(Ordering::SeqCst) {
                                socket
                                    .end(
                                        Some("Connection was lost".to_string()),
                                        Some(DisconnectReason::ConnectionLost as u16),
                                    )
                                    .await;
                                break;
                            }
                        }
                        _ => missed_pings = 0,
                    }
                }
            }
        });
    }

    async fn handle_incoming_node(&self, node: BinaryNode) {
        if let Some(msg_id) = node.attrs.get("id") {
            let waiter = self.inner.pending_queries.lock().unwrap().remove(msg_id);
            if let Some(tx) = waiter {
                let _ = tx.send(node.clone());
            }
        }

        match node.tag.as_str() {
            "xmlstreamend" => {
                self.end(
                    Some("Connection Terminated by Server".to_string()),
                    Some(DisconnectReason::ConnectionClosed as u16),
                )
                .await;
                return;
            }
            "stream:error" => {
                let (reason, status_code) = get_error_code_from_stream_error(&node);
                self.end(
                    Some(format!("Stream Errored ({})", reason)),
                    Some(status_code),
                )
                .await;
                return;
            }
            "failure" => {
                let status_code = node
                    .attrs
                    .get("reason")
                    .and_then(|r| r.parse::<u16>().ok())
                    .unwrap_or(500);
                self.end(Some("Connection Failure".to_string()), Some(status_code))
                    .await;
                return;
            }
            "success" => {
                self.update_server_time_offset(&node);
                if let Some(lid) = node.attrs.get("lid").cloned() {
                    let mut creds = self.inner.creds.lock().await;
                    if let Some(me) = &mut creds.me {
                        me.lid = Some(lid);
                    }
                    self.sync_me(&creds);
                    let _ = self
                        .inner
                        .events_tx
                        .send(SocketEvent::CredsUpdate(Box::new(creds.clone())));
                }
                let socket = self.clone();
                tokio::spawn(async move {
                    let _ = socket.send_passive_iq(true).await;
                });
                let _ = self
                    .inner
                    .events_tx
                    .send(SocketEvent::ConnectionUpdate(ConnectionUpdate {
                        connection: Some(ConnectionState::Open),
                        ..Default::default()
                    }));
                let _ = self.send_unified_session();
            }
            "iq" => {
                if node.attrs.get("type").map(|s| s.as_str()) == Some("set")
                    && get_binary_node_child(Some(&node), "pair-device").is_some()
                {
                    self.handle_pair_device(&node).await;
                } else if get_binary_node_child(Some(&node), "pair-success").is_some() {
                    self.handle_pair_success(&node).await;
                }
            }
            "notification" => {
                if node.attrs.get("type").map(|s| s.as_str()) == Some("link_code_companion_reg") {
                    let socket = self.clone();
                    let stanza = node.clone();
                    tokio::spawn(async move {
                        socket.process_link_code_companion_reg_stanza(&stanza).await;
                    });
                }
            }
            "ib" => {
                if get_binary_node_child(Some(&node), "downgrade_webclient").is_some() {
                    self.end(
                        Some("Multi-device beta not joined".to_string()),
                        Some(DisconnectReason::MultideviceMismatch as u16),
                    )
                    .await;
                    return;
                }
                if get_binary_node_child(Some(&node), "offline_preview").is_some() {
                    let _ = self.send_node(&BinaryNode {
                        tag: "ib".to_string(),
                        attrs: BinaryNodeAttributes::new(),
                        content: Some(BinaryNodeData::List(vec![BinaryNode {
                            tag: "offline_batch".to_string(),
                            attrs: BinaryNodeAttributes::from([(
                                "count".to_string(),
                                "100".to_string(),
                            )]),
                            content: None,
                        }])),
                    });
                }
                if let Some(edge_routing) = get_binary_node_child(Some(&node), "edge_routing") {
                    if let Some(routing_info) =
                        get_binary_node_child(Some(edge_routing), "routing_info")
                    {
                        if let Some(BinaryNodeData::Bytes(bytes)) = &routing_info.content {
                            let mut creds = self.inner.creds.lock().await;
                            creds.routing_info = Some(bytes.clone());
                            let _ = self
                                .inner
                                .events_tx
                                .send(SocketEvent::CredsUpdate(Box::new(creds.clone())));
                        }
                    }
                }
                if get_binary_node_child(Some(&node), "offline").is_some() {
                    let _ = self
                        .inner
                        .events_tx
                        .send(SocketEvent::ConnectionUpdate(ConnectionUpdate {
                            received_pending_notifications: Some(true),
                            ..Default::default()
                        }));
                }
            }
            _ => {}
        }

        let _ = self.inner.events_tx.send(SocketEvent::Node(node));
    }

    async fn process_link_code_companion_reg_stanza(&self, stanza: &BinaryNode) {
        let me_id = {
            self.inner
                .creds
                .lock()
                .await
                .me
                .as_ref()
                .map(|m| m.id.clone())
                .unwrap_or_default()
        };
        match self.handle_link_code_companion_reg(stanza).await {
            Ok(()) => {
                let _ = self.send_node(&build_ack_stanza(stanza, None, &me_id));
            }
            Err(err) => {
                let _ = self.send_node(&build_ack_stanza(stanza, Some(500), &me_id));
                let _ = self
                    .inner
                    .events_tx
                    .send(SocketEvent::ConnectionUpdate(ConnectionUpdate {
                        connection: None,
                        last_disconnect: Some(LastDisconnect {
                            error: Some(format!("companion pairing failed: {err}")),
                            status_code: Some(DisconnectReason::BadSession as u16),
                            timestamp_ms: now_millis(),
                        }),
                        ..Default::default()
                    }));
            }
        }
    }

    async fn handle_link_code_companion_reg(
        &self,
        stanza: &BinaryNode,
    ) -> Result<(), SocketError> {
        let reg_node = get_binary_node_child(Some(stanza), "link_code_companion_reg")
            .ok_or(SocketError::InvalidCompanionReg("missing link_code_companion_reg node"))?;

        if let Some(stage) = reg_node.attrs.get("stage").map(|s| s.as_str()) {
            if stage != "primary_hello" {
                return Ok(());
            }
        }

        let ref_bytes = get_binary_node_child_buffer(Some(reg_node), "link_code_pairing_ref")
            .filter(|b| !b.is_empty())
            .ok_or(SocketError::InvalidCompanionReg("missing link_code_pairing_ref"))?
            .to_vec();
        let primary_identity_pub =
            get_binary_node_child_buffer(Some(reg_node), "primary_identity_pub")
                .ok_or(SocketError::InvalidCompanionReg("missing primary_identity_pub"))?
                .to_vec();
        let wrapped_ephemeral = get_binary_node_child_buffer(
            Some(reg_node),
            "link_code_pairing_wrapped_primary_ephemeral_pub",
        )
        .ok_or(SocketError::InvalidCompanionReg(
            "missing link_code_pairing_wrapped_primary_ephemeral_pub",
        ))?
        .to_vec();

        let (pairing_code, me_id, pairing_ephemeral_priv, signed_identity_priv, signed_identity_pub) = {
            let creds = self.inner.creds.lock().await;
            let pairing_code = creds
                .pairing_code
                .clone()
                .ok_or(SocketError::InvalidCompanionReg("missing local pairing_code in creds"))?;
            let me_id = creds
                .me
                .as_ref()
                .map(|m| m.id.clone())
                .ok_or(SocketError::InvalidCompanionReg("missing me jid in creds"))?;
            (
                pairing_code,
                me_id,
                creds.pairing_ephemeral_key_pair.private.clone(),
                creds.signed_identity_key.private.clone(),
                creds.signed_identity_key.public.clone(),
            )
        };

        let material = tokio::task::spawn_blocking(move || {
            compute_companion_finish_material(
                &pairing_code,
                &pairing_ephemeral_priv,
                &signed_identity_priv,
                &signed_identity_pub,
                &primary_identity_pub,
                &wrapped_ephemeral,
            )
        })
        .await??;

        self.update_adv_secret_key(material.adv_secret_b64).await;

        let iq = BinaryNode {
            tag: "iq".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("to".to_string(), S_WHATSAPP_NET.to_string()),
                ("type".to_string(), "set".to_string()),
                ("id".to_string(), self.generate_message_tag()),
                ("xmlns".to_string(), "md".to_string()),
            ]),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: "link_code_companion_reg".to_string(),
                attrs: BinaryNodeAttributes::from([
                    ("jid".to_string(), me_id),
                    ("stage".to_string(), "companion_finish".to_string()),
                ]),
                content: Some(BinaryNodeData::List(vec![
                    BinaryNode {
                        tag: "link_code_pairing_wrapped_key_bundle".to_string(),
                        attrs: BinaryNodeAttributes::new(),
                        content: Some(BinaryNodeData::Bytes(material.wrapped_bundle)),
                    },
                    BinaryNode {
                        tag: "companion_identity_public".to_string(),
                        attrs: BinaryNodeAttributes::new(),
                        content: Some(BinaryNodeData::Bytes(material.companion_identity_pub)),
                    },
                    BinaryNode {
                        tag: "link_code_pairing_ref".to_string(),
                        attrs: BinaryNodeAttributes::new(),
                        content: Some(BinaryNodeData::Bytes(ref_bytes)),
                    },
                ])),
            }])),
        };

        self.query(iq, Some(15_000)).await?;
        Ok(())
    }

    async fn handle_pair_device(&self, stanza: &BinaryNode) {
        if let Some(id) = stanza.attrs.get("id").cloned() {
            let _ = self.send_node(&BinaryNode {
                tag: "iq".to_string(),
                attrs: BinaryNodeAttributes::from([
                    ("to".to_string(), S_WHATSAPP_NET.to_string()),
                    ("type".to_string(), "result".to_string()),
                    ("id".to_string(), id),
                ]),
                content: None,
            });
        }

        if !self.is_qr_enabled() {
            return;
        }

        let pair_device = get_binary_node_child(Some(stanza), "pair-device");
        let refs: Vec<String> = get_binary_node_children(pair_device, "ref")
            .into_iter()
            .filter_map(|r| match &r.content {
                Some(BinaryNodeData::Bytes(b)) => Some(String::from_utf8_lossy(b).into_owned()),
                Some(BinaryNodeData::String(s)) => Some(s.clone()),
                _ => None,
            })
            .collect();

        if refs.is_empty() {
            return;
        }

        let (noise_b64, identity_b64, adv_b64) = {
            let creds = self.inner.creds.lock().await;
            (
                BASE64.encode(&creds.noise_key.public),
                BASE64.encode(&creds.signed_identity_key.public),
                creds.adv_secret_key.clone(),
            )
        };

        let socket = self.clone();
        tokio::spawn(async move {
            let mut wait_ms = 60_000u64;
            for ref_token in refs {
                if !socket.is_open() || !socket.is_qr_enabled() {
                    return;
                }
                let qr = build_pairing_qr_data(
                    &ref_token,
                    &noise_b64,
                    &identity_b64,
                    &adv_b64,
                    &socket.inner.config.browser,
                );
                let _ = socket
                    .inner
                    .events_tx
                    .send(SocketEvent::ConnectionUpdate(ConnectionUpdate {
                        qr: Some(qr),
                        ..Default::default()
                    }));

                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(wait_ms)) => {}
                    _ = socket.inner.qr_notify.notified() => {
                        return;
                    }
                }
                wait_ms = 20_000;
            }
            if socket.is_open() && socket.is_qr_enabled() {
                socket
                    .end(
                        Some("QR refs attempts ended".to_string()),
                        Some(DisconnectReason::ConnectionLost as u16),
                    )
                    .await;
            }
        });
    }

    async fn handle_pair_success(&self, stanza: &BinaryNode) {
        self.set_qr_enabled(false);
        self.update_server_time_offset(stanza);
        let pairing = {
            let creds = self.inner.creds.lock().await;
            configure_successful_pairing(
                stanza,
                &creds.adv_secret_key,
                &creds.signed_identity_key,
                &creds.signal_identities,
            )
        };

        match pairing {
            Ok(result) => {
                {
                    let mut creds = self.inner.creds.lock().await;
                    creds.account = Some(result.creds.account.encode_to_vec());
                    creds.me = Some(result.creds.me);
                    self.sync_me(&creds);
                    creds.signal_identities = result.creds.signal_identities;
                    creds.platform = result.creds.platform;
                    creds.pairing_code = None;
                    creds.registered = true;
                    let _ = self
                        .inner
                        .events_tx
                        .send(SocketEvent::CredsUpdate(Box::new(creds.clone())));
                }
                let _ = self
                    .inner
                    .events_tx
                    .send(SocketEvent::ConnectionUpdate(ConnectionUpdate {
                        is_new_login: Some(true),
                        qr: None,
                        ..Default::default()
                    }));
                let _ = self.send_node(&result.reply);
                let _ = self.send_unified_session();
            }
            Err(err) => {
                self.end(
                    Some(err.to_string()),
                    Some(DisconnectReason::BadSession as u16),
                )
                .await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn keep_alive_requires_consecutive_misses() {
        assert_eq!(keep_alive_register_ping(0, true, 2), (1, false));
        assert_eq!(keep_alive_register_ping(1, true, 2), (2, true));
        // Traffic since the ping resets the counter.
        assert_eq!(keep_alive_register_ping(1, false, 2), (0, false));
    }

    use super::*;
    use crate::types::init_auth_creds;
    use crate::utils::aes_decrypt_gcm;

    #[tokio::test]
    async fn test_pre_connect_subscription_and_qr_disable() {
        let config = SocketConfig {
            generate_qr: false,
            ..Default::default()
        };
        let creds = init_auth_creds().unwrap();

        let socket = WaSocket::new(config, creds);
        let mut rx = socket.subscribe();
        assert!(!socket.is_qr_enabled());

        // Simulate receiving pair-device while QR is disabled (without touching network).
        let pair_device = BinaryNode {
            tag: "iq".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("type".to_string(), "set".to_string()),
                ("id".to_string(), "pair-1".to_string()),
            ]),
            content: Some(BinaryNodeData::List(vec![BinaryNode {
                tag: "pair-device".to_string(),
                attrs: BinaryNodeAttributes::new(),
                content: Some(BinaryNodeData::List(vec![BinaryNode {
                    tag: "ref".to_string(),
                    attrs: BinaryNodeAttributes::new(),
                    content: Some(BinaryNodeData::String("ref-token-1".to_string())),
                }])),
            }])),
        };
        socket.handle_incoming_node(pair_device).await;

        // Subscriber subscribed before connect must receive the raw node and MUST NOT receive QR.
        let evt = rx.recv().await.unwrap();
        match evt {
            SocketEvent::Node(n) => assert_eq!(n.tag, "iq"),
            other => panic!("expected Node, got {other:?}"),
        }
        assert!(rx.try_recv().is_err());

        // End emits Close to pre-subscribed listeners immediately.
        socket
            .end(
                Some("done".to_string()),
                Some(DisconnectReason::ConnectionClosed as u16),
            )
            .await;
        match rx.recv().await.unwrap() {
            SocketEvent::ConnectionUpdate(u) => {
                assert_eq!(u.connection, Some(ConnectionState::Close));
                assert!(u.qr.is_none());
            }
            other => panic!("expected Close update, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_qr_enabled_emits_qr_before_disable() {
        let config = SocketConfig::default();
        let socket = WaSocket::new(config, init_auth_creds().unwrap());
        let mut rx = socket.subscribe();
        assert!(socket.is_qr_enabled());
        socket.set_qr_enabled(false);
        assert!(!socket.is_qr_enabled());
        socket.end(None, None).await;
        assert!(matches!(
            rx.recv().await.unwrap(),
            SocketEvent::ConnectionUpdate(ConnectionUpdate {
                connection: Some(ConnectionState::Close),
                ..
            })
        ));
    }

    #[test]
    fn test_me_jids_tracks_creds() {
        let mut creds = init_auth_creds().unwrap();
        creds.me = Some(ContactInfo {
            id: "1:2@s.whatsapp.net".to_string(),
            name: None,
            lid: None,
        });
        let socket = WaSocket::new(SocketConfig::default(), creds.clone());
        assert_eq!(socket.me_jids().unwrap().id, "1:2@s.whatsapp.net");
        assert!(socket.me_jids().unwrap().lid.is_none());
        creds.me.as_mut().unwrap().lid = Some("9:2@lid".to_string());
        socket.sync_me(&creds);
        assert_eq!(socket.me_jids().unwrap().lid.as_deref(), Some("9:2@lid"));
    }

    #[tokio::test]
    async fn test_update_creds_mutates_syncs_and_emits() {
        let mut creds = init_auth_creds().unwrap();
        creds.me = Some(ContactInfo {
            id: "1:2@s.whatsapp.net".to_string(),
            name: None,
            lid: None,
        });
        let socket = WaSocket::new(SocketConfig::default(), creds);
        let mut rx = socket.subscribe();
        socket
            .update_creds(|c| {
                c.my_app_state_key_id = Some("KEY1".to_string());
                c.me.as_mut().unwrap().lid = Some("9:2@lid".to_string());
            })
            .await;
        assert_eq!(
            socket.creds().await.my_app_state_key_id.as_deref(),
            Some("KEY1")
        );
        assert_eq!(socket.me_jids().unwrap().lid.as_deref(), Some("9:2@lid"));
        match rx.try_recv() {
            Ok(SocketEvent::CredsUpdate(c)) => {
                assert_eq!(c.my_app_state_key_id.as_deref(), Some("KEY1"))
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn test_phone_and_pairing_code_validation() {
        assert_eq!(
            sanitize_phone_number("+57 300-123-4567").unwrap(),
            "573001234567"
        );
        assert!(sanitize_phone_number("+-abc").is_err());
        assert_eq!(
            normalize_pairing_code(Some(" abcd1234 ")).unwrap(),
            "ABCD1234"
        );
        assert!(normalize_pairing_code(Some("short")).is_err());
        assert!(normalize_pairing_code(Some("abcd-123")).is_err());
    }

    #[test]
    fn test_companion_pairing_hello_and_finish_crypto_roundtrip() {
        let companion_creds = init_auth_creds().unwrap();
        let primary_identity = Curve::generate_key_pair();
        let primary_ephemeral = Curve::generate_key_pair();
        let pairing_code = "ABCD1234";

        // Companion wraps its ephemeral pub with pairing code
        let wrapped_companion = compute_wrapped_companion_ephemeral(
            pairing_code,
            &companion_creds.pairing_ephemeral_key_pair.public,
        )
        .unwrap();
        assert_eq!(wrapped_companion.len(), 80);

        // Primary unwraps companion ephemeral pub
        let c_salt = &wrapped_companion[0..32];
        let c_iv = &wrapped_companion[32..48];
        let c_cipher = &wrapped_companion[48..80];
        let c_key = derive_pairing_code_key(pairing_code, c_salt);
        let companion_ephemeral_pub = aes_decrypt_ctr(c_cipher, &c_key, c_iv).unwrap();
        assert_eq!(
            companion_ephemeral_pub,
            companion_creds.pairing_ephemeral_key_pair.public
        );

        // Primary wraps its ephemeral pub with pairing code (simulating primary_hello)
        let wrapped_primary =
            compute_wrapped_companion_ephemeral(pairing_code, &primary_ephemeral.public).unwrap();

        // Companion processes primary_hello -> computes companion_finish bundle + adv_secret
        let finish = compute_companion_finish_material(
            pairing_code,
            &companion_creds.pairing_ephemeral_key_pair.private,
            &companion_creds.signed_identity_key.private,
            &companion_creds.signed_identity_key.public,
            &primary_identity.public,
            &wrapped_primary,
        )
        .unwrap();

        // Primary decrypts wrapped_bundle and derives identical adv_secret
        assert!(finish.wrapped_bundle.len() > 44);
        let link_salt = &finish.wrapped_bundle[0..32];
        let gcm_iv = &finish.wrapped_bundle[32..44];
        let gcm_ct = &finish.wrapped_bundle[44..];
        let shared = Curve::shared_key(
            &primary_ephemeral.private,
            &companion_creds.pairing_ephemeral_key_pair.public,
        )
        .unwrap();
        let bundle_key = hkdf(
            &shared,
            32,
            Some(link_salt),
            b"link_code_pairing_key_bundle_encryption_key",
        )
        .unwrap();
        let plain = aes_decrypt_gcm(gcm_ct, &bundle_key, gcm_iv, &[]).unwrap();
        assert_eq!(plain.len(), 96);
        assert_eq!(&plain[0..32], companion_creds.signed_identity_key.public.as_slice());
        assert_eq!(&plain[32..64], primary_identity.public.as_slice());
        let random = &plain[64..96];

        let identity_shared = Curve::shared_key(
            &primary_identity.private,
            &companion_creds.signed_identity_key.public,
        )
        .unwrap();
        let mut expected_payload = Vec::with_capacity(96);
        expected_payload.extend_from_slice(&shared);
        expected_payload.extend_from_slice(&identity_shared);
        expected_payload.extend_from_slice(random);
        let expected_adv = BASE64.encode(hkdf(&expected_payload, 32, None, b"adv_secret").unwrap());
        assert_eq!(finish.adv_secret_b64, expected_adv);
    }

    #[tokio::test]
    async fn test_success_node_is_nonblocking_and_emits_open_immediately() {
        let config = SocketConfig::default();
        let socket = WaSocket::new(config, init_auth_creds().unwrap());
        let mut rx = socket.subscribe();

        let success_node = BinaryNode {
            tag: "success".to_string(),
            attrs: BinaryNodeAttributes::from([
                ("t".to_string(), "1700000100".to_string()),
                ("lid".to_string(), "12345@lid".to_string()),
            ]),
            content: None,
        };

        // Must complete immediately without awaiting send_passive_iq inline (prevents read-loop deadlock).
        let elapsed_ok = tokio::time::timeout(
            Duration::from_millis(200),
            socket.handle_incoming_node(success_node),
        )
        .await;
        assert!(
            elapsed_ok.is_ok(),
            "handle_incoming_node(success) deadlocked instead of returning immediately"
        );

        match rx.recv().await.unwrap() {
            SocketEvent::CredsUpdate(c) => {
                // `me` wasn't initialized on fresh creds, event emitted cleanly when `me` exists;
                // here CredsUpdate carries updated state without panicking.
                let _ = c;
            }
            SocketEvent::ConnectionUpdate(u) => {
                assert_eq!(u.connection, Some(ConnectionState::Open));
                return;
            }
            other => panic!("unexpected initial event: {other:?}"),
        }
        match rx.recv().await.unwrap() {
            SocketEvent::ConnectionUpdate(u) => {
                assert_eq!(u.connection, Some(ConnectionState::Open));
            }
            other => panic!("expected ConnectionState::Open, got {other:?}"),
        }
    }
}
