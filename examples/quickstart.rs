//! Bot mínimo y completo: QR o código de emparejamiento, despachador ordenado,
//! respuesta "pong" a "ping", persistencia segura y reconexión con backoff.
//!
//! Uso:
//!   cargo run --example quickstart
//!   cargo run --example quickstart -- --auth mi_sesion --pair 573001234567
//!   PAIR_NUMBER=573001234567 cargo run --example quickstart

use baileys_rs::signal::LibSignalRepository;
use baileys_rs::socket::{MessagesRecvSocket, MessagesSocket, RecvEvent, WaSocket};
use baileys_rs::types::{ConnectionState, DisconnectReason, SocketConfig, SocketEvent, WaPresence};
use baileys_rs::utils::{
    extract_rich_text, fetch_latest_wa_web_version, get_next_pre_keys_node,
    normalize_message_content, AnyMessageContent, Browsers, MessageGenerationOptions,
    MultiFileAuthState, MultiFileAuthStateOptions,
};
use qrcode::render::unicode;
use qrcode::QrCode;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast::{self, error::RecvError};

/// Número de workers del despachador: mismo chat = orden estricto, chats distintos = en paralelo.
const DISPATCH_WORKERS: usize = 8;

/// Cómo terminó una sesión de conexión.
enum SessionEnd {
    /// WhatsApp cerró la sesión (401): hay que borrar la carpeta y vincular de nuevo.
    LoggedOut,
    /// Otro dispositivo/proceso reemplazó esta conexión (440): no reconectar a ciegas.
    Replaced,
    /// 515 tras vincular: reconectar de inmediato con las credenciales nuevas.
    RestartRequired,
    /// Cualquier otra caída: reconectar con backoff. `opened` indica si llegó a conectar.
    Dropped { opened: bool },
}

/// Texto de un mensaje: `conversation`, `extended_text_message` o tarjeta AI Rich.
fn extract_text(msg: &baileys_rs::proto::Message) -> Option<String> {
    let norm = normalize_message_content(msg);
    if let Some(text) = norm.conversation.as_ref().filter(|t| !t.is_empty()) {
        return Some(text.clone());
    }
    if let Some(ext) = norm.extended_text_message.as_ref() {
        if let Some(text) = ext.text.as_ref().filter(|t| !t.is_empty()) {
            return Some(text.clone());
        }
    }
    extract_rich_text(msg)
}

fn print_qr(qr: &str) {
    match QrCode::new(qr.as_bytes()) {
        Ok(code) => {
            let art = code
                .render::<unicode::Dense1x2>()
                .dark_color(unicode::Dense1x2::Dark)
                .light_color(unicode::Dense1x2::Light)
                .quiet_zone(true)
                .build();
            println!("\nEscanea el QR en WhatsApp > Dispositivos vinculados:\n\n{art}");
        }
        Err(err) => eprintln!("No se pudo dibujar el QR ({err}). Texto crudo: {qr}"),
    }
}

/// Primera conexión: sube las pre-keys iniciales y se marca como disponible.
async fn on_open(messages: &MessagesSocket, auth_dir: &Path) {
    let mut creds = messages.socket.creds().await;
    if creds.first_unuploaded_pre_key_id <= 1 && !auth_dir.join("pre-key-1.json").exists() {
        if let Ok(prekeys) = get_next_pre_keys_node(&messages.auth, 30).await {
            if messages
                .socket
                .query(prekeys.node, Some(5_000))
                .await
                .is_ok()
            {
                creds.first_unuploaded_pre_key_id = prekeys.update.first_unuploaded_pre_key_id;
                creds.next_pre_key_id = prekeys.update.next_pre_key_id;
                let _ = messages.auth.write_creds(&creds).await;
            }
        }
    }
    let _ = messages
        .socket
        .send_presence_update(WaPresence::Available, None)
        .await;
    println!("Conectado como {:?}", creds.me.as_ref().map(|m| &m.id));
}

