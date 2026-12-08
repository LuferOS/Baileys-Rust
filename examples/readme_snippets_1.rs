//! Fragmentos de código de las secciones 1-12 del README. Cada bloque `rust` del
//! README (salvo el quickstart) vive aquí dentro de una función para que el
//! compilador compruebe que sigue siendo válido. No está pensado para ejecutarse.
#![allow(dead_code)]

type AnyError = Box<dyn std::error::Error>;

// ---------------------------------------------------------------------------
// Sección 6. Autenticación y sesión
// ---------------------------------------------------------------------------

async fn snippet_6_1() -> Result<(), AnyError> {
    // BEGIN s6_1
    use baileys_rs::utils::{
        use_multi_file_auth_state, MultiFileAuthState, MultiFileAuthStateOptions,
    };

    // Valores por defecto: write-behind, lote cada 75 ms, 16 384 entradas en caché.
    let auth = use_multi_file_auth_state("auth_info").await?;

    // Opciones explícitas (equivale a la configuración por defecto).
    let auth_tuned = MultiFileAuthState::new_with_options(
        "auth_info_tuned",
        MultiFileAuthStateOptions {
            write_behind: true,
            flush_interval_ms: 75,
            max_cache_entries: 16_384,
        },
    )
    .await?;

    // Modo síncrono: cada `set_keys` escribe a disco antes de devolver.
    let auth_strict = MultiFileAuthState::new_with_options(
        "auth_info_strict",
        MultiFileAuthStateOptions {
            write_behind: false,
            ..Default::default()
        },
    )
    .await?;

    // Ajustes en caliente y diagnóstico.
    auth_tuned.set_write_behind(true);
    auth_tuned.set_flush_interval_ms(150);
    auth_tuned.set_max_cache_entries(4_096);
    println!(
        "write_behind={} pendientes={} en_cache={}",
        auth_tuned.write_behind_enabled(),
        auth_tuned.pending_writes(),
        auth_tuned.cached_entries()
    );

    // Antes de cerrar el proceso: fuerza las escrituras pendientes a disco.
    auth.flush().await?;
    auth_strict.flush().await?;
    // END s6_1
    Ok(())
}

async fn snippet_6_2() -> Result<(), AnyError> {
    // BEGIN s6_2
    use baileys_rs::socket::WaSocket;
    use baileys_rs::types::SocketConfig;
    use baileys_rs::utils::use_multi_file_auth_state;

    let auth = use_multi_file_auth_state("auth_pair").await?;
    let config = SocketConfig {
        generate_qr: false, // sin QR ni temporizador de expiración
        ..Default::default()
    };
    let socket = WaSocket::new(config, auth.creds.clone());
    let mut rx = socket.subscribe(); // suscribirse antes de start()
    socket.start().await?;

    // El número admite formato libre: solo se conservan los dígitos.
    // `None` genera un código aleatorio de 8 caracteres; `Some("MI8CODIG")` usa uno propio.
    let code = socket
        .request_pairing_code("+57 300 123 4567", None)
        .await?;
    println!("Código de vinculación: {}-{}", &code[..4], &code[4..]);

    // Consumir eventos y guardar credenciales hasta que el teléfono confirme.
    while let Ok(event) = rx.recv().await {
        if let baileys_rs::types::SocketEvent::CredsUpdate(creds) = event {
            auth.write_creds(&creds).await?;
        }
    }
    // END s6_2
    Ok(())
}

async fn snippet_6_3(messages: &baileys_rs::socket::MessagesSocket) -> Result<(), AnyError> {
    // BEGIN s6_3
    // Cierra la sesión en WhatsApp (elimina este dispositivo vinculado) y cierra el socket.
    messages.socket.logout(None).await?;
    // La librería NO borra la carpeta de sesión: hazlo tú para poder vincular de nuevo.
    tokio::fs::remove_dir_all("auth_info").await?;
    // END s6_3
    Ok(())
}

async fn snippet_6_4() -> Result<(), AnyError> {
    // BEGIN s6_4
    use baileys_rs::defaults::BAILEYS_VERSION;
    use baileys_rs::socket::{SubBotConfig, SubBotEvent, SubBotManager};

    // Una carpeta por cuenta. El gestor reconecta cada sesión por su cuenta.
    let manager = SubBotManager::new(2048); // capacidad del canal de eventos
    let mut events = manager.subscribe();

    for (id, phone) in [("ventas", "573001234567"), ("soporte", "573007654321")] {
        let mut cfg = SubBotConfig::new(id, format!("sessions/{id}"), BAILEYS_VERSION);
        cfg.pair_phone = Some(phone.to_string()); // vincula con código y sin QR
        manager.spawn(cfg).await?;
    }

    while let Ok(event) = events.recv().await {
        match event {
            SubBotEvent::PairingCode { session_id, code } => {
                println!("[{session_id}] código de vinculación: {code}");
            }
            SubBotEvent::Connected {
                session_id, jid, ..
            } => {
                println!("[{session_id}] conectado como {jid:?}");
            }
            SubBotEvent::Message {
                session_id,
                message,
                is_offline,
            } => {
                if !is_offline {
                    println!("[{session_id}] mensaje {:?}", message.key.id);
                }
            }
            SubBotEvent::Disconnected {
                session_id,
                status_code,
                will_reconnect,
            } => {
                println!(
                    "[{session_id}] desconectado ({status_code:?}); reconectará: {will_reconnect}"
                );
            }
            _ => {}
        }
    }

    manager.stop("ventas").await;
    manager.stop_all().await;
    // END s6_4
    Ok(())
}

// ---------------------------------------------------------------------------
// Sección 7. Configuración
// ---------------------------------------------------------------------------

async fn snippet_7_1() {
    // BEGIN s7_1
    use baileys_rs::types::SocketConfig;
    use baileys_rs::utils::{fetch_latest_wa_web_version, Browsers};
    use std::collections::HashMap;

    // Versión de WhatsApp Web: la última publicada o, si falla la red, la incluida en la librería.
    let latest = fetch_latest_wa_web_version(Some(10_000)).await;
    println!(
        "versión {:?} (última: {})",
        latest.version, latest.is_latest
    );

    let config = SocketConfig {
        version: latest.version,
        browser: Browsers::ubuntu("Chrome"),
        connect_timeout_ms: 30_000,
        keep_alive_interval_ms: 25_000,
        default_query_timeout_ms: 45_000,
        sync_full_history: false,
        push_name: Some("Mi Bot".to_string()),
        country_code: "CO".to_string(),
        headers: HashMap::new(),
        ..Default::default()
    };
    println!("{:?}", config.browser);
    // END s7_1
}

