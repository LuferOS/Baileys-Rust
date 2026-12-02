<div align="center">

# Baileys-Rust (`baileys-rs`)

**Implementación nativa en Rust puro del protocolo WhatsApp Web Multi-Device (Baileys), diseñada para máxima estabilidad, baja latencia, consumo mínimo de memoria y ejecución sin dependencias nativas de OpenSSL ni `protoc` obligatorio.**

[![Stars](https://img.shields.io/github/stars/LuferOS/Baileys-Rust?style=for-the-badge&logo=github&color=f59e0b)](https://github.com/LuferOS/Baileys-Rust/stargazers)
[![Forks](https://img.shields.io/github/forks/LuferOS/Baileys-Rust?style=for-the-badge&logo=github&color=3b82f6)](https://github.com/LuferOS/Baileys-Rust/network/members)
[![Issues](https://img.shields.io/github/issues/LuferOS/Baileys-Rust?style=for-the-badge&logo=github&color=ef4444)](https://github.com/LuferOS/Baileys-Rust/issues)
[![Vistas del Proyecto](https://komarev.com/ghpvc/?username=LuferOS-Baileys-Rust&label=VISTAS&color=10b981&style=for-the-badge)](https://github.com/LuferOS/Baileys-Rust)

[![Version](https://img.shields.io/badge/version-0.1.0-orange?style=flat-square&logo=rust)](Cargo.toml)
[![Rust](https://img.shields.io/badge/Rust-2021%20Edition-dea584?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![Protobuf](https://img.shields.io/badge/Protobuf-prost%200.13%20%2B%20protox-6366f1?style=flat-square)](build.rs)
[![TLS](https://img.shields.io/badge/TLS-rustls%20%2B%20ring-0ea5e9?style=flat-square)](Cargo.toml)
[![Termux](https://img.shields.io/badge/Android-Termux%20Ready-22c55e?style=flat-square&logo=android)](https://termux.dev/)
[![WA Protocol](https://img.shields.io/badge/WA%20Web-2.3000.1043857760-25d366?style=flat-square&logo=whatsapp)](src/Defaults/mod.rs)

</div>

---

## Tabla de Contenidos

- [Características Destacadas](#características-destacadas)
- [Arquitectura del Proyecto](#arquitectura-del-proyecto)
- [Instalación y Compilación](#instalación-y-compilación)
- [Uso Rápido del CLI y Ejemplos](#uso-rápido-del-cli-y-ejemplos)
- [Guía Completa de Integración](#guía-completa-de-integración)
  - [1. Suscripción previa sin pérdida de eventos iniciales](#1-suscripción-previa-sin-pérdida-de-eventos-iniciales)
  - [2. Vinculación por Código (`companion_finish`) y Desactivación de QR](#2-vinculación-por-código-companion_finish-y-desactivación-de-qr)
  - [3. Confirmaciones ACK de mensajes (`MessageAck` / `BadAck`)](#3-confirmaciones-ack-de-mensajes-messageack--badack)
  - [4. Temas y Wallpapers en Chats y Grupos (`ChatThemeSetting` / Tipo 34)](#4-temas-y-wallpapers-en-chats-y-grupos-chatthemesetting--tipo-34)
  - [5. Mensajes AI Rich y Tarjetas HTML en Privado y Grupos (`AiRichBuilder`)](#5-mensajes-ai-rich-y-tarjetas-html-en-privado-y-grupos-airichbuilder)
  - [6. Gestión Multi-Sesión con `SubBotManager`](#6-gestión-multi-sesión-con-subbotmanager)
- [Optimizaciones de Estabilidad y Rendimiento](#optimizaciones-de-estabilidad-y-rendimiento)
- [Antes en Node.js (Baileys TS) vs Ahora en Rust (`baileys-rs`)](#antes-en-nodejs-baileys-ts-vs-ahora-en-rust-baileys-rs)
- [Verificación y Pruebas](#verificación-y-pruebas)
- [Consideraciones Operativas](#consideraciones-operativas)
- [Versiones y Compatibilidad](#versiones-y-compatibilidad)
- [Reportar Problemas](#reportar-problemas)

---

## Características Destacadas

- **Suscripción previa a la conexión (`WaSocket::new` + `start()`):** Suscríbete tanto al `WaSocket` como a `MessagesRecvSocket` antes de abrir el WebSocket y el handshake Noise, evitando condiciones de carrera o pérdida de `Connecting`, `Open`, `pair-device` o nodos iniciales.
- **Handshake de Pairing Code completo (`companion_hello` + `companion_finish`):** Negociación completa dentro de `WaSocket` (`notification` `link_code_companion_reg`), con derivación PBKDF2 fuera del executor asíncrono (`spawn_blocking`), validación estricta de claves y tamaños, envío de `<ack>` al servidor y reconexión segura verificando `creds.registered`.
- **Desactivación total del QR (`generate_qr: false`):** Omite la generación de QR, la emisión de `ConnectionUpdate { qr: Some(...) }` y el temporizador `"QR refs attempts ended"` (tanto por configuración inicial como dinámicamente mediante `set_qr_enabled(false)` o `--no-qr`).
- **Temas y Wallpapers de Grupos/Chats (`ChatThemeSetting` y `ProtocolMessage` tipo `34`):** Soporte completo en `WAProto`, cifrado de fondos personalizados (`MediaType::ChatWallpaper`, HKDF `"WhatsApp Chat Wallpaper Keys"`, ruta `/mms/chat-wallpaper-image`), envío con `mediatype="chat_theme"` y `type="media"`, API de alto nivel en `MessagesSocket` y decodificación entrante vía `ProcessMessageEvent::ChatThemeUpdate`.
- **Confirmación positiva de mensajes por ACK:** `MessagesRecvSocket` ahora emite `RecvEvent::MessageAck` (junto con `RecvEvent::MessageStatusUpdate` en `Status::ServerAck`, `timestamp` y `phash`) cuando WhatsApp confirma exitosamente un mensaje, manteniendo `RecvEvent::BadAck` para errores.
- **Compilación en Windows, Linux, macOS y Android/Termux sin fricción:** Usa `rustls` + `ring` en lugar de OpenSSL y compila `WAProto/WAProto.proto` automáticamente en Rust puro mediante `protox` si `protoc` no está disponible en el sistema.

---

## Arquitectura del Proyecto

```mermaid
flowchart LR
    A[WebSocket TLS<br/>tokio-tungstenite + rustls] --> B[Noise XX Handshake<br/>curve25519 + aes-gcm]
    B --> C[WABinary Codec<br/>BinaryNode Encode/Decode]
    C --> D[WAProto<br/>prost + protox]
    D --> E[Signal E2EE<br/>1:1 + SenderKey Grupos]
    E --> F[WaSocket / MessagesSocket<br/>Chats, Groups, Media, Themes, Mex]
    F --> G[MessagesRecvSocket & EventBuffer<br/>ACKs, Recibos, ChatThemeUpdate, History]
```

### Mapa de Módulos

| Módulo | Ruta | Responsabilidad principal |
| :--- | :--- | :--- |
| **Defaults** | `src/Defaults/` | Versión WA Web (`2.3000.1043857760`), timeouts, constantes Noise/ADV y `MediaType` (incluyendo `ChatWallpaper`). |
| **WABinary** | `src/WABinary/` | Codificador/decodificador binario XML (`BinaryNode`), utilidades JID (`@s.whatsapp.net`, `@g.us`, `@lid`, `@newsletter`) y buffer pre-alocado. |
| **WAProto** | `WAProto/`, `build.rs`, `src/proto.rs` | Definiciones Protobuf compiladas con `prost-build` (`protoc` del sistema o fallback en Rust puro con `protox`). |
| **Types** | `src/Types/` | `SocketConfig` (`generate_qr`), `ConnectionUpdate`, `SocketEvent`, `WaMessage`, `WaMessageKey`, `AuthenticationCreds` y tipos de grupo/chat/sync. |
| **Crypto & Noise** | `src/Utils/crypto.rs`, `noise_handler.rs` | AES-GCM, AES-CBC, AES-CTR, HMAC-SHA256/512, HKDF, Curve25519/X25519, PBKDF2 y framing Noise XX. |
| **Signal** | `src/Signal/` | Sesiones E2EE 1:1 (`X3DH` + `Double Ratchet`), `SenderKey` para grupos y mapeo/migración PN ↔ LID. |
| **Socket & SubBots** | `src/Socket/` | Ciclo de vida `WaSocket`, pairing code (`companion_finish`), envío (`MessagesSocket`), recepción/ACKs (`MessagesRecvSocket`), `SubBotManager`, grupos, comunidades, Newsletter, Mex y Business. |
| **Media & AppState** | `src/Utils/` | Cifrado multimedia, subida a `mmg.whatsapp.net`, `messages.rs` (`ChatThemeInput`), `process_message.rs`, LTHash y `MultiFileAuthState`. |
| **WAUSync & WAM** | `src/WAUSync/`, `src/WAM/` | Consultas USync (dispositivos, contactos, LID, estado, bot profile) y codificador binario de telemetría WAM v5. |

---

## Instalación y Compilación

### 1. Windows (`x86_64` / MSVC o GNU)

Solo necesitas **Rust** (`rustup` con `rustc >= 1.82`). No necesitas instalar OpenSSL ni `protoc.exe`: si no hay `protoc` en el `PATH`, `build.rs` compila `WAProto/WAProto.proto` automáticamente en Rust puro usando `protox`.

```powershell
git clone https://github.com/LuferOS/Baileys-Rust.git
cd Baileys-Rust
cargo test --lib
```

### 2. Android / Termux (`aarch64`)

Las optimizaciones de CPU ARM64 (`+neon,+aes,+sha2,+crc`) están acotadas únicamente a `target_arch = "aarch64"` en [`.cargo/config.toml`](.cargo/config.toml).

```bash
pkg update && pkg upgrade -y
pkg install -y rust git pkg-config ffmpeg
# Opcional: si instalas protobuf del sistema se usará directamente; si no, protox lo compila sin errores.
git clone https://github.com/LuferOS/Baileys-Rust.git
cd Baileys-Rust
cargo test --lib
```

### 3. Linux (Debian / Ubuntu) y macOS

```bash
sudo apt update && sudo apt install -y curl git build-essential ffmpeg
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
git clone https://github.com/LuferOS/Baileys-Rust.git
cd Baileys-Rust
cargo test --lib
```

### 4. Usar como dependencia en otro proyecto (`Cargo.toml`)

```toml
[dependencies]
baileys-rs = { git = "https://github.com/LuferOS/Baileys-Rust.git", branch = "main" }
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

> **Nota sobre TLS y dependencias nativas:** Tanto `tokio-tungstenite` como `reqwest` utilizan `rustls` con `ring` y raíces `webpki-roots` embebidas. No hay enlace dinámico con `openssl-sys`.

---

## Uso Rápido del CLI y Ejemplos

El binario principal [`src/main.rs`](src/main.rs) incluye un bot interactivo listo para probar la conexión, diagnóstico `.info`, pairing code, desactivación de QR y autoprueba local:

```bash
# 1. Verificación rápida local (sin red)
cargo run -- --self-test

# 2. Iniciar sesión mostrando QR en consola (carpeta por defecto: auth_info)
cargo run

# 3. Vincular por Pairing Code desactivando por completo el QR
cargo run -- --auth auth_bot --pair 573001234567

# 4. Iniciar sin generación ni temporizador de QR (útil para bots headless o pairing diferido)
cargo run -- --auth auth_bot --no-qr

# 5. Compilar en modo optimizado LTO
cargo build --release
```

Variables de entorno equivalentes soportadas por `src/main.rs`:
- `PAIR_NUMBER=573001234567` — solicita código de vinculación automáticamente si la sesión no está registrada.
- `NO_QR=1` — desactiva completamente la generación de QR en el socket.

Ejemplos adicionales incluidos en [`examples/`](examples/):
- [`examples/bot.rs`](examples/bot.rs): bot minimalista con reconexión automática, suscripción previa a `start()` y comando `.info`.
- [`examples/aura_reed.rs`](examples/aura_reed.rs): bot modular con `handler.rs`, métricas de rendimiento, locks atómicos y soporte de `--pair`.

```bash
cargo run --example bot
cargo run --example aura_reed
```

---

## Guía Completa de Integración

### 1. Suscripción previa sin pérdida de eventos iniciales

`WaSocket::new` inicializa el canal `broadcast` antes de abrir el WebSocket. De este modo puedes suscribirte a `WaSocket` y `MessagesRecvSocket`, arrancar tus listeners y luego llamar a `start().await?`:

```rust
use baileys_rs::signal::LibSignalRepository;
use baileys_rs::socket::{MessagesRecvSocket, MessagesSocket, RecvEvent, WaSocket};
use baileys_rs::types::{ConnectionState, SocketConfig, SocketEvent};
use baileys_rs::utils::{use_multi_file_auth_state, Browsers};
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let auth = Arc::new(use_multi_file_auth_state("auth_info").await?);

    let mut config = SocketConfig::default();
    config.browser = Browsers::macos("Chrome");

    // 1. Crear el socket sin conectar todavía
    let socket = WaSocket::new(config, auth.creds.clone());
    let signal_repo = Arc::new(LibSignalRepository::new(Arc::clone(&auth), None));
    let messages = Arc::new(MessagesSocket::new(
        socket,
        Arc::clone(&auth),
        signal_repo,
    ));
    let recv = Arc::new(MessagesRecvSocket::new(Arc::clone(&messages)));

    // 2. Suscribirse ANTES de iniciar la conexión
    let mut socket_rx = messages.socket.subscribe();
    let mut recv_rx = recv.subscribe();

    // 3. Arrancar tareas consumidoras antes de `start()`
    let recv_for_nodes = Arc::clone(&recv);
    tokio::spawn(async move {
        while let Ok(event) = socket_rx.recv().await {
            match event {
                SocketEvent::ConnectionUpdate(upd) => {
                    println!("Estado={:?} qr={:?}", upd.connection, upd.qr.is_some());
                    if matches!(upd.connection, Some(ConnectionState::Open)) {
                        println!("Sesión conectada sin pérdida de eventos iniciales");
                    }
                }
                SocketEvent::CredsUpdate(new_creds) => {
                    let _ = auth.write_creds(&new_creds).await;
                }
                SocketEvent::Node(node) => {
                    let r = Arc::clone(&recv_for_nodes);
                    tokio::spawn(async move {
                        let _ = r.process_node(&node).await;
                    });
                }
            }
        }
    });

    tokio::spawn(async move {
        while let Ok(ev) = recv_rx.recv().await {
            if let RecvEvent::MessageUpsert { message, .. } = ev {
                println!("Mensaje recibido: {:?}", message.key.id);
            }
        }
    });

    // 4. Iniciar WebSocket + Handshake Noise
    messages.socket.start().await?;
    Ok(())
}
```

También dispones de `WaSocket::event_channel(capacity)`, `WaSocket::new_with_events(config, creds, tx)` y `WaSocket::connect_with_events(config, creds, tx)` si prefieres inyectar un canal `broadcast::Sender<SocketEvent>` externo.

---

### 2. Vinculación por Código (`companion_finish`) y Desactivación de QR

Cuando deseas vincular únicamente mediante número telefónico sin emitir QR ni recibir desconexiones por `"QR refs attempts ended"`:

```rust
use baileys_rs::socket::WaSocket;
use baileys_rs::types::{ConnectionState, SocketConfig, SocketEvent};
use baileys_rs::utils::use_multi_file_auth_state;

async fn link_with_pairing_code() -> Result<(), Box<dyn std::error::Error>> {
    let auth = use_multi_file_auth_state("auth_pair").await?;

    let mut config = SocketConfig::default();
    config.generate_qr = false; // Desactiva QR y el temporizador de expiración

    let socket = WaSocket::new(config, auth.creds.clone());
    let mut rx = socket.subscribe();

    tokio::spawn(async move {
        while let Ok(ev) = rx.recv().await {
            match ev {
                SocketEvent::CredsUpdate(creds) => {
                    let _ = auth.write_creds(&creds).await;
                }
                SocketEvent::ConnectionUpdate(upd) => {
                    // Nunca emitirá `upd.qr = Some(...)`
                    if upd.is_new_login == Some(true) {
                        println!("Emparejamiento completado (pair-success)");
                    }
                    if let Some(ConnectionState::Open) = upd.connection {
                        println!("Sesión activa");
                    }
                }
                _ => {}
            }
        }
    });

    socket.start().await?;

    // Solicita código aleatorio (8 chars Crockford) o pasa `Some("MI8CODIG")` (8 chars alfanuméricos)
    let code = socket.request_pairing_code("+57 300 123 4567", None).await?;
    println!("Ingresa este código en WhatsApp: {}-{}", &code[..4], &code[4..]);

    // A partir de aquí, `WaSocket` procesa automáticamente `link_code_companion_reg`
    // (`primary_hello` -> `companion_finish` -> `<ack>` -> `pair-success`).
    Ok(())
}
```

**Flujo interno implementado:**
1. Si `generate_qr` es `false` (o si llamas `socket.set_qr_enabled(false)` o `request_pairing_code(...)`), `handle_pair_device` responde al servidor con `<iq type="result">` para mantener viva la sesión de registro, pero no genera QR ni programa el cierre por timeout.
2. `request_pairing_code` valida el número, ejecuta PBKDF2 en `spawn_blocking` y envía `<iq xmlns="md" type="set"><link_code_companion_reg stage="companion_hello" ...>`.
3. Cuando el teléfono responde con `<notification type="link_code_companion_reg">`, `WaSocket` verifica `stage="primary_hello"`, deriva `wrapped_key_bundle` y `adv_secret_key` en `spawn_blocking`, envía `<iq stage="companion_finish">` y confirma la notificación con `<ack>`.
4. Al llegar `<iq><pair-success>`, limpia `pairing_code`, marca `registered = true` y emite `CredsUpdate` + `ConnectionUpdate { is_new_login: Some(true) }`.

---

### 3. Confirmaciones ACK de mensajes (`MessageAck` / `BadAck`)

Al procesar nodos `<ack class="message">`, [`MessagesRecvSocket::handle_message_ack`](src/Socket/messages_recv.rs#L993-L1034) diferencia entre confirmaciones exitosas y rechazos del servidor:

```rust
use baileys_rs::proto::web_message_info::Status;
use baileys_rs::socket::{MessagesRecvSocket, RecvEvent};

async fn listen_acks(recv: &MessagesRecvSocket) {
    let mut rx = recv.subscribe();
    while let Ok(event) = rx.recv().await {
        match event {
            RecvEvent::MessageAck {
                key,
                status,
                timestamp,
                phash,
            } => {
                // `status` == Status::ServerAck as i32 (2)
                println!(
                    "ACK confirmado por WhatsApp id={:?} chat={:?} status={} t={:?} phash={:?}",
                    key.id, key.remote_jid, status, timestamp, phash
                );
            }
            RecvEvent::MessageStatusUpdate { key, status, .. } => {
                if status == Status::ServerAck as i32 {
                    println!("Estado actualizado a ServerAck para {:?}", key.id);
                }
            }
            RecvEvent::MessageReceiptUpdate {
                key,
                user_jid,
                status,
                ..
            } => {
                println!(
                    "Recibo de usuario {} para {:?}: status={}",
                    user_jid, key.id, status
                );
            }
            RecvEvent::BadAck { key, error } => {
                eprintln!("Error ACK en {:?}: código={}", key.id, error);
            }
            _ => {}
        }
    }
}
```

---

### 4. Temas y Wallpapers en Chats y Grupos (`ChatThemeSetting` / Tipo 34)

Compatible tanto con chats individuales como con grupos (`@g.us`, incluidos grupos con mensajes temporales/ephemeral activos):

```rust
use baileys_rs::socket::MessagesSocket;
use baileys_rs::utils::{chat_themes, ChatThemeInput, WaMediaUpload};

async fn customize_group_appearance(
    messages: &MessagesSocket,
    group_jid: &str,
    wallpaper_bytes: Vec<u8>,
) -> Result<(), Box<dyn std::error::Error>> {
    // A. Aplicar un tema oficial de WhatsApp al grupo
    messages.set_group_theme(group_jid, chat_themes::OCEAN).await?;

    // B. Configurar color sólido ARGB claro/oscuro + doodle
    messages
        .set_group_theme_color(
            group_jid,
            0xFF1E293B,         // background_light_argb
            Some(0xFF0F172A),   // background_dark_argb
            true,               // is_doodle_enabled
            Some(chat_themes::TEAL),
        )
        .await?;

    // C. Subir y aplicar un wallpaper personalizado cifrado (HKDF "WhatsApp Chat Wallpaper Keys" -> /mms/chat-wallpaper-image)
    messages
        .set_group_wallpaper(
            group_jid,
            WaMediaUpload::Bytes(wallpaper_bytes),
            Some(0.25), // dim_level opcional
            Some(chat_themes::EMERALD),
        )
        .await?;

    // D. Aplicar wallpaper de catálogo (stock) o animado
    messages
        .set_chat_stock_wallpaper(group_jid, "stock_wallpaper_id", Some(0.15), None)
        .await?;
    messages
        .set_chat_animated_wallpaper(group_jid, "animated_wallpaper_id", None, None)
        .await?;

    // E. Restablecer / limpiar el tema del grupo
    messages.clear_group_theme(group_jid).await?;

    // F. O construir un ajuste personalizado con `ChatThemeInput`
    let custom = ChatThemeInput::solid_color(0xFF102030)
        .with_color_scheme(chat_themes::LAVENDER);
    messages.send_chat_theme_setting(group_jid, custom).await?;
    Ok(())
}
```

**Temas predefinidos disponibles en `baileys_rs::utils::chat_themes`:**
`DEFAULT`, `LIGHT_BLUE`, `EMERALD`, `MINT`, `TEAL`, `PLUM`, `LAVENDER`, `PINK`, `SALMON`, `TERRACOTTA`, `CANARY`, `OLIVE`, `OCEAN`, `ORANGE`, `RED`, `DARK_GRAY`.

**Recepción de cambios de tema entrantes:**
Cuando otro miembro o dispositivo cambia el tema o wallpaper de un chat/grupo, `process_message` decodifica `ProtocolMessage` (`type == 34`) y emite `ProcessMessageEvent::ChatThemeUpdate { chat_id, setting, sender, sender_alt, message_timestamp }`.

---

### 5. Mensajes AI Rich y Tarjetas HTML en Privado y Grupos (`AiRichBuilder`)

Tanto `send_ai_rich_html`, `send_ai_rich_native_html` como `AiRichBuilder` + `send_ai_rich` funcionan en chats privados (`@s.whatsapp.net` / `@lid`) y en grupos (`@g.us`):

- Envuelven el `AiRichResponseMessage` dentro de `bot_forwarded_message` (`FutureProofMessage` campo 104) junto a `MessageContextInfo` (`device_list_metadata_version = 2`, `message_secret`, `bot_message_secret` y `bot_metadata` con `invoker_jid` y `bot_response_id`), sin inyectar el nodo de stanza `<bot biz_bot="1"/>` que provocaba rechazos **`479` (`smax-invalid`)**.
- Soportan `MessageGenerationOptions` (`quoted`, `mentions`, `ephemeral_expiration`) directamente sobre la tarjeta interna.

```rust
use baileys_rs::socket::MessagesSocket;
use baileys_rs::types::WaMessage;
use baileys_rs::utils::{AiRichBuilder, MessageGenerationOptions};

async fn send_html_cards(
    messages: &MessagesSocket,
    target_jid: &str, // privado "52155...@s.whatsapp.net" o grupo "120363...@g.us"
    quoted_msg: Option<WaMessage>,
) -> Result<(), Box<dyn std::error::Error>> {
    let creds = messages.socket.creds().await;
    let opts = MessageGenerationOptions {
        user_jid: creds.me.as_ref().map(|m| m.id.clone()),
        quoted: quoted_msg.map(Box::new),
        ..Default::default()
    };

    // Opción 1: helper directo HTML
    messages
        .send_ai_rich_html(
            target_jid,
            "Panel del Bot",
            "Baileys-Rust",
            "<div><h2>Hola</h2><p>Tarjeta HTML en 1:1 y grupos</p></div>",
            opts.clone(),
        )
        .await?;

    // Opción 2: builder completo con add_native_html_section
    let builder = AiRichBuilder::new()
        .title("Vista Nativa HTML")
        .footer("Baileys-Rust Engine")
        .disclaimer("Respuesta generada por bot")
        .add_native_html_section(
            "<div style='padding:12px'><h3>Bot Card</h3><p>Sin BadAck 479</p></div>",
            "https://github.com/LuferOS/Baileys-Rust",
            vec![],
        );

    messages.send_ai_rich(target_jid, &builder, opts).await?;
    Ok(())
}
```

---

### 6. Gestión Multi-Sesión con `SubBotManager`

[`SubBotManager`](src/Socket/subbots.rs) ya integra suscripción previa a `start()` y desactivación automática de QR cuando `pair_phone` está configurado:

```rust
use baileys_rs::socket::{SubBotConfig, SubBotEvent, SubBotManager};
use baileys_rs::defaults::BAILEYS_VERSION;

async fn start_subbot() {
    let manager = SubBotManager::new();
    let mut events = manager.subscribe();

    let mut cfg = SubBotConfig::new("subbot-1", "sessions/subbot-1", BAILEYS_VERSION);
    cfg.pair_phone = Some("573001234567".to_string());
    cfg.generate_qr = false;

    let _ = manager.start(cfg).await;

    while let Ok(ev) = events.recv().await {
        match ev {
            SubBotEvent::PairingCode { session_id, code } => {
                println!("[{}] Pairing code: {}", session_id, code);
            }
            SubBotEvent::Connected { session_id, jid, .. } => {
                println!("[{}] Conectado como {:?}", session_id, jid);
            }
            _ => {}
        }
    }
}
```

---

## Optimizaciones de Estabilidad y Rendimiento

1. **Eliminación de deadlock en el handshake `success`:** `WaSocket::handle_incoming_node` ya no espera `send_passive_iq(true).await` dentro del hilo de lectura del socket (lo que bloqueaba la lectura de la propia respuesta hasta el timeout); ahora lo ejecuta mediante `tokio::spawn` mientras emite `ConnectionState::Open` al instante.
2. **Consolidación de locks por envío:** `WebSocketSender` y `NoiseHandler` comparten un único `StdMutex<Option<ActiveSession>>` en `WaSocket`, reduciendo a 1 bloqueo la ruta crítica de `send_raw_message`.
3. **PBKDF2 fuera del runtime asíncrono:** La derivación de claves del pairing code (`2 << 16` iteraciones HMAC-SHA256) corre en `tokio::task::spawn_blocking` para no bloquear tareas de red.
4. **Pre-alocación en codec `WABinary`:** `encode_binary_node_with_opts` reserva `Vec::with_capacity(256)` evitando múltiples realocaciones por cada stanza enviada.
5. **Subida multimedia zero-copy en reintentos:** `upload_media_to_server` reutiliza `bytes::Bytes` entre hosts fallback y valida `r.status().is_success()` antes de deserializar JSON; `set_chat_wallpaper` limpia archivos cifrados temporales incluso ante error.
6. **Cierre limpio en TCP EOF y salida rápida de QR:** `WebSocketClient` emite `WebSocketEvent::Close("EOF")` si el stream TCP finaliza sin frame de cierre, y el temporizador del bucle QR se interrumpe inmediatamente mediante `Notify` al desconectar o vincular.

---

## Antes en Node.js (Baileys TS) vs Ahora en Rust (`baileys-rs`)

| Característica | Baileys (Node.js / TypeScript) | Baileys-Rust (`baileys-rs`) |
| :--- | :--- | :--- |
| **Runtime** | Node.js / V8 + Garbage Collector | Binario nativo compilado (sin GC) |
| **Criptografía** | OpenSSL / Node `crypto` + puentes nativos | Crates puros en Rust (`aes-gcm`, `curve25519-dalek`, `hkdf`, `pbkdf2`) |
| **TLS / HTTPS** | OpenSSL del sistema | `rustls` + `ring` con raíces `webpki` embebidas |
| **Protobuf** | `protobufjs` en runtime | `prost` generado en compilación (`protoc` o `protox` en Rust puro) |
| **Concurrencia** | Event loop monohilo | `tokio` multihilo + `spawn_blocking` para KDF + canales `broadcast` |
| **Suscripción temprana** | `makeWASocket()` + `sock.ev` síncrono | `WaSocket::new()` + `subscribe()` previo a `start().await?` |

### Comparativa rápida: Pairing sin QR + ACK + Tema de grupo

**Antes en TypeScript:**
```ts
const sock = makeWASocket({ auth: state, printQRInTerminal: false })
const code = await sock.requestPairingCode('573001234567')
sock.ev.on('messages.update', (updates) => console.log(updates))
```

**Ahora en Rust (`baileys-rs`):**
```rust
let mut cfg = SocketConfig { generate_qr: false, ..Default::default() };
let socket = WaSocket::new(cfg, auth.creds.clone());
let mut sock_rx = socket.subscribe(); // sin perder eventos iniciales
socket.start().await?;
let code = socket.request_pairing_code("573001234567", None).await?;
// `RecvEvent::MessageAck` al confirmar servidor y `messages.set_group_theme(...)` para grupos
```

---

## Verificación y Pruebas

Comandos recomendados para validar todo el proyecto de forma local:

```bash
# Lint estricto y compilación de librería, binarios y ejemplos configurados
cargo clippy --all-targets -- -D warnings

# Pruebas unitarias y compilación completa de todos los targets
cargo test --all-targets

# Pruebas de documentación
cargo test --doc

# Autoprueba offline del binario principal
cargo run -- --self-test
```

> **Nota sobre `examples/`:** [`Cargo.toml`](Cargo.toml) configura `autoexamples = false` y declara únicamente `aura_reed` y `bot` como ejemplos ejecutables, de modo que `examples/handler.rs`, `examples/debug.rs` y `examples/cmd/` se analizan correctamente como submódulos internos de `examples/aura_reed.rs` y `--all-targets` funciona sin errores.

---

## Consideraciones Operativas

- **Rendimiento de compilación en Termux (`/sdcard` vs `$HOME`):** Exporta `CARGO_TARGET_DIR=$HOME/.cargo-target` para evitar la lentitud de I/O del almacenamiento compartido de Android.
- **Versión de WhatsApp Web:** Usa `fetch_latest_wa_web_version` al iniciar para anunciar una revisión actualizada.
- **Integridad de `auth_info/`:** No elimines archivos individuales de sesiones Signal o `creds.json` por separado mientras existan chats activos para evitar errores `BadMac`.
- **Dependencia opcional de `ffmpeg`:** `extract_video_thumb` en utilidades de medios invoca `ffmpeg` si procesas miniaturas de video.
- **Aviso de responsabilidad:** Implementación independiente de código abierto no afiliada, respaldada ni autorizada por WhatsApp LLC o Meta. Úsala bajo tu propia responsabilidad evitando automatizaciones abusivas o envíos masivos.

---

## Versiones y Compatibilidad

| Componente | Versión / Estado |
| :--- | :--- |
| **Crate (`baileys-rs`)** | `0.1.0` |
| **Rust Edition** | `2021` (recomendado `rustc >= 1.82`) |
| **Protocolo WhatsApp Web** | `2.3000.1043857760` (actualizable dinámicamente vía `sw.js`) |
| **Plataformas soportadas** | Windows (`x86_64`), Linux (`x86_64`, `aarch64`), macOS, Android / Termux (`aarch64`) |
| **Compilación de Protobuf** | Automática vía `build.rs` (`prost-build 0.13` + fallback en Rust puro `protox 0.7`) |

---

## Reportar Problemas

¿Encontraste algún fallo o quieres proponer una mejora? Abre un issue directamente en GitHub:

**[Abrir un nuevo Issue en LuferOS/Baileys-Rust](https://github.com/LuferOS/Baileys-Rust/issues/new)**

Incluye en tu reporte:
1. Salida de `rustc --version`, `cargo --version` y plataforma (Windows, Linux o Termux).
2. Módulo afectado (`WABinary`, `Signal`, `Socket`, `Media`, `Messages`, `ProcessMessage` o `WAM`).
3. Salida completa de `RUST_BACKTRACE=1 cargo test --lib` o logs relevantes.
4. Fragmento mínimo reproducible y tipo de chat (`@s.whatsapp.net`, `@g.us`, `@lid` o `@newsletter`).

---

## Estrellas y Gráfica del Proyecto

Si este port te ayuda a desplegar bots ultrarrápidos en Termux, Windows o Linux, deja una estrella en el repositorio.

<div align="center">

[![Star History Chart](https://api.star-history.com/svg?repos=LuferOS/Baileys-Rust&type=Date)](https://star-history.com/#LuferOS/Baileys-Rust&Date)

</div>