/// Consume `RecvEvent` y responde "pong" a "ping".
async fn handle_messages(mut rx: broadcast::Receiver<RecvEvent>, messages: Arc<MessagesSocket>) {
    loop {
        let event = match rx.recv().await {
            Ok(event) => event,
            // El consumidor fue lento y se perdieron eventos: se registra y se sigue.
            Err(RecvError::Lagged(n)) => {
                eprintln!("[recv] se omitieron {n} eventos por lentitud");
                continue;
            }
            // El canal se cerró (el socket terminó): salir del bucle.
            Err(RecvError::Closed) => break,
        };
        let RecvEvent::MessageUpsert {
            message,
            is_offline,
        } = event
        else {
            continue;
        };
        // Ignora el backlog offline y los mensajes propios.
        if is_offline || message.key.from_me == Some(true) {
            continue;
        }
        let Some(jid) = message.key.remote_jid.clone() else {
            continue;
        };
        let Some(text) = message.message.as_ref().and_then(extract_text) else {
            continue;
        };
        if !text.trim().eq_ignore_ascii_case("ping") {
            continue;
        }
        // Responde fuera del bucle de eventos para no retrasar los mensajes siguientes.
        let messages = Arc::clone(&messages);
        tokio::spawn(async move {
            let opts = MessageGenerationOptions {
                quoted: Some(Box::new(message)),
                ..Default::default()
            };
            if let Err(err) = messages
                .send_message(&jid, AnyMessageContent::Text("pong".to_string()), opts)
                .await
            {
                eprintln!("[ping] error enviando respuesta: {err}");
            }
        });
    }
}