// ---------------------------------------------------------------------------
// Sección 8. Ajuste de rendimiento
// ---------------------------------------------------------------------------

async fn snippet_8_1(dir: &str) -> Result<(), AnyError> {
    // BEGIN s8_1
    use baileys_rs::signal::LibSignalRepository;
    use baileys_rs::socket::{MessagesRecvSocket, MessagesSocket, WaSocket};
    use baileys_rs::types::SocketConfig;
    use baileys_rs::utils::{MultiFileAuthState, MultiFileAuthStateOptions};
    use std::sync::Arc;
    use std::time::Duration;

    // Equipo con poca RAM o disco lento: caché más pequeña y lotes menos frecuentes.
    let auth = Arc::new(
        MultiFileAuthState::new_with_options(
            dir,
            MultiFileAuthStateOptions {
                write_behind: true,
                flush_interval_ms: 250,
                max_cache_entries: 4_096,
            },
        )
        .await?,
    );
    let socket = WaSocket::new(SocketConfig::default(), auth.creds.clone());
    let repo = Arc::new(LibSignalRepository::new(Arc::clone(&auth), None));
    let messages = Arc::new(MessagesSocket::new(socket, Arc::clone(&auth), repo));
    let recv = Arc::new(MessagesRecvSocket::new(Arc::clone(&messages)));

    // Bot con muchos grupos activos: conserva la lista de participantes 15 minutos.
    messages.set_group_cache_ttl(Duration::from_secs(15 * 60));

    // 2 workers bastan en 1-2 núcleos; sube el número si atiendes muchos chats a la vez.
    let _dispatcher = recv.spawn_node_dispatcher(messages.socket.subscribe(), 2);
    // END s8_1
    Ok(())
}

async fn snippet_8_2(
    messages: &baileys_rs::socket::MessagesSocket,
    events: &tokio::sync::broadcast::Receiver<baileys_rs::types::SocketEvent>,
) {
    // BEGIN s8_2
    // Latencia real hasta los servidores de WhatsApp (IQ de ping).
    if let Ok(ms) = messages.socket.ping_ms(Some(3_000)).await {
        println!("ping: {ms:.1} ms");
    }
    // Estado del almacén de claves: cambios sin escribir y entradas en memoria.
    println!(
        "pendientes en disco: {} | entradas en caché: {}",
        messages.auth.pending_writes(),
        messages.auth.cached_entries()
    );
    // Caché de grupos y mensajes enviados recientemente.
    println!("grupos en caché: {}", messages.socket.group_cache().len());
    println!("TTL de grupos: {:?}", messages.socket.group_cache().ttl());
    // Eventos acumulados sin leer en un receptor: si se acerca a la capacidad, habrá `Lagged`.
    println!("eventos en cola: {}", events.len());
    // END s8_2
}

async fn snippet_8_3(
    creds: baileys_rs::types::AuthenticationCreds,
) -> baileys_rs::socket::WaSocket {
    // BEGIN s8_3
    use baileys_rs::socket::WaSocket;
    use baileys_rs::types::SocketConfig;

    // Canal de eventos propio con más capacidad que los 8192 por defecto.
    let (events_tx, _first_rx) = WaSocket::event_channel(32_768);
    let socket = WaSocket::new_with_events(SocketConfig::default(), creds, events_tx);
    let _rx = socket.subscribe();
    // END s8_3
    socket
}

async fn snippet_8_4(write_behind: bool) -> Result<(), AnyError> {
    // BEGIN s8_4
    use baileys_rs::utils::{MultiFileAuthState, MultiFileAuthStateOptions};
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::time::Instant;

    // Micro-benchmark del almacén de claves: 64 tareas x 100 operaciones `set_keys` + `get_keys`.
    // Ejecútalo con `write_behind` en true y en false para comparar.
    let dir = std::env::temp_dir().join(format!("bench_auth_{write_behind}"));
    let auth = Arc::new(
        MultiFileAuthState::new_with_options(
            &dir,
            MultiFileAuthStateOptions {
                write_behind,
                ..Default::default()
            },
        )
        .await?,
    );

    let started = Instant::now();
    let mut tasks = Vec::new();
    for task in 0..64 {
        let auth = Arc::clone(&auth);
        tasks.push(tokio::spawn(async move {
            for i in 0..100 {
                let id = format!("{task}.{i}");
                let mut entries = HashMap::new();
                entries.insert(id.clone(), Some(serde_json::json!({ "n": i })));
                let mut batch = HashMap::new();
                batch.insert("session".to_string(), entries);
                let _ = auth.set_keys(batch).await;
                let _ = auth.get_keys("session", &[id]).await;
            }
        }));
    }
    for task in tasks {
        task.await?;
    }
    auth.flush().await?;
    println!(
        "write_behind={write_behind}: {:.0} ms para 6400 operaciones",
        started.elapsed().as_secs_f64() * 1000.0
    );
    let _ = tokio::fs::remove_dir_all(&dir).await;
    // END s8_4
    Ok(())
}

// ---------------------------------------------------------------------------
// Sección 9. Eventos
// ---------------------------------------------------------------------------

// BEGIN s9_1
use tokio::sync::broadcast::{self, error::RecvError};

/// Consume un canal `broadcast` sin morir por `Lagged` y saliendo limpio en `Closed`.
async fn consume<T: Clone>(mut rx: broadcast::Receiver<T>, mut handler: impl FnMut(T)) {
    loop {
        match rx.recv().await {
            Ok(event) => handler(event),
            Err(RecvError::Lagged(n)) => eprintln!("se omitieron {n} eventos"),
            Err(RecvError::Closed) => break,
        }
    }
}
// END s9_1

async fn snippet_9_2(
    socket: &baileys_rs::socket::WaSocket,
    recv: &baileys_rs::socket::MessagesRecvSocket,
) {
    // BEGIN s9_2
    use baileys_rs::socket::RecvEvent;
    use baileys_rs::types::{ConnectionState, SocketEvent};

    tokio::spawn(consume(socket.subscribe(), |event| match event {
        SocketEvent::ConnectionUpdate(update) => {
            if let Some(state) = update.connection {
                println!("estado: {state:?}");
            }
            if let Some(is_new) = update.is_new_login {
                println!("vinculación nueva: {is_new}");
            }
            if let Some(ConnectionState::Close) = update.connection {
                let code = update.last_disconnect.and_then(|d| d.status_code);
                println!("cerrada con código {code:?}");
            }
        }
        SocketEvent::CredsUpdate(creds) => println!("credenciales nuevas (me={:?})", creds.me),
        SocketEvent::Node(node) => println!("nodo <{}>", node.tag),
    }));

    tokio::spawn(consume(recv.subscribe(), |event| match event {
        RecvEvent::MessageUpsert {
            message,
            is_offline,
        } => {
            println!("mensaje {:?} (offline={is_offline})", message.key.id);
        }
        RecvEvent::MessageStatusUpdate {
            key,
            status,
            timestamp,
        } => {
            println!("estado {status} de {:?} t={timestamp:?}", key.id);
        }
        RecvEvent::MessageReceiptUpdate {
            key,
            user_jid,
            status,
            ..
        } => {
            println!("recibo de {user_jid} para {:?}: {status}", key.id);
        }
        RecvEvent::Call(call) => println!("llamada {} de {} ({})", call.id, call.from, call.status),
        RecvEvent::MessageAck {
            key, status, phash, ..
        } => {
            println!("ACK {:?} status={status} phash={phash:?}", key.id);
        }
        RecvEvent::BadAck { key, error } => eprintln!("BadAck {:?}: {error}", key.id),
        RecvEvent::Processed(evento) => println!("evento procesado: {evento:?}"),
        RecvEvent::PresenceUpdate(update) => {
            println!("presencia en {}: {:?}", update.id, update.presences)
        }
    }));
    // END s9_2
}

// ---------------------------------------------------------------------------
// Sección 10. Enviar mensajes
// ---------------------------------------------------------------------------

async fn snippet_10_1(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
) -> Result<(), AnyError> {
    // BEGIN s10_1
    use baileys_rs::utils::{AnyMessageContent, MessageGenerationOptions};

    // `jid`: "573001234567@s.whatsapp.net" (privado), "120363...@g.us" (grupo)
    // o un identificador "...@lid".
    let sent = messages
        .send_message(
            jid,
            AnyMessageContent::Text("Hola desde Rust".to_string()),
            MessageGenerationOptions::default(),
        )
        .await?;
    // `send_message` devuelve el `WaMessage` generado; su `key.id` identifica el mensaje.
    println!("enviado id={:?}", sent.key.id);
    // END s10_1
    Ok(())
}

async fn snippet_10_2(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
    incoming: baileys_rs::types::WaMessage,
) -> Result<(), AnyError> {
    // BEGIN s10_2
    use baileys_rs::utils::{AnyMessageContent, MessageGenerationOptions};

    let options = MessageGenerationOptions {
        // Cita el mensaje recibido (responde "en hilo").
        quoted: Some(Box::new(incoming)),
        // Menciona usuarios: los JIDs van aquí y el texto lleva "@número".
        mentions: vec!["573001234567@s.whatsapp.net".to_string()],
        // Mensaje temporal: segundos hasta que desaparece (86400 = 24 h).
        ephemeral_expiration: Some(86_400),
        // Fondo y fuente del texto (formato "#RRGGBB"; `font` es el índice de fuente de WhatsApp).
        background_color: Some("#1E293B".to_string()),
        font: Some(2),
        // También: `message_id` (id propio), `timestamp`, `view_once`, `edit`, `context_info`.
        ..Default::default()
    };
    messages
        .send_message(
            jid,
            AnyMessageContent::Text("Hola @573001234567".to_string()),
            options,
        )
        .await?;
    // END s10_2
    Ok(())
}

async fn snippet_10_3(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
    sent: &baileys_rs::types::WaMessage,
) -> Result<(), AnyError> {
    // BEGIN s10_3
    use baileys_rs::utils::{AnyMessageContent, MessageGenerationOptions};

    // Editar: se envía el texto nuevo con `edit` apuntando a la clave del mensaje original.
    messages
        .send_message(
            jid,
            AnyMessageContent::Text("Texto corregido".to_string()),
            MessageGenerationOptions {
                edit: Some(sent.key.clone()),
                ..Default::default()
            },
        )
        .await?;

    // Borrar para todos (revocar). En grupos, un admin puede borrar mensajes ajenos.
    messages
        .send_message(
            jid,
            AnyMessageContent::Delete(sent.key.clone()),
            MessageGenerationOptions::default(),
        )
        .await?;
    // END s10_3
    Ok(())
}

async fn snippet_10_4(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
    target: &baileys_rs::types::WaMessageKey,
) -> Result<(), AnyError> {
    // BEGIN s10_4
    use baileys_rs::utils::{
        AnyMessageContent, ContactInput, LocationInput, MessageGenerationOptions, ReactionInput,
    };

    // Reacción (texto vacío = quitar la reacción).
    messages
        .send_message(
            jid,
            AnyMessageContent::React(ReactionInput {
                key: target.clone(),
                text: "👍".to_string(),
                sender_timestamp_ms: None,
            }),
            MessageGenerationOptions::default(),
        )
        .await?;

    // Ubicación.
    messages
        .send_message(
            jid,
            AnyMessageContent::Location(LocationInput {
                degrees_latitude: 4.711,
                degrees_longitude: -74.0721,
                name: Some("Bogotá".to_string()),
                address: Some("Colombia".to_string()),
            }),
            MessageGenerationOptions::default(),
        )
        .await?;

    // Contacto(s): con uno se envía `contactMessage`; con varios, `contactsArrayMessage`.
    let vcard = "BEGIN:VCARD\nVERSION:3.0\nFN:Ana Pérez\nTEL;type=CELL;waid=573001234567:+57 300 123 4567\nEND:VCARD";
    messages
        .send_message(
            jid,
            AnyMessageContent::Contacts {
                display_name: Some("Ana Pérez".to_string()),
                contacts: vec![ContactInput {
                    display_name: Some("Ana Pérez".to_string()),
                    vcard: vcard.to_string(),
                }],
            },
            MessageGenerationOptions::default(),
        )
        .await?;
    // END s10_4
    Ok(())
}