/// Una conexión completa: crea el socket, procesa eventos y limpia al terminar.
async fn run_session(
    auth_dir: &Path,
    version: [u32; 3],
    pair_phone: Option<&str>,
) -> Result<SessionEnd, Box<dyn std::error::Error>> {
    // 1. Estado de autenticación (write-behind: la memoria manda, el disco se actualiza en lotes).
    let auth = Arc::new(
        MultiFileAuthState::new_with_options(
            auth_dir,
            MultiFileAuthStateOptions {
                write_behind: true,
                flush_interval_ms: 75,
                max_cache_entries: 16_384,
            },
        )
        .await?,
    );

    // 2. Configuración: con código de emparejamiento no se genera QR.
    let pairing = pair_phone.is_some() && !auth.creds.registered;
    let config = SocketConfig {
        version,
        browser: Browsers::macos("Chrome"),
        generate_qr: !pairing,
        ..Default::default()
    };

    // 3. Socket de transporte, envío y recepción.
    let socket = WaSocket::new(config, auth.creds.clone());
    let signal_repo = Arc::new(LibSignalRepository::new(Arc::clone(&auth), None));
    let messages = Arc::new(MessagesSocket::new(socket, Arc::clone(&auth), signal_repo));
    let recv = Arc::new(MessagesRecvSocket::new(Arc::clone(&messages)));

    // 4. Suscribirse ANTES de conectar para no perder los eventos iniciales.
    let mut socket_rx = messages.socket.subscribe();
    let recv_rx = recv.subscribe();
    let dispatcher = recv.spawn_node_dispatcher(messages.socket.subscribe(), DISPATCH_WORKERS);
    let handler = tokio::spawn(handle_messages(recv_rx, Arc::clone(&messages)));

    // 5. Conectar (WebSocket + handshake Noise).
    if let Err(err) = messages.socket.start().await {
        dispatcher.abort();
        handler.abort();
        let _ = auth.flush().await;
        return Err(err.into());
    }

    // 6. Código de emparejamiento opcional (requiere el socket abierto).
    if pairing {
        if let Some(phone) = pair_phone {
            match messages.socket.request_pairing_code(phone, None).await {
                Ok(code) if code.len() == 8 => {
                    println!("\nCódigo de vinculación: {}-{}\n", &code[..4], &code[4..]);
                }
                Ok(code) => println!("\nCódigo de vinculación: {code}\n"),
                Err(err) => eprintln!("No se pudo pedir el código de vinculación: {err}"),
            }
        }
    }

    // 7. Bucle de eventos de conexión.
    let mut opened = false;
    let end = loop {
        let event = match socket_rx.recv().await {
            Ok(event) => event,
            Err(RecvError::Lagged(n)) => {
                eprintln!("[socket] se omitieron {n} eventos por lentitud");
                continue;
            }
            Err(RecvError::Closed) => break SessionEnd::Dropped { opened },
        };
        match event {
            SocketEvent::ConnectionUpdate(update) => {
                if let Some(qr) = update.qr.as_deref() {
                    print_qr(qr);
                }
                match update.connection {
                    Some(ConnectionState::Open) => {
                        opened = true;
                        let messages = Arc::clone(&messages);
                        let dir = auth_dir.to_path_buf();
                        tokio::spawn(async move { on_open(&messages, &dir).await });
                    }
                    Some(ConnectionState::Close) => {
                        let code = update.last_disconnect.and_then(|d| d.status_code);
                        println!("Conexión cerrada (código {code:?})");
                        break match code {
                            Some(c) if c == DisconnectReason::LoggedOut as u16 => {
                                SessionEnd::LoggedOut
                            }
                            Some(c) if c == DisconnectReason::ConnectionReplaced as u16 => {
                                SessionEnd::Replaced
                            }
                            Some(c) if c == DisconnectReason::RestartRequired as u16 => {
                                SessionEnd::RestartRequired
                            }
                            _ => SessionEnd::Dropped { opened },
                        };
                    }
                    _ => {}
                }
            }
            // Las credenciales cambian (pairing, LID, pre-keys): persistirlas siempre.
            SocketEvent::CredsUpdate(creds) => {
                if let Err(err) = auth.write_creds(&creds).await {
                    eprintln!("Error guardando creds.json: {err}");
                }
            }
            // Los nodos los procesa el despachador.
            SocketEvent::Node(_) => {}
        }
    };

    // 8. Limpieza: detener tareas y forzar las escrituras pendientes a disco.
    handler.abort();
    dispatcher.abort();
    if let Err(err) = auth.flush().await {
        eprintln!("Error guardando claves pendientes: {err}");
    }
    Ok(end)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Argumentos: --auth <carpeta> y --pair <telefono>; o variable PAIR_NUMBER.
    let mut auth_dir = PathBuf::from("auth_quickstart");
    let mut pair_phone = std::env::var("PAIR_NUMBER").ok();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--auth" => {
                if let Some(dir) = args.next() {
                    auth_dir = PathBuf::from(dir);
                }
            }
            "--pair" => pair_phone = args.next(),
            _ => {}
        }
    }
    let pair_phone: Option<String> = pair_phone
        .map(|p| p.chars().filter(|c| c.is_ascii_digit()).collect())
        .filter(|p: &String| !p.is_empty());

    // Versión de WhatsApp Web (si no hay red usa la versión incluida en la librería).
    let version = fetch_latest_wa_web_version(Some(10_000)).await.version;

    let mut failures: u32 = 0;
    loop {
        match run_session(&auth_dir, version, pair_phone.as_deref()).await {
            Ok(SessionEnd::LoggedOut) => {
                eprintln!(
                    "La sesión fue cerrada desde el teléfono. Borra {} y vuelve a vincular.",
                    auth_dir.display()
                );
                break;
            }
            Ok(SessionEnd::Replaced) => {
                eprintln!("Otra sesión reemplazó a esta (440). Cerrando para no competir.");
                break;
            }
            Ok(SessionEnd::RestartRequired) => {
                failures = 0;
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            Ok(SessionEnd::Dropped { opened }) => {
                // Si llegó a conectar, el contador de fallos vuelve a empezar.
                failures = if opened { 1 } else { failures + 1 };
            }
            Err(err) => {
                failures += 1;
                eprintln!("Error de conexión: {err}");
            }
        }
        // Backoff exponencial: 2, 4, 8, 16 y 30 s (máximo).
        if failures > 0 {
            let wait = Duration::from_secs((1u64 << failures.min(5)).min(30));
            println!("Reconectando en {} s...", wait.as_secs());
            tokio::time::sleep(wait).await;
        }
    }
    Ok(())
}