async fn snippet_10_5(
    messages: &baileys_rs::socket::MessagesSocket,
    group_jid: &str,
    chat_jid: &str,
    target: &baileys_rs::types::WaMessageKey,
    original: baileys_rs::types::WaMessage,
) -> Result<(), AnyError> {
    // BEGIN s10_5
    use baileys_rs::utils::{
        AnyMessageContent, GroupInviteInput, MessageGenerationOptions, PinInput, PollInput,
    };

    // Encuesta (hasta `selectable_count` opciones por votante).
    messages
        .send_message(
            group_jid,
            AnyMessageContent::Poll(PollInput {
                name: "¿Dónde almorzamos?".to_string(),
                values: vec![
                    "Pizza".to_string(),
                    "Sushi".to_string(),
                    "Tacos".to_string(),
                ],
                selectable_count: 1,
                to_announcement_group: false,
                message_secret: None, // None genera un secreto aleatorio de 32 bytes
            }),
            MessageGenerationOptions::default(),
        )
        .await?;

    // Fijar un mensaje: `pin_type` 1 = fijar, 2 = desfijar; duración en segundos.
    messages
        .send_message(
            group_jid,
            AnyMessageContent::Pin(PinInput {
                key: target.clone(),
                pin_type: 1,
                time_secs: Some(604_800), // 7 días (86400 = 24 h, 2592000 = 30 días)
            }),
            MessageGenerationOptions::default(),
        )
        .await?;

    // Reenviar un mensaje recibido. Aumenta su contador de reenvíos; con `force: true` también
    // se cuenta si el mensaje original es tuyo.
    messages
        .send_message(
            chat_jid,
            AnyMessageContent::Forward {
                message: Box::new(original),
                force: false,
            },
            MessageGenerationOptions::default(),
        )
        .await?;

    // Invitación a un grupo como tarjeta.
    messages
        .send_message(
            chat_jid,
            AnyMessageContent::GroupInvite(GroupInviteInput {
                jid: group_jid.to_string(),
                invite_code: "CODIGO_DE_INVITACION".to_string(),
                invite_expiration: 0,
                subject: "Mi grupo".to_string(),
                text: "Únete a nuestro grupo".to_string(),
                jpeg_thumbnail: None,
            }),
            MessageGenerationOptions::default(),
        )
        .await?;
    // END s10_5
    Ok(())
}

async fn snippet_10_6(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
) -> Result<(), AnyError> {
    // BEGIN s10_6
    use baileys_rs::defaults::WA_DEFAULT_EPHEMERAL;
    use baileys_rs::utils::{AnyMessageContent, MessageGenerationOptions};

    // Activar mensajes temporales en el chat (7 días); `None` los desactiva.
    messages
        .send_message(
            jid,
            AnyMessageContent::DisappearingMessagesInChat(Some(WA_DEFAULT_EPHEMERAL)),
            MessageGenerationOptions::default(),
        )
        .await?;

    // Compartir tu número de teléfono / pedir el del otro usuario.
    messages
        .send_message(
            jid,
            AnyMessageContent::SharePhoneNumber,
            MessageGenerationOptions::default(),
        )
        .await?;
    messages
        .send_message(
            jid,
            AnyMessageContent::RequestPhoneNumber,
            MessageGenerationOptions::default(),
        )
        .await?;
    // END s10_6
    Ok(())
}

async fn snippet_10_7(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
    wallpaper: Vec<u8>,
) -> Result<(), AnyError> {
    // BEGIN s10_7
    use baileys_rs::utils::{
        chat_themes, AnyMessageContent, ChatThemeInput, MessageGenerationOptions, WaMediaUpload,
    };

    // Tema predefinido (constantes de `chat_themes`: DEFAULT, EMERALD, OCEAN, TEAL, ...).
    messages.set_chat_theme(jid, chat_themes::OCEAN).await?;

    // Color sólido claro/oscuro con garabatos (ARGB).
    messages
        .set_chat_theme_color(
            jid,
            0xFF1E293B,
            Some(0xFF0F172A),
            true,
            Some(chat_themes::TEAL),
        )
        .await?;

    // Fondo propio: se cifra, se sube a /mms/chat-wallpaper-image y se anuncia al chat.
    messages
        .set_chat_wallpaper(jid, WaMediaUpload::Bytes(wallpaper), Some(0.25), None)
        .await?;

    // Fondo de catálogo o animado, y restablecer.
    messages
        .set_chat_stock_wallpaper(jid, "stock_wallpaper_id", Some(0.15), None)
        .await?;
    messages
        .set_chat_animated_wallpaper(jid, "animated_wallpaper_id", None, None)
        .await?;
    messages.clear_chat_theme(jid).await?;

    // Ajuste a medida con `ChatThemeInput` y `AnyMessageContent::ChatTheme`.
    let custom = ChatThemeInput::solid_color(0xFF102030).with_color_scheme(chat_themes::LAVENDER);
    messages
        .send_message(
            jid,
            AnyMessageContent::ChatTheme(custom),
            MessageGenerationOptions::default(),
        )
        .await?;
    // END s10_7
    Ok(())
}

// BEGIN s10_8_helper
use baileys_rs::defaults::MediaType;
use baileys_rs::socket::MessagesSocket;
use baileys_rs::utils::{encrypted_stream, upload_media_to_server, WaMediaUpload};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use std::collections::HashMap;

/// Datos que WhatsApp necesita para descargar un archivo ya subido.
struct UploadedMedia {
    url: String,
    direct_path: String,
    media_key: Vec<u8>,
    file_sha256: Vec<u8>,
    file_enc_sha256: Vec<u8>,
    file_length: u64,
}

/// Cifra el archivo (AES-CBC + HMAC), lo sube al host multimedia y borra el temporal.
async fn upload_media(
    messages: &MessagesSocket,
    media: WaMediaUpload,
    media_type: MediaType,
) -> Result<UploadedMedia, Box<dyn std::error::Error>> {
    let enc = encrypted_stream(&media, media_type, false).await?;
    let enc_b64 = BASE64.encode(&enc.file_enc_sha256);
    let uploaded = upload_media_to_server(
        &enc.enc_file_path,
        media_type,
        &enc_b64,
        messages,
        &[],
        &HashMap::new(),
        None,
    )
    .await;
    let _ = tokio::fs::remove_file(&enc.enc_file_path).await;
    let uploaded = uploaded?;
    Ok(UploadedMedia {
        url: uploaded.media_url,
        direct_path: uploaded.direct_path,
        media_key: enc.media_key,
        file_sha256: enc.file_sha256,
        file_enc_sha256: enc.file_enc_sha256,
        file_length: enc.file_length,
    })
}
// END s10_8_helper

async fn snippet_10_8(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
    jpeg_bytes: Vec<u8>,
) -> Result<(), AnyError> {
    // BEGIN s10_8
    use baileys_rs::proto::message::ImageMessage;
    use baileys_rs::proto::Message;
    use baileys_rs::utils::{unix_timestamp_seconds, AnyMessageContent, MessageGenerationOptions};

    // Imagen con pie de foto: subir y enviar el `ImageMessage` como contenido `Raw`.
    let up = upload_media(messages, WaMediaUpload::Bytes(jpeg_bytes), MediaType::Image).await?;
    let message = Message {
        image_message: Some(
            ImageMessage {
                url: Some(up.url),
                direct_path: Some(up.direct_path),
                mimetype: Some("image/jpeg".to_string()),
                caption: Some("Mira esto".to_string()),
                media_key: Some(up.media_key),
                file_sha256: Some(up.file_sha256),
                file_enc_sha256: Some(up.file_enc_sha256),
                file_length: Some(up.file_length),
                media_key_timestamp: Some(unix_timestamp_seconds() as i64),
                ..Default::default()
            }
            .into(),
        ),
        ..Default::default()
    };
    messages
        .send_message(
            jid,
            AnyMessageContent::Raw(message),
            MessageGenerationOptions::default(),
        )
        .await?;
    // END s10_8
    Ok(())
}

async fn snippet_10_9(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
    mp4: Vec<u8>,
    opus: Vec<u8>,
    pdf: Vec<u8>,
    webp: Vec<u8>,
) -> Result<(), AnyError> {
    // BEGIN s10_9
    use baileys_rs::proto::message::{AudioMessage, DocumentMessage, StickerMessage, VideoMessage};
    use baileys_rs::proto::Message;
    use baileys_rs::utils::{unix_timestamp_seconds, AnyMessageContent, MessageGenerationOptions};

    let now = unix_timestamp_seconds() as i64;

    // Vídeo (con `gif_playback: Some(true)` se reproduce como GIF).
    let up = upload_media(messages, WaMediaUpload::Bytes(mp4), MediaType::Video).await?;
    let video = Message {
        video_message: Some(
            VideoMessage {
                url: Some(up.url),
                direct_path: Some(up.direct_path),
                mimetype: Some("video/mp4".to_string()),
                caption: Some("Clip".to_string()),
                media_key: Some(up.media_key),
                file_sha256: Some(up.file_sha256),
                file_enc_sha256: Some(up.file_enc_sha256),
                file_length: Some(up.file_length),
                media_key_timestamp: Some(now),
                ..Default::default()
            }
            .into(),
        ),
        ..Default::default()
    };
    messages
        .send_message(
            jid,
            AnyMessageContent::Raw(video),
            MessageGenerationOptions::default(),
        )
        .await?;

    // Nota de voz: `ptt: Some(true)`; se sube como MediaType::Audio.
    let up = upload_media(messages, WaMediaUpload::Bytes(opus), MediaType::Audio).await?;
    let voice = Message {
        audio_message: Some(
            AudioMessage {
                url: Some(up.url),
                direct_path: Some(up.direct_path),
                mimetype: Some("audio/ogg; codecs=opus".to_string()),
                ptt: Some(true),
                media_key: Some(up.media_key),
                file_sha256: Some(up.file_sha256),
                file_enc_sha256: Some(up.file_enc_sha256),
                file_length: Some(up.file_length),
                media_key_timestamp: Some(now),
                ..Default::default()
            }
            .into(),
        ),
        ..Default::default()
    };
    messages
        .send_message(
            jid,
            AnyMessageContent::Raw(voice),
            MessageGenerationOptions::default(),
        )
        .await?;

    // Documento.
    let up = upload_media(messages, WaMediaUpload::Bytes(pdf), MediaType::Document).await?;
    let document = Message {
        document_message: Some(
            DocumentMessage {
                url: Some(up.url),
                direct_path: Some(up.direct_path),
                mimetype: Some("application/pdf".to_string()),
                file_name: Some("informe.pdf".to_string()),
                title: Some("Informe".to_string()),
                media_key: Some(up.media_key),
                file_sha256: Some(up.file_sha256),
                file_enc_sha256: Some(up.file_enc_sha256),
                file_length: Some(up.file_length),
                media_key_timestamp: Some(now),
                ..Default::default()
            }
            .into(),
        ),
        ..Default::default()
    };
    messages
        .send_message(
            jid,
            AnyMessageContent::Raw(document),
            MessageGenerationOptions::default(),
        )
        .await?;

    // Sticker WebP (512x512).
    let up = upload_media(messages, WaMediaUpload::Bytes(webp), MediaType::Sticker).await?;
    let sticker = Message {
        sticker_message: Some(
            StickerMessage {
                url: Some(up.url),
                direct_path: Some(up.direct_path),
                mimetype: Some("image/webp".to_string()),
                media_key: Some(up.media_key),
                file_sha256: Some(up.file_sha256),
                file_enc_sha256: Some(up.file_enc_sha256),
                file_length: Some(up.file_length),
                media_key_timestamp: Some(now),
                ..Default::default()
            }
            .into(),
        ),
        ..Default::default()
    };
    messages
        .send_message(
            jid,
            AnyMessageContent::Raw(sticker),
            MessageGenerationOptions::default(),
        )
        .await?;
    // END s10_9
    Ok(())
}

async fn snippet_10_10(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
) -> Result<(), AnyError> {
    // BEGIN s10_10
    use baileys_rs::utils::{InteractiveInput, MessageGenerationOptions, NativeButtonInput};

    // Mensaje interactivo con botones nativos (experimental).
    let input = InteractiveInput {
        title: Some("Menú".to_string()),
        body: Some("Elige una opción".to_string()),
        footer: Some("Baileys-Rust".to_string()),
        buttons: vec![
            NativeButtonInput::QuickReply {
                display_text: "Ayuda".to_string(),
                id: "help".to_string(),
            },
            NativeButtonInput::CtaUrl {
                display_text: "Abrir web".to_string(),
                url: "https://example.com".to_string(),
                merchant_url: None,
            },
            NativeButtonInput::CtaCopy {
                display_text: "Copiar código".to_string(),
                copy_code: "ABC123".to_string(),
            },
            NativeButtonInput::CtaCall {
                display_text: "Llamar".to_string(),
                phone_number: "+573001234567".to_string(),
            },
        ],
        ..Default::default()
    };
    messages
        .send_interactive(jid, &input, MessageGenerationOptions::default())
        .await?;

    // Botón que abre una página web (en la app o en el navegador).
    messages
        .send_webview(
            jid,
            "Panel",
            "Abre el panel de control",
            Some("Baileys-Rust".to_string()),
            "Abrir",
            "https://example.com/panel",
            true,
            MessageGenerationOptions::default(),
        )
        .await?;

    // Carrusel de tarjetas.
    let card = |title: &str| InteractiveInput {
        title: Some(title.to_string()),
        body: Some("Descripción".to_string()),
        buttons: vec![NativeButtonInput::QuickReply {
            display_text: "Elegir".to_string(),
            id: title.to_lowercase(),
        }],
        ..Default::default()
    };
    messages
        .send_carousel(
            jid,
            Some("Planes".to_string()),
            None,
            vec![card("Básico"), card("Pro")],
            false,
            MessageGenerationOptions::default(),
        )
        .await?;
    // END s10_10
    Ok(())
}

async fn snippet_10_11(
    messages: &baileys_rs::socket::MessagesSocket,
    audience: Vec<String>,
) -> Result<(), AnyError> {
    // BEGIN s10_11
    use baileys_rs::socket::MessageRelayOptions;
    use baileys_rs::utils::{generate_wa_message, AnyMessageContent, MessageGenerationOptions};
    use baileys_rs::wa_binary::STORIES_JID;

    // Un estado (historia) se genera con `generate_wa_message` y se envía con `relay_message`,
    // indicando en `status_jid_list` quién puede verlo.
    let me = messages.socket.me_jids().ok_or("sin sesión")?;
    let options = MessageGenerationOptions {
        user_jid: Some(me.id),
        background_color: Some("#075E54".to_string()),
        font: Some(1),
        ..Default::default()
    };
    let status = generate_wa_message(
        STORIES_JID,
        AnyMessageContent::Text("Estado desde Rust".to_string()),
        &options,
    )?;
    let proto = status.message.as_ref().ok_or("sin contenido")?;
    messages
        .relay_message(
            STORIES_JID,
            proto,
            MessageRelayOptions {
                message_id: status.key.id.clone(),
                status_jid_list: audience, // JIDs "...@s.whatsapp.net" con acceso al estado
                ..Default::default()
            },
        )
        .await?;
    // END s10_11
    Ok(())
}

async fn snippet_10_12(
    messages: &baileys_rs::socket::MessagesSocket,
    group_jid: &str,
    participants: Vec<String>,
) -> Result<(), AnyError> {
    // BEGIN s10_12
    use baileys_rs::socket::MessageRelayOptions;
    use baileys_rs::utils::{generate_wa_message, AnyMessageContent, MessageGenerationOptions};

    // Uso avanzado: generar el mensaje y retransmitirlo con control total del envío.
    let me = messages.socket.me_jids().ok_or("sin sesión")?;
    let options = MessageGenerationOptions {
        user_jid: Some(me.id),
        ..Default::default()
    };
    let generated = generate_wa_message(
        group_jid,
        AnyMessageContent::Text("Hola grupo".to_string()),
        &options,
    )?;
    let proto = generated.message.as_ref().ok_or("sin contenido")?;

    let id = messages
        .relay_message(
            group_jid,
            proto,
            MessageRelayOptions {
                message_id: generated.key.id.clone(),
                // Evita la consulta de metadatos del grupo si ya conoces los participantes.
                group_participants: Some(participants),
                group_addressing_mode: Some("lid".to_string()),
                group_ephemeral_duration: None,
                // Ignora la caché de dispositivos de usuario y consulta usync de nuevo.
                use_user_devices_cache: Some(false),
                ..Default::default()
            },
        )
        .await?;
    println!("retransmitido id={id}");
    // END s10_12
    Ok(())
}

// ---------------------------------------------------------------------------
// Sección 11. Recibir y procesar mensajes
// ---------------------------------------------------------------------------

fn snippet_11_1(message: &baileys_rs::types::WaMessage) {
    // BEGIN s11_1
    use baileys_rs::wa_binary::is_jid_group;

    let key = &message.key;
    let chat = key.remote_jid.as_deref().unwrap_or("desconocido");
    let es_grupo = is_jid_group(Some(chat));
    // En grupos el autor está en `participant`; en privados es el propio chat.
    let autor = if es_grupo {
        key.participant.as_deref()
    } else {
        Some(chat)
    };
    println!(
        "id={:?} chat={chat} grupo={es_grupo} autor={autor:?}",
        key.id
    );
    println!(
        "propio={:?} nombre={:?} t={:?}",
        key.from_me, message.push_name, message.message_timestamp
    );
    // Con direccionamiento LID, la otra forma del JID llega en los campos `*_alt`.
    println!(
        "alt={:?} participante_alt={:?}",
        key.remote_jid_alt, key.participant_alt
    );
    // END s11_1
}

// BEGIN s11_2
use baileys_rs::proto::Message;
use baileys_rs::utils::{extract_rich_text, normalize_message_content};

/// Texto de un mensaje: conversación, texto extendido (citas, enlaces) o tarjeta AI Rich.
fn extract_text(msg: &Message) -> Option<String> {
    // `normalize_message_content` desenvuelve efímeros, "ver una vez", ediciones, etc.
    let norm = normalize_message_content(msg);
    if let Some(text) = norm.conversation.as_ref().filter(|t| !t.is_empty()) {
        return Some(text.clone());
    }
    if let Some(ext) = norm.extended_text_message.as_ref() {
        if let Some(text) = ext.text.as_ref().filter(|t| !t.is_empty()) {
            return Some(text.clone());
        }
    }
    // Mensajes AI Rich (tarjetas): texto legible de las secciones.
    extract_rich_text(msg)
}
// END s11_2

fn snippet_11_3(message: &baileys_rs::types::WaMessage) {
    // BEGIN s11_3
    use baileys_rs::utils::{get_content_type, get_device, normalize_message_content};

    let Some(proto) = message.message.as_ref() else {
        return; // sin contenido (por ejemplo, un mensaje que no se pudo descifrar)
    };
    let content = normalize_message_content(proto);
    match get_content_type(&content) {
        Some("conversation") | Some("extendedTextMessage") => println!("texto"),
        Some("imageMessage") => println!("imagen"),
        Some("videoMessage") | Some("ptvMessage") => println!("vídeo"),
        Some("audioMessage") => println!("audio / nota de voz"),
        Some("documentMessage") => println!("documento"),
        Some("stickerMessage") => println!("sticker"),
        Some("locationMessage") => println!("ubicación"),
        Some("contactMessage") | Some("contactsArrayMessage") => println!("contacto(s)"),
        Some("reactionMessage") => println!("reacción"),
        Some("pollCreationMessage")
        | Some("pollCreationMessageV2")
        | Some("pollCreationMessageV3") => {
            println!("encuesta")
        }
        Some("protocolMessage") => println!("mensaje de protocolo (editar/borrar/…)"),
        Some("richResponseMessage") => println!("tarjeta AI Rich"),
        Some(otro) => println!("otro tipo: {otro}"),
        None => println!("tipo desconocido"),
    }
    // Dispositivo de origen deducido del id del mensaje: "android", "ios", "web", "desktop"…
    println!(
        "dispositivo: {}",
        get_device(message.key.id.as_deref().unwrap_or(""))
    );
    // END s11_3
}

async fn snippet_11_4(message: &baileys_rs::types::WaMessage) -> Result<(), AnyError> {
    // BEGIN s11_4
    use baileys_rs::defaults::MediaType;
    use baileys_rs::utils::{
        download_content_from_message, normalize_message_content, DownloadableMessage,
        MediaDownloadOptions,
    };

    let Some(proto) = message.message.as_ref() else {
        return Ok(());
    };
    // Descarga y descifra una imagen; para otros tipos cambia el campo y el `MediaType`
    // (video_message → Video, audio_message → Audio, document_message → Document,
    // sticker_message → Sticker).
    if let Some(image) = normalize_message_content(proto).image_message {
        let downloadable = DownloadableMessage {
            media_key: image.media_key.clone(),
            direct_path: image.direct_path.clone(),
            url: image.url.clone(),
        };
        let bytes = download_content_from_message(
            &downloadable,
            MediaType::Image,
            &MediaDownloadOptions::default(),
        )
        .await?;
        tokio::fs::write("imagen_recibida.jpg", bytes).await?;
    }
    // END s11_4
    Ok(())
}

async fn snippet_11_5(
    messages: &baileys_rs::socket::MessagesSocket,
    message: &baileys_rs::types::WaMessage,
) -> Result<(), AnyError> {
    // BEGIN s11_5
    use baileys_rs::socket::MessageReceiptType;

    // Marcar como leído (`read_messages` usa `read-self` si desactivaste las confirmaciones
    // de lectura en tu privacidad; las claves propias se ignoran).
    messages
        .read_messages(std::slice::from_ref(&message.key))
        .await?;

    // Control manual: chat, autor (solo grupos), ids, marca de tiempo (segundos) opcional.
    let chat = message.key.remote_jid.as_deref().unwrap_or_default();
    let ids = vec![message.key.id.clone().unwrap_or_default()];
    messages
        .mark_read(chat, message.key.participant.as_deref(), &ids, None)
        .await?;

    // Otros tipos de recibo, por ejemplo "reproducido" para notas de voz.
    messages.mark_read_with_type(
        chat,
        message.key.participant.as_deref(),
        &ids,
        None,
        MessageReceiptType::Played,
    )?;
    // END s11_5
    Ok(())
}

fn snippet_11_6(event: baileys_rs::socket::RecvEvent) {
    // BEGIN s11_6
    use baileys_rs::proto::web_message_info::Status;
    use baileys_rs::socket::RecvEvent;

    // Estados de entrega de los mensajes que TÚ enviaste.
    match event {
        RecvEvent::MessageAck { key, .. } => println!("el servidor recibió {:?}", key.id),
        RecvEvent::MessageStatusUpdate { key, status, .. } => {
            let nombre = match status {
                s if s == Status::ServerAck as i32 => "servidor",
                s if s == Status::DeliveryAck as i32 => "entregado",
                s if s == Status::Read as i32 => "leído",
                s if s == Status::Played as i32 => "reproducido",
                _ => "otro",
            };
            println!("{:?} → {nombre}", key.id);
        }
        // En grupos llega un recibo por cada participante.
        RecvEvent::MessageReceiptUpdate {
            key,
            user_jid,
            status,
            ..
        } => {
            println!("{user_jid} actualizó {:?} a {status}", key.id);
        }
        RecvEvent::BadAck { key, error } => eprintln!("rechazado {:?}: {error}", key.id),
        _ => {}
    }
    // END s11_6
}

fn snippet_11_7(
    vote_message: &baileys_rs::types::WaMessage,
    poll_message: &baileys_rs::types::WaMessage,
    option_names: &[String],
) -> Result<(), AnyError> {
    // BEGIN s11_7
    use baileys_rs::utils::{
        decrypt_poll_vote, hash_poll_options, normalize_message_content, PollDecryptContext,
    };

    // `vote_message` contiene un `pollUpdateMessage`; `poll_message` es la encuesta original
    // (guárdala al enviarla o recibirla: aporta el secreto para descifrar).
    let vote_content =
        normalize_message_content(vote_message.message.as_ref().ok_or("sin contenido")?);
    let update = vote_content.poll_update_message.ok_or("no es un voto")?;
    let enc = update.vote.as_ref().ok_or("voto sin cifrar")?;

    let poll_content =
        normalize_message_content(poll_message.message.as_ref().ok_or("sin encuesta")?);
    let secret = poll_content
        .message_context_info
        .and_then(|c| c.message_secret)
        .ok_or("la encuesta no tiene secreto")?;

    let poll_creator = poll_message
        .key
        .participant
        .as_deref()
        .or(poll_message.key.remote_jid.as_deref())
        .ok_or("sin autor")?;
    let voter = vote_message
        .key
        .participant
        .as_deref()
        .or(vote_message.key.remote_jid.as_deref())
        .ok_or("sin votante")?;

    let ctx = PollDecryptContext {
        poll_creator_jid: poll_creator,
        poll_msg_id: poll_message.key.id.as_deref().ok_or("sin id")?,
        poll_enc_key: &secret,
        voter_jid: voter,
    };
    let vote = decrypt_poll_vote(
        enc.enc_payload.as_deref().unwrap_or_default(),
        enc.enc_iv.as_deref().unwrap_or_default(),
        &ctx,
    )?;

    // Las opciones viajan como hash SHA-256 del nombre: compáralas con `hash_poll_options`.
    let hashes = hash_poll_options(option_names);
    for selected in &vote.selected_options {
        if let Some(i) = hashes.iter().position(|h| h == selected) {
            println!("{voter} votó {:?}", option_names[i]);
        }
    }
    // END s11_7
    Ok(())
}

// ---------------------------------------------------------------------------
// Sección 12. Mensajes AI Rich
// ---------------------------------------------------------------------------

async fn snippet_12_1(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
) -> Result<(), AnyError> {
    // BEGIN s12_1
    use baileys_rs::utils::{AiRichBuilder, MessageGenerationOptions};

    let builder = AiRichBuilder::new()
        .title("Reporte del sistema")
        .footer("Baileys-Rust")
        .disclaimer("Respuesta generada por un bot")
        .add_text("**Estado:** todo operativo")
        .add_code("rust", "fn main() {\n    println!(\"hola\"); // saludo\n}")
        .add_table(
            Some("Métricas".to_string()),
            vec!["Módulo".to_string(), "ms".to_string()],
            vec![
                vec!["Signal".to_string(), "0.4".to_string()],
                vec!["Noise".to_string(), "0.1".to_string()],
            ],
        );
    messages
        .send_ai_rich(jid, &builder, MessageGenerationOptions::default())
        .await?;
    // END s12_1
    Ok(())
}

async fn snippet_12_2(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
    quoted: Option<baileys_rs::types::WaMessage>,
) -> Result<(), AnyError> {
    // BEGIN s12_2
    use baileys_rs::utils::{AiRichBuilder, MessageGenerationOptions};

    let options = MessageGenerationOptions {
        quoted: quoted.map(Box::new),
        ..Default::default()
    };

    // Atajo: tarjeta HTML (texto plano de respaldo automático, sin etiquetas).
    messages
        .send_ai_rich_html(
            jid,
            "Panel del Bot",
            "Baileys-Rust",
            "<div><h2>Hola</h2><p>Tarjeta HTML en chats privados y grupos</p></div>",
            options.clone(),
        )
        .await?;

    // HTML nativo con URL y fuentes de confianza.
    messages
        .send_ai_rich_native_html(
            jid,
            "Vista nativa",
            "Baileys-Rust",
            "<div style='padding:12px'><h3>Bot Card</h3></div>",
            "https://example.com",
            vec![],
            options.clone(),
        )
        .await?;

    // Con builder: texto de respaldo explícito (reemplaza el automático del HTML).
    let builder = AiRichBuilder::new()
        .title("Vista HTML")
        .add_html_section("<p><b>Hola</b> mundo</p>", vec![])
        .add_fallback_text("Hola mundo");
    messages.send_ai_rich(jid, &builder, options).await?;
    // END s12_2
    Ok(())
}

async fn snippet_12_3(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
) -> Result<(), AnyError> {
    // BEGIN s12_3
    use baileys_rs::utils::{AiRichBuilder, AiRichMapPin, AiRichReel, MessageGenerationOptions};

    let builder = AiRichBuilder::new()
        .title("Galería")
        .add_inline_image("https://example.com/foto.jpg", "Una foto")
        .add_inline_image_with_link(
            "https://example.com/otra.jpg",
            "Con enlace",
            Some("https://example.com"),
        )
        .add_grid_image(vec![
            "https://example.com/1.jpg".to_string(),
            "https://example.com/2.jpg".to_string(),
        ])
        .add_latex("Energía", vec!["E = mc^2".to_string()])
        .add_map(
            19.43,
            -99.13,
            vec![AiRichMapPin {
                latitude: 19.43,
                longitude: -99.13,
                title: "CDMX".to_string(),
                body: "Centro histórico".to_string(),
            }],
        )
        .add_reels(
            vec![AiRichReel {
                title: "Demo".to_string(),
                profile_icon_url: "https://example.com/icono.jpg".to_string(),
                thumbnail_url: "https://example.com/miniatura.jpg".to_string(),
                video_url: "https://example.com/video.mp4".to_string(),
            }],
            true, // carrusel horizontal
        );
    messages
        .send_ai_rich(jid, &builder, MessageGenerationOptions::default())
        .await?;
    // END s12_3
    Ok(())
}

async fn snippet_12_4(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
) -> Result<(), AnyError> {
    // BEGIN s12_4
    use baileys_rs::utils::{
        AiRichBuilder, MessageGenerationOptions, RichBlock, RichResponseInput,
    };

    let builder = AiRichBuilder::new()
        .title("Resumen")
        .add_text("Contenido **importante**");
    let options = MessageGenerationOptions::default();

    // Elegir según lo que soporte el destinatario: rich o texto plano normal.
    let rich_supported = false;
    messages
        .send_ai_rich_or_text(jid, &builder, rich_supported, options.clone())
        .await?;

    // Rich con reintento automático en texto plano si el envío falla.
    messages
        .send_ai_rich_with_text_fallback(jid, &builder, options.clone())
        .await?;

    // Solo el texto plano (`to_plain_text`).
    messages
        .send_ai_rich_as_text(jid, &builder, options.clone())
        .await?;

    // API simplificada por bloques; internamente usa AiRichBuilder.
    let input = RichResponseInput {
        blocks: vec![
            RichBlock::Text("Hola".to_string()),
            RichBlock::Code {
                language: "python".to_string(),
                content: "print('hola')".to_string(),
            },
        ],
    };
    messages.send_rich_response(jid, &input, options).await?;
    // END s12_4
    Ok(())
}

fn snippet_12_5(message: &baileys_rs::types::WaMessage) {
    // BEGIN s12_5
    use baileys_rs::utils::{extract_rich_text, AiRichBuilder};

    // Recepción: texto legible de una tarjeta rich (directa o dentro de botForwardedMessage).
    if let Some(text) = message.message.as_ref().and_then(extract_rich_text) {
        println!("tarjeta rich: {text}");
    }

    // Inspeccionar lo que se enviaría: texto plano, subcomponentes y JSON unificado.
    let builder = AiRichBuilder::new().title("Demo").add_text("Hola");
    println!("{}", builder.to_plain_text());
    println!("{} subcomponentes", builder.build_submessages().len());
    println!("{}", builder.build_payload_value());
    // END s12_5
}

async fn snippet_12_6(
    messages: &baileys_rs::socket::MessagesSocket,
    jid: &str,
) -> Result<(), AnyError> {
    // BEGIN s12_6
    use baileys_rs::utils::{AiRichBuilder, MessageGenerationOptions};

    // Opciones avanzadas del builder (los valores por defecto suelen ser los correctos).
    let builder = AiRichBuilder::new()
        .title("Respuesta")
        .add_text("Contenido")
        .wrap_bot_forwarded(true) // envolver en botForwardedMessage (por defecto: true)
        .unified_primitives(true) // código/tabla como primitivas GenAI (por defecto: true)
        .forwarded_context(false) // true = etiqueta "reenviado desde Meta AI" (por defecto: false)
        .response_id("respuesta-001"); // id de respuesta fijo (por defecto: UUID aleatorio)
    messages
        .send_ai_rich(jid, &builder, MessageGenerationOptions::default())
        .await?;
    // END s12_6
    Ok(())
}

fn main() {}
