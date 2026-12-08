<div align="center">

# Baileys-Rust (`baileys-rs`)

**Implementación nativa en Rust puro del protocolo WhatsApp Web Multi-Device (puerto de Baileys), diseñada para estabilidad, baja latencia y bajo consumo de memoria, sin dependencias nativas de OpenSSL ni `protoc` obligatorio.**

[![Stars](https://img.shields.io/github/stars/LuferOS/Baileys-Rust?style=for-the-badge&logo=github&color=f59e0b)](https://github.com/LuferOS/Baileys-Rust/stargazers)
[![Forks](https://img.shields.io/github/forks/LuferOS/Baileys-Rust?style=for-the-badge&logo=github&color=3b82f6)](https://github.com/LuferOS/Baileys-Rust/network/members)
[![Issues](https://img.shields.io/github/issues/LuferOS/Baileys-Rust?style=for-the-badge&logo=github&color=ef4444)](https://github.com/LuferOS/Baileys-Rust/issues)
[![Vistas del Proyecto](https://komarev.com/ghpvc/?username=LuferOS-Baileys-Rust&label=VISTAS&color=10b981&style=for-the-badge)](https://github.com/LuferOS/Baileys-Rust)

[![Version](https://img.shields.io/badge/version-0.2.0-orange?style=flat-square&logo=rust)](Cargo.toml)
[![Rust](https://img.shields.io/badge/Rust-2021%20Edition-dea584?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![Protobuf](https://img.shields.io/badge/Protobuf-prost%200.13%20%2B%20protox-6366f1?style=flat-square)](build.rs)
[![TLS](https://img.shields.io/badge/TLS-rustls%20%2B%20ring-0ea5e9?style=flat-square)](Cargo.toml)
[![Termux](https://img.shields.io/badge/Android-Termux%20Ready-22c55e?style=flat-square&logo=android)](https://termux.dev/)
[![WA Protocol](https://img.shields.io/badge/WA%20Web-2.3000.1043857760-25d366?style=flat-square&logo=whatsapp)](src/Defaults/mod.rs)

</div>

`baileys-rs` es un cliente de WhatsApp Web Multi-Device escrito íntegramente en Rust. Se vincula a tu cuenta como un dispositivo más (por código QR o por código de emparejamiento), cifra y descifra con el protocolo Signal y expone una API asíncrona sobre `tokio` para enviar y recibir mensajes, administrar grupos, comunidades, canales, chats y perfiles de empresa. Es un puerto de la librería [Baileys](https://github.com/WhiskeySockets/Baileys) (TypeScript) con funciones adicionales inspiradas en [whatsmeow](https://github.com/tulir/whatsmeow).

> **Aviso importante.** Esta librería es **no oficial**: no tiene ninguna afiliación, respaldo ni autorización de WhatsApp LLC ni de Meta. Úsala respetando los [Términos de servicio de WhatsApp](https://www.whatsapp.com/legal/terms-of-service). Automatizar una cuenta puede provocar su **suspensión o bloqueo**. No la uses para spam, mensajes masivos ni mensajes no solicitados. Todo el riesgo es tuyo (consulta la [sección 28](#28-changelog-licencia-y-aviso-legal)).

---

## Índice

1. [Características](#1-características)
2. [Requisitos](#2-requisitos)
3. [Instalación](#3-instalación)
4. [Inicio rápido](#4-inicio-rápido)
5. [Arquitectura](#5-arquitectura)
6. [Autenticación y sesión](#6-autenticación-y-sesión)
7. [Configuración](#7-configuración)
8. [Ajuste de rendimiento](#8-ajuste-de-rendimiento)
9. [Eventos](#9-eventos)
10. [Enviar mensajes](#10-enviar-mensajes)
11. [Recibir y procesar mensajes](#11-recibir-y-procesar-mensajes)
12. [Mensajes AI Rich](#12-mensajes-ai-rich)
13. [Grupos y comunidades](#13-grupos-y-comunidades)
14. [Chats y app state](#14-chats-y-app-state)
15. [Presencia, perfil, privacidad y bloqueo](#15-presencia-perfil-privacidad-y-bloqueo)
16. [Encuestas, reacciones cifradas y mensajes secretos](#16-encuestas-reacciones-cifradas-y-mensajes-secretos)
17. [Historial y mensajes peer](#17-historial-y-mensajes-peer)
18. [Canales (newsletters)](#18-canales-newsletters)
19. [Business y catálogo](#19-business-y-catálogo)
20. [Usuarios, USync y LID](#20-usuarios-usync-y-lid)
21. [Multimedia](#21-multimedia)
22. [Llamadas](#22-llamadas)
23. [Referencia de API por tipo](#23-referencia-de-api-por-tipo)
24. [Equivalencias whatsmeow → baileys-rs](#24-equivalencias-whatsmeow--baileys-rs)
25. [Ejemplos incluidos](#25-ejemplos-incluidos)
26. [Solución de problemas](#26-solución-de-problemas)
27. [Desarrollo y pruebas](#27-desarrollo-y-pruebas)
28. [Changelog, licencia y aviso legal](#28-changelog-licencia-y-aviso-legal)

---

## 1. Características

**Conexión y sesión**
- WebSocket TLS (`tokio-tungstenite` + `rustls` con `ring`) y handshake **Noise XX**; sin OpenSSL.
- Vinculación por **código QR** o por **código de emparejamiento** (`request_pairing_code`), con QR desactivable (`generate_qr: false`).
- Suscripción previa a la conexión: `WaSocket::new` crea el canal de eventos antes de abrir el WebSocket, así no se pierde ningún evento inicial.
- Keep-alive con detección de conexiones muertas y estado de conexión (`ConnectionUpdate`) con código de desconexión.
- Gestión de varias cuentas con `SubBotManager`.

**Cifrado**
- Signal 1:1 (X3DH + Double Ratchet) y SenderKey para grupos; mapeo y migración **PN ↔ LID**.
- Cifrado multimedia (AES-CBC + HMAC-SHA256), subida a `mmg.whatsapp.net` y descarga con verificación de MAC.
- Almacén de claves en archivos con persistencia **write-behind**, caché y escritura atómica (`MultiFileAuthState`).

**Mensajes**
- Texto, citas, menciones, efímeros, "ver una vez", edición, borrado, reenvío, reacciones, ubicación, contactos, encuestas, mensajes fijados, invitaciones de grupo, temas y fondos de chat, estados (historias).
- Multimedia (imagen, vídeo, audio, documento, sticker) mediante `AnyMessageContent::Raw` y las utilidades de subida.
- Mensajes interactivos (botones nativos, webview, carrusel; experimental) y **AI Rich** (tarjetas con código, tablas, HTML, imágenes, mapas y LaTeX).
- Confirmaciones de lectura, recibos, ACK/BadAck del servidor y respuesta automática a recibos de reintento.

**Grupos, comunidades, chats y app state**
- Grupos y comunidades completos (crear, participantes, ajustes, invitaciones, solicitudes, efímeros).
- App state (LTHash, parches, snapshots): archivar, fijar, silenciar, destacar, etiquetas, marcar leído, borrar para mí, vaciar y borrar chats.

**Canales, Business y utilidades**
- Canales (newsletters) vía consultas Mex/GraphQL; catálogo, productos y perfil de empresa.
- USync (dispositivos, estado, contactos, LID), llamadas (rechazar, terminar, enlaces), enlaces QR de contacto, privacidad, presencia y perfil.

**Rendimiento**
- Despachador de nodos ordenado por chat y paralelo entre chats (`spawn_node_dispatcher`).
- Caché de metadatos de grupo, cifrado concurrente por dispositivo, canales de eventos de 8192 posiciones y bucles que sobreviven a `Lagged`.

### Antes en Node.js (Baileys TS) vs ahora en Rust (`baileys-rs`)

| Característica | Baileys (Node.js / TypeScript) | `baileys-rs` |
| :--- | :--- | :--- |
| **Runtime** | Node.js / V8 con recolector de basura | Binario nativo compilado, sin GC |
| **Criptografía** | `crypto` de Node y puentes nativos | Crates puros de Rust (`aes-gcm`, `curve25519-dalek`, `hkdf`, `pbkdf2`) |
| **TLS / HTTPS** | OpenSSL del sistema | `rustls` + `ring` con raíces `webpki` embebidas |
| **Protobuf** | `protobufjs` en tiempo de ejecución | `prost` generado en compilación (`protoc` o `protox`) |
| **Concurrencia** | Bucle de eventos monohilo | `tokio` multihilo, `spawn_blocking` para KDF y canales `broadcast` |
| **Suscripción temprana** | `makeWASocket()` + `sock.ev` | `WaSocket::new()` + `subscribe()` antes de `start().await?` |

---

## 2. Requisitos

| Requisito | Detalle |
| :--- | :--- |
| **Rust** | Edición 2021. Probado con `rustc 1.97.0`. `Cargo.toml` no declara `rust-version`; el código usa `Option::is_none_or` (estable desde Rust 1.82), por lo que 1.82 es el mínimo razonable. |
| **Sistemas operativos** | Windows (`x86_64`), Linux (`x86_64`, `aarch64`), macOS y Android/Termux (`aarch64`). |
| **OpenSSL** | No se necesita: TLS con `rustls` + `ring`. |
| **`protoc`** | No se necesita: `build.rs` usa el `protoc` del sistema (o la variable `PROTOC`) si funciona y, si no, compila `WAProto/WAProto.proto` en Rust puro con `protox`. |
| **`ffmpeg`** (opcional) | Solo para `extract_video_thumb` (miniaturas de vídeo). |
| **CPU / RAM** | Orientativo: compilar en modo `release` (LTO completo) tarda unos 3 minutos con 2 núcleos y conviene tener varios GB de RAM libres (ver [sección 3](#3-instalación) para equipos con poca memoria). En ejecución el consumo depende del número de chats activos y del tamaño de las cachés (ver [sección 8](#8-ajuste-de-rendimiento)). |
| **Red** | Salida a `web.whatsapp.com` (WebSocket `wss://web.whatsapp.com/ws/chat`) y a `mmg.whatsapp.net` (multimedia). |

**Android / Termux.** Las optimizaciones de CPU ARM64 (`+neon,+aes,+sha2,+crc`) están acotadas a `target_arch = "aarch64"` en [`.cargo/config.toml`](.cargo/config.toml). Exporta `CARGO_TARGET_DIR=$HOME/.cargo-target` para evitar la lentitud de E/S del almacenamiento compartido (`/sdcard`).

---

## 3. Instalación

### Como dependencia de tu proyecto

Desde una copia local del repositorio:

```toml
[dependencies]
baileys-rs = { path = "../Baileys-Rust" }
tokio = { version = "1", features = ["full"] }
# Opcionales según tu código: QR en terminal y subida de multimedia.
qrcode = "0.14"
base64 = "0.22"
```

Desde Git (sustituye la URL por la de tu repositorio o fork; la usada aquí es la de los badges de este README):

```toml
[dependencies]
baileys-rs = { git = "https://github.com/LuferOS/Baileys-Rust.git", branch = "main" }
tokio = { version = "1", features = ["full"] }
```

El crate se importa como `baileys_rs` (por ejemplo `use baileys_rs::socket::WaSocket;`). Los módulos públicos son `defaults`, `proto`, `signal`, `socket`, `types`, `utils`, `wa_binary`, `wam` y `wa_usync`.

### Compilar el repositorio

```bash
# Linux (Debian/Ubuntu): herramientas de compilación y Rust
sudo apt update && sudo apt install -y curl git build-essential ffmpeg
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Android / Termux
pkg update && pkg upgrade -y
pkg install -y rust git pkg-config ffmpeg

git clone https://github.com/LuferOS/Baileys-Rust.git
cd Baileys-Rust
cargo build            # depuración
cargo test --lib       # pruebas unitarias
```

En Windows basta con instalar Rust con `rustup` (MSVC o GNU); no hace falta `protoc.exe` ni OpenSSL.

### Perfil `release`

El `Cargo.toml` del repositorio define para `release`: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `debug = false` y `strip = true`.

```bash
cargo build --release            # binario: target/release/baileys-rs
cargo build --release --example quickstart
```

La compilación con LTO completo tarda unos 3 minutos en 2 núcleos. **Los perfiles de las dependencias no se heredan**: si usas `baileys-rs` como dependencia, copia esas opciones en la sección `[profile.release]` del `Cargo.toml` de tu proyecto.

### Equipos con poca RAM

El enlazado con LTO completo es lo que más memoria consume. Opciones, de menos a más drástica:

```bash
CARGO_BUILD_JOBS=1 cargo build --release     # un solo trabajo de compilación a la vez
cargo build                                   # sin LTO: mucho más rápido y ligero (binario más lento)
```

En `Cargo.toml` de tu proyecto puedes cambiar `lto = "fat"` por `lto = "thin"` o `lto = false` para reducir tiempo y memoria a cambio de algo de rendimiento. Si el proceso es terminado por falta de memoria ("Killed"), añade espacio de swap o usa `CARGO_BUILD_JOBS=1`.

---

## 4. Inicio rápido

El siguiente bot es completo y está pensado para producción: usa el estado de autenticación en disco, imprime el QR (o pide un código de emparejamiento), arranca el despachador de nodos, procesa eventos tolerando `Lagged`, responde `pong` a `ping`, guarda todo al desconectar y reconecta con espera exponencial. Es el archivo [`examples/quickstart.rs`](examples/quickstart.rs), que se compila en cada cambio del repositorio.

```bash
cargo run --example quickstart                                   # vincular con QR
cargo run --example quickstart -- --pair 573001234567            # vincular con código
cargo run --example quickstart -- --auth mi_sesion               # otra carpeta de sesión
PAIR_NUMBER=573001234567 cargo run --example quickstart          # código por variable de entorno
```

```rust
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
```

### Explicación paso a paso

1. **Estado de autenticación.** `MultiFileAuthState::new_with_options(dir, opciones)` carga `creds.json` (o crea credenciales nuevas) y abre el almacén de claves. Sus opciones se explican en la [sección 6](#6-autenticación-y-sesión).
2. **Configuración.** `SocketConfig` (ver [sección 7](#7-configuración)) con la versión de WhatsApp Web, el navegador anunciado y `generate_qr`. Si vas a vincular con código se desactiva el QR.
3. **Capas de socket.** `WaSocket` (transporte), `MessagesSocket` (envío, grupos, chats, etc.) y `MessagesRecvSocket` (recepción). Se crean sin conectar todavía. `LibSignalRepository` aporta el cifrado Signal y comparte el almacén de claves.
4. **Suscripción previa.** `subscribe()` en `WaSocket` y en `MessagesRecvSocket` **antes** de `start()`, para no perder `Connecting`, el QR ni los primeros nodos. `spawn_node_dispatcher(rx, N)` reparte los nodos entrantes en `N` workers: los de un mismo chat se procesan en orden y los de chats distintos en paralelo.
5. **Conexión.** `start().await?` abre el WebSocket y completa el handshake Noise. Solo puede llamarse una vez por `WaSocket`: para reconectar se crea un `WaSocket` nuevo (por eso `run_session` reconstruye todo).
6. **Código de emparejamiento.** `request_pairing_code(telefono, None)` devuelve un código de 8 caracteres que se introduce en WhatsApp > Dispositivos vinculados > Vincular con el número de teléfono. Requiere el socket abierto.
7. **Bucle de eventos.** `SocketEvent::ConnectionUpdate` trae el QR y los cambios de estado, `SocketEvent::CredsUpdate` las credenciales nuevas (se guardan con `write_creds`) y `SocketEvent::Node` lo atiende el despachador. `RecvError::Lagged` se registra y se continúa; `RecvError::Closed` termina el bucle.
8. **Responder.** `handle_messages` filtra el backlog offline (`is_offline`) y los mensajes propios, extrae el texto (incluyendo tarjetas AI Rich con `extract_rich_text`) y responde `pong` citando el mensaje. La respuesta se envía en una tarea aparte para no retrasar el bucle.
9. **Primera conexión.** `on_open` sube las 30 pre-keys iniciales si aún no se han subido y marca la cuenta como disponible con `send_presence_update(WaPresence::Available, None)`. Después, la librería repone pre-keys automáticamente cuando el servidor avisa de que quedan pocas.
10. **Cierre y reconexión.** Al terminar la conexión se abortan las tareas y se hace `auth.flush().await` para que ninguna clave pendiente se pierda. El código de desconexión decide qué hacer: `401` (`LoggedOut`) detiene el bot; `440` (`ConnectionReplaced`) también, para no competir con otra sesión; `515` (`RestartRequired`, ocurre justo tras vincular) reconecta de inmediato con las credenciales nuevas; cualquier otro motivo reconecta con espera exponencial (2, 4, 8, 16 y 30 s).

---

## 5. Arquitectura

### Recepción

```text
 WhatsApp ──► WebSocket TLS (tokio-tungstenite + rustls)
                 │  tramas binarias
                 ▼
          NoiseHandler.decode_frame          (Noise XX: AES-GCM por sesión)
                 │
                 ▼
          WABinary decode  →  BinaryNode
                 │
                 ▼
          WaSocket (bucle de lectura)         responde pair-device/pair-success,
                 │                            "success", stream:error…
                 ▼  broadcast<SocketEvent>   (ConnectionUpdate | CredsUpdate | Node)
   ┌─────────────┴──────────────┐
   │  tu bucle de eventos       │  spawn_node_dispatcher(rx, N)
   │  (QR, estado, credenciales)│     └─ hash(atributo "from") % N → worker
   └────────────────────────────┘          └─ cola por worker: orden por chat,
                                              chats distintos en paralelo
                                                   │
                                                   ▼
                                       MessagesRecvSocket.process_node
                                        ├─ <message>      descifra (Signal / SenderKey), recibos,
                                        │                 reintentos (send_retry_request)
                                        ├─ <receipt>      estados, recibos de usuario, reenvío por retry
                                        ├─ <notification> grupos, comunidades, pre-keys, caché
                                        ├─ <call>         eventos de llamada
                                        └─ <ack>          MessageAck / BadAck
                                                   │
                                                   ▼ broadcast<RecvEvent>
                                              tu código (recv.subscribe())
```

### Envío

```text
 send_message(jid, AnyMessageContent, MessageGenerationOptions)
        │
        ▼
 generate_wa_message        → Message proto + WaMessage (id, cita, menciones, efímero, edición…)
        │
        ▼
 relay_message(jid, &Message, MessageRelayOptions)
   ├─ grupo / estado: metadatos de grupo en caché (TTL, single-flight) o `group_participants`
   │     → get_usync_devices → cifrado SenderKey (skmsg)
   │     → SKDM solo a los dispositivos que aún no tienen la clave
   │        (assert_sessions + encrypt_participant_nodes, cifrado concurrente)
   ├─ 1:1: get_usync_devices([tú, destino]) → assert_sessions
   │     → encrypt_participant_nodes (dispositivos propios con DeviceSentMessage, los demás normal)
   └─ canal (newsletter): se envía en claro (nodo `plaintext`)
        │
        ▼
 auth.flush()               → el estado del ratchet queda en disco ANTES de enviar
        │
        ▼
 WaSocket.send_node → WABinary encode → Noise encrypt → WebSocket TLS ──► WhatsApp
```

### Módulos

| Módulo (`baileys_rs::…`) | Ruta | Responsabilidad |
| :--- | :--- | :--- |
| `socket` | `src/Socket/` | `WaSocket` (ciclo de vida, pairing, `query`, keep-alive), `MessagesSocket` (envío, receipts, grupos en caché), `MessagesRecvSocket` (recepción, ACK, reintentos), grupos, comunidades, chats, app state, newsletters/Mex, Business, USync, `SubBotManager` y cachés. |
| `utils` | `src/Utils/` | `MultiFileAuthState`, generación de mensajes (`AnyMessageContent`, `MessageGenerationOptions`), `AiRichBuilder`, multimedia (cifrado, subida, descarga), `process_message`, historial, app state (LTHash, parches), criptografía, Noise, utilidades de Signal y de versión. |
| `signal` | `src/Signal/` | `LibSignalRepository` (sesiones 1:1, SenderKey de grupos) y `LidMappingStore` (mapeo PN ↔ LID). |
| `wa_binary` | `src/WABinary/` | Codec `BinaryNode` (codificación y decodificación) y utilidades de JID (`@s.whatsapp.net`, `@g.us`, `@lid`, `@newsletter`). |
| `types` | `src/Types/` | `SocketConfig`, `SocketEvent`, `ConnectionUpdate`, `DisconnectReason`, `WaMessage`, `WaMessageKey`, `AuthenticationCreds` y tipos de grupo, chat, sync y Business. |
| `defaults` | `src/Defaults/` | Versión de WA Web, timeouts, constantes Noise/ADV y `MediaType`. |
| `proto` | `WAProto/`, `build.rs`, `src/proto.rs` | Mensajes Protobuf (`prost`) generados al compilar. |
| `wa_usync` | `src/WAUSync/` | Consultas USync (dispositivos, contactos, LID, estado, bot profile). |
| `wam` | `src/WAM/` | Codificador binario de telemetría WAM v5. |

Los tipos de `Socket` se re-exportan en `baileys_rs::socket::*`, los de `Utils` en `baileys_rs::utils::*`, etc.

---

## 6. Autenticación y sesión

### 6.1 Vincular con código QR

Con `generate_qr: true` (valor por defecto), el socket emite `SocketEvent::ConnectionUpdate` con `qr: Some(cadena)` cada vez que hay una referencia nueva. La primera dura 60 s y las siguientes 20 s; si se agotan todas sin escanear, el socket se cierra con el mensaje `"QR refs attempts ended"` (código `408`, `ConnectionLost`). Dibuja la cadena como QR (por ejemplo con el crate `qrcode`, como hace el [quickstart](#4-inicio-rápido)) y escanéala desde WhatsApp > Dispositivos vinculados.

Tras escanear, WhatsApp responde `pair-success`: el socket guarda la identidad en las credenciales, emite `CredsUpdate` y `ConnectionUpdate { is_new_login: Some(true) }`, y poco después el servidor cierra la conexión pidiendo un reinicio (`stream:error` con código `515`, `RestartRequired`). Hay que **guardar las credenciales** (`CredsUpdate`) y **reconectar** con un `WaSocket` nuevo, como en el quickstart.

### 6.2 Vincular con código de emparejamiento

```rust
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
```

Detalles:

- `request_pairing_code` desactiva el QR (`set_qr_enabled(false)`), exige el socket abierto (llámalo después de `start()`) y emite un `CredsUpdate` con el número y el código pendientes.
- El código es de 8 caracteres alfanuméricos. Con `None` se genera uno aleatorio (alfabeto Crockford); con `Some("MI8CODIG")` se usa el tuyo (exactamente 8 caracteres alfanuméricos, se convierte a mayúsculas).
- La derivación de clave (PBKDF2) corre en `spawn_blocking`. Después, `WaSocket` completa solo el intercambio `link_code_companion_reg` (`companion_hello` → `primary_hello` → `companion_finish`) y confirma con `<ack>`.
- Al llegar `pair-success` se marca `registered = true` y se emite `ConnectionUpdate { is_new_login: Some(true) }`. Igual que con QR, guarda las credenciales y reconecta cuando llegue `515`.
- `set_qr_enabled(false)` / `is_qr_enabled()` permiten apagar el QR en caliente.

### 6.3 `MultiFileAuthState` y sus opciones

`use_multi_file_auth_state(carpeta)` equivale a `MultiFileAuthState::new(carpeta)` con las opciones por defecto. Para controlar la persistencia usa `MultiFileAuthState::new_with_options(carpeta, MultiFileAuthStateOptions { .. })`.

| Opción (`MultiFileAuthStateOptions`) | Tipo | Por defecto | Efecto |
| :--- | :--- | :--- | :--- |
| `write_behind` | `bool` | `true` | `true`: `set_keys` actualiza la memoria y un hilo de fondo escribe los cambios en lotes. `false` (modo síncrono): cada `set_keys` escribe a disco antes de devolver. |
| `flush_interval_ms` | `u64` | `75` (`DEFAULT_FLUSH_INTERVAL_MS`) | Espera entre el primer cambio pendiente y la escritura del lote. `0` = escribir sin esperar. |
| `max_cache_entries` | `usize` | `16_384` (`DEFAULT_MAX_KEY_CACHE_ENTRIES`) | Máximo de entradas de claves en memoria. Las entradas con cambios sin escribir nunca se desalojan. Mínimo efectivo: 1. |

Métodos del estado (`MultiFileAuthState`):

| Método | Descripción |
| :--- | :--- |
| `new(folder)` / `new_with_options(folder, options)` | Abre (o crea) la carpeta y carga `creds.json` si existe. Falla con `AuthStateError::NotADirectory` si la ruta es un archivo. |
| `creds` (campo público) | `AuthenticationCreds` cargadas al abrir. Úsalas para crear `WaSocket` (`auth.creds.clone()`). |
| `write_creds(&creds)` | Guarda `creds.json` de inmediato y de forma atómica (archivo temporal + renombrado). |
| `save_creds()` | Guarda `self.creds` (las credenciales cargadas al abrir). |
| `flush()` | Fuerza a disco todos los cambios de claves pendientes. Llámalo antes de cerrar. |
| `set_write_behind(bool)`, `write_behind_enabled()` | Activa/desactiva y consulta el modo write-behind en caliente. |
| `set_flush_interval_ms(ms)`, `set_max_cache_entries(n)` | Ajustes en caliente. |
| `pending_writes()`, `cached_entries()` | Archivos con cambios sin escribir y entradas en memoria (diagnóstico). |
| `get_keys`, `set_keys`, `get_key_typed`, `set_key_typed`, `clear_cache` | Acceso de bajo nivel al almacén de claves (lo usa `LibSignalRepository`). |

```rust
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
```

### 6.4 Durabilidad: qué se puede perder

- **Credenciales (`creds.json`).** Se escriben con `write_creds` en cuanto llega `CredsUpdate`, de forma síncrona y atómica. Persiste siempre este evento (es lo que hace el quickstart).
- **Claves Signal (sesiones, pre-keys, SenderKey…).** En modo write-behind, `set_keys` solo actualiza la memoria y el disco se escribe en lotes (por defecto a los 75 ms del primer cambio). Si un lote falla se reintenta como mínimo un segundo después.
- **Al enviar.** `relay_message` hace `auth.flush()` justo antes de enviar cada mensaje cifrado, así nunca sale un mensaje cuyo estado de ratchet no esté en disco.
- **Al recibir.** El estado que avanza al descifrar un mensaje entrante puede tardar en llegar a disco. Un cierre abrupto del proceso (`kill -9`, corte de energía) dentro de esa ventana puede perder esos últimos cambios y provocar errores `Bad MAC` en mensajes posteriores. Un cierre limpio no pierde nada: el `Drop` de `MultiFileAuthState` hace un volcado final, pero lo correcto es llamar a `auth.flush().await` al desconectar o al recibir una señal de parada.
- **Modo síncrono** (`write_behind: false`): elimina esa ventana a costa de una escritura por cada operación de claves. Úsalo si priorizas la durabilidad sobre la velocidad.

### 6.5 Archivos de la carpeta de sesión

Cada clave se guarda en un archivo `<tipo>-<id>.json`; en el nombre `:` se sustituye por `-` y `/` por `__`. Las escrituras usan un archivo temporal `*.tmp` que se renombra al terminar.

| Archivo | Contenido |
| :--- | :--- |
| `creds.json` | Credenciales: claves Noise e identidad, `registered`, `me` (JID y LID), `adv_secret_key`, contadores de pre-keys, etc. |
| `session-*.json` | Sesiones Signal 1:1 por dispositivo. |
| `pre-key-*.json` | Pre-keys Signal. |
| `sender-key-*.json`, `sender-key-memory-*.json` | Claves de grupo (SenderKey) y registro de a qué dispositivos ya se enviaron. |
| `identity-key-*.json` | Identidades de contactos. |
| `app-state-sync-key-*.json`, `app-state-sync-version-*.json` | Claves y versiones del app state. |
| `lid-mapping-*.json`, `device-list-*.json`, `tctoken-*.json` | Mapeo LID↔PN, listas de dispositivos y tokens de confianza. |

**No borres archivos sueltos** (por ejemplo solo `creds.json` o solo las sesiones) mientras existan chats activos: el desajuste provoca `Bad MAC`. Para empezar de cero, borra la carpeta completa. Las copias de seguridad deben hacerse con el bot detenido (o tras `flush()`).

### 6.6 Cerrar sesión

```rust
// Cierra la sesión en WhatsApp (elimina este dispositivo vinculado) y cierra el socket.
messages.socket.logout(None).await?;
// La librería NO borra la carpeta de sesión: hazlo tú para poder vincular de nuevo.
tokio::fs::remove_dir_all("auth_info").await?;
```

`logout` envía `remove-companion-device` (elimina este dispositivo en el teléfono) y cierra el socket con código `401` (`LoggedOut`). La librería no borra la carpeta: hazlo tú. Cuando es el teléfono quien cierra la sesión, el socket se cierra con `401` y el procedimiento es el mismo: borrar la carpeta y volver a vincular.

### 6.7 Varias cuentas

Usa **una carpeta de autenticación por cuenta** y un `WaSocket` por cuenta (cada uno con su `MessagesSocket`). `SubBotManager` automatiza esto: arranca cada sesión en su propia tarea, reconecta con espera creciente (hasta 5 s) si `auto_reconnect` es `true` y emite `SubBotEvent`.

```rust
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
```

`SubBotConfig` tiene los campos `session_id`, `auth_dir`, `pair_phone` (vincula con código y sin QR), `generate_qr`, `wa_version`, `browser`, `mark_online`, `auto_reconnect`, `connect_timeout_ms` y `default_query_timeout_ms` (8000 ms por defecto en ambos timeouts). `SubBotManager` ofrece además `active_count()`, `list_statuses()`, `get_messages_socket(id)` (para enviar con la sesión) y `stop(id)` / `stop_all()`.

---

## 7. Configuración

`SocketConfig` implementa `Default`; construye la tuya con `..Default::default()`.

| Campo | Tipo | Valor por defecto | Para qué sirve |
| :--- | :--- | :--- | :--- |
| `version` | `WaVersion` (`[u32; 3]`) | `BAILEYS_VERSION` = `[2, 3000, 1043857760]` | Versión de WhatsApp Web que se anuncia al conectar. Actualízala con `fetch_latest_wa_web_version`. |
| `browser` | `[String; 3]` | `Browsers::macos("Chrome")` = `["Mac OS", "Chrome", "14.4.1"]` | Sistema, navegador y versión que aparecen en "Dispositivos vinculados". Si `browser[1]` contiene "android" se usa la plataforma Android; con `sync_full_history` y navegador `"Desktop"` se ajusta la subplataforma (Mac OS/Windows). |
| `wa_websocket_url` | `String` | `"wss://web.whatsapp.com/ws/chat"` | Endpoint WebSocket. Si las credenciales tienen `routing_info`, se añade como parámetro `ED`. |
| `connect_timeout_ms` | `u64` | `20_000` | Tiempo máximo para abrir el WebSocket y para recibir la respuesta del handshake. |
| `keep_alive_interval_ms` | `u64` | `30_000` | Intervalo del ping de mantenimiento. Si no llega tráfico en `intervalo + 5 s`, o fallan 2 pings seguidos sin tráfico, la conexión se cierra con `408`. El ping espera como máximo `min(intervalo, 20 s)`. |
| `default_query_timeout_ms` | `u64` | `60_000` | Tiempo de espera por defecto de `WaSocket::query` y de las consultas IQ de alto nivel. |
| `mark_online_on_connect` | `bool` | `true` | Campo reservado: el socket actual no lo lee (solo se propaga desde `SubBotConfig::mark_online`). Para aparecer en línea llama `send_presence_update(WaPresence::Available, None)` al abrir, como hace el quickstart. |
| `sync_full_history` | `bool` | `true` | En el registro de un dispositivo nuevo solicita sincronización completa del historial (`require_full_sync`). Solo tiene efecto al vincular. |
| `generate_qr` | `bool` | `true` | Genera el QR y su temporizador. Con `false` no se emite `qr` (usa el código de emparejamiento). |
| `country_code` | `String` | `"US"` | Código de país ISO 3166-1 alfa-2 que se envía en el `user-agent` del login. |
| `push_name` | `Option<String>` | `None` | Nombre de perfil que se anuncia en el payload de login. |
| `headers` | `HashMap<String, String>` | vacío | Cabeceras HTTP adicionales del handshake WebSocket (la cabecera `Origin` ya se añade sola). |

```rust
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
```

`Browsers` ofrece `ubuntu`, `macos`, `baileys`, `windows`, `android` y `appropriate` (según el sistema operativo actual); todos devuelven `[String; 3]`.

### Constantes relevantes

| Constante | Valor | Se usa |
| :--- | :--- | :--- |
| `defaults::BAILEYS_VERSION` | `[2, 3000, 1043857760]` | Sí (`version` por defecto) |
| `defaults::DEFAULT_WA_WEBSOCKET_URL` | `wss://web.whatsapp.com/ws/chat` | Sí |
| `defaults::DEFAULT_ORIGIN` | `https://web.whatsapp.com` | Sí (cabecera `Origin`) |
| `defaults::DEFAULT_CONNECT_TIMEOUT_MS` | `20_000` | Sí (`connect_timeout_ms`) |
| `defaults::DEFAULT_KEEP_ALIVE_INTERVAL_MS` | `30_000` | Sí (`keep_alive_interval_ms`) |
| `defaults::DEFAULT_QUERY_TIMEOUT_MS` | `60_000` | Sí (`default_query_timeout_ms`) |
| `defaults::DEFAULT_MAX_MSG_RETRY_COUNT` | `5` | Sí (reenvíos máximos por recibo de reintento) |
| `defaults::MIN_PREKEY_COUNT` | `5` | Sí (reposición de pre-keys) |
| `defaults::WA_DEFAULT_EPHEMERAL` | `7 * 24 * 60 * 60` (7 días, en segundos) | Sí (efímeros) |
| `defaults::STATUS_EXPIRY_SECONDS` | `24 * 60 * 60` | Sí (estados caducados) |
| `defaults::DEFAULT_CACHE_TTL_USER_DEVICES` | `5 * 60` | Sí (caché de dispositivos) |
| `defaults::INITIAL_PREKEY_COUNT` | `812` | Solo referencia |
| `defaults::UPLOAD_TIMEOUT_MS` | `30_000` | Solo referencia |
| `defaults::DEFAULT_RETRY_REQUEST_DELAY_MS` | `250` | Solo referencia |
| `defaults::HISTORY_SYNC_PAUSED_TIMEOUT_MS` | `120_000` | Solo referencia |
| `defaults::PLACEHOLDER_MAX_AGE_SECONDS` | `14 * 24 * 60 * 60` | Solo referencia |
| `defaults::UNAUTHORIZED_CODES` | `[401, 403, 419]` | Solo referencia |
| `socket::DEFAULT_GROUP_CACHE_TTL` | 5 min | Sí (caché de grupos) |
| `socket::SENT_MESSAGE_CACHE_CAPACITY` / `SENT_MESSAGE_CACHE_TTL` | 1000 mensajes / 15 min | Sí (responder recibos de reintento) |
| `socket::DEFAULT_EVENT_CHANNEL_CAPACITY` | `8192` | Sí (canal de `SocketEvent`) |
| `socket::RECV_EVENT_CHANNEL_CAPACITY` | `8192` | Sí (canal de `RecvEvent`, no configurable) |
| `utils::DEFAULT_MAX_KEY_CACHE_ENTRIES` | `16_384` | Sí (`max_cache_entries`) |
| `utils::DEFAULT_FLUSH_INTERVAL_MS` | `75` | Sí (`flush_interval_ms`) |

"Solo referencia" significa que la constante es pública pero ninguna ruta de código interna la lee hoy.

---

## 8. Ajuste de rendimiento

### 8.1 Guía práctica

| Qué ajustar | Dónde | Recomendación |
| :--- | :--- | :--- |
| **Workers del despachador** | `spawn_node_dispatcher(rx, workers)` | Los nodos de un mismo chat siempre van al mismo worker (orden garantizado) y los chats distintos se reparten por hash. Valores usados en los ejemplos: 16 en `bot` y en el binario principal, 8 en `quickstart`. En 1–2 núcleos o VPS pequeños, 2–4 bastan; sube el número si atiendes muchos chats a la vez. `workers` mínimo efectivo: 1. |
| **Escritura de claves** | `flush_interval_ms`, `write_behind` | Intervalo mayor = menos escrituras y menos E/S (útil en SD/almacenamiento lento) pero ventana de pérdida más larga ante un cierre abrupto. `write_behind: false` maximiza la durabilidad. Ver [6.4](#64-durabilidad-qué-se-puede-perder). |
| **Caché de claves** | `max_cache_entries` | Por defecto 16 384 entradas. Reduce a 2 000–4 000 en equipos con poca RAM (más lecturas de disco); sube si gestionas miles de chats. |
| **Caché de grupos** | `MessagesSocket::set_group_cache_ttl(Duration)` | Por defecto 5 min. Evita una consulta `w:g2` por cada envío a un grupo. Se invalida sola con notificaciones, cambios locales y `BadAck`. Con TTL alto ahorras consultas; con TTL bajo reflejas antes cambios de participantes. También puedes sembrarla con `cache_group_metadata` o invalidarla con `invalidate_group_cache(jid)`. |
| **Capacidad de canales** | `WaSocket::event_channel(capacity)` + `new_with_events` | El canal de `SocketEvent` es de 8192 por defecto (configurable); el de `RecvEvent` es fijo (8192). Si un consumidor es lento verá `Lagged`: procesa rápido en el bucle y deriva el trabajo pesado a tareas (`tokio::spawn`). |
| **Keep-alive** | `keep_alive_interval_ms` | 30 s por defecto. Intervalos mayores reducen tráfico pero tardan más en detectar una conexión muerta. |
| **Timeouts** | `connect_timeout_ms`, `default_query_timeout_ms` | Súbelos en redes lentas; bájalos si prefieres fallar rápido y reintentar. |
| **Perfil `release`** | `Cargo.toml` | Ejecuta siempre `--release` en producción (LTO completo, `codegen-units = 1`, `strip`). |
| **Termux / VPS pequeños** | Entorno | `CARGO_TARGET_DIR=$HOME/.cargo-target`; `CARGO_BUILD_JOBS=1` al compilar; pocos workers; `max_cache_entries` bajo; no habilitar `sync_full_history` si no necesitas el historial (`false`). |

```rust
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
```

Monitorización:

```rust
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
```

Canal de eventos propio con más capacidad:

```rust
use baileys_rs::socket::WaSocket;
use baileys_rs::types::SocketConfig;

// Canal de eventos propio con más capacidad que los 8192 por defecto.
let (events_tx, _first_rx) = WaSocket::event_channel(32_768);
let socket = WaSocket::new_with_events(SocketConfig::default(), creds, events_tx);
let _rx = socket.subscribe();
```

### 8.2 Resultados medidos

Benchmark del `CHANGELOG.md` de la versión 0.2.0 (3 ejecuciones, mediana):

| Métrica | Antes | Ahora | Cambio |
| :--- | :--- | :--- | :--- |
| Almacén de claves: set+get secuencial | 226 µs/op | 31 µs/op | −86 % |
| Almacén de claves: 6400 operaciones concurrentes (64 tareas) | 1053 ms | 136 ms | −87 % |
| Codec WABinary encode+decode | 8,4 µs/op | 8,6 µs/op | sin cambio (ruido) |

El repositorio no incluye el programa de benchmark original. Puedes medir el almacén de claves en tu máquina con este micro-benchmark (ejecútalo con `write_behind` en `true` y en `false`); los valores absolutos dependen de tu disco y CPU, así que no tienen por qué coincidir con la tabla:

```rust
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
```

### 8.3 Optimizaciones de estabilidad y rendimiento

1. **Eliminación de deadlock en el handshake `success`:** `WaSocket::handle_incoming_node` ya no espera `send_passive_iq(true).await` dentro del hilo de lectura del socket (lo que bloqueaba la lectura de la propia respuesta hasta el timeout); ahora lo ejecuta mediante `tokio::spawn` mientras emite `ConnectionState::Open` al instante.
2. **Consolidación de locks por envío:** `WebSocketSender` y `NoiseHandler` comparten un único `StdMutex<Option<ActiveSession>>` en `WaSocket`, reduciendo a 1 bloqueo la ruta crítica de `send_raw_message`.
3. **PBKDF2 fuera del runtime asíncrono:** la derivación de claves del código de emparejamiento (`2 << 16` iteraciones HMAC-SHA256) corre en `tokio::task::spawn_blocking` para no bloquear las tareas de red.
4. **Preasignación en el codec `WABinary`:** `encode_binary_node_with_opts` reserva `Vec::with_capacity(256)`, evitando varias reasignaciones por cada stanza enviada.
5. **Subida multimedia sin copias en reintentos:** `upload_media_to_server` reutiliza `bytes::Bytes` entre hosts de respaldo y valida `r.status().is_success()` antes de deserializar JSON; `set_chat_wallpaper` limpia los archivos cifrados temporales incluso ante error.
6. **Cierre limpio en EOF de TCP y salida rápida del QR:** `WebSocketClient` emite `WebSocketEvent::Close("EOF")` si el flujo TCP termina sin trama de cierre, y el temporizador del bucle QR se interrumpe de inmediato mediante `Notify` al desconectar o vincular.
7. **Persistencia write-behind de claves Signal:** `set_keys` actualiza la memoria al instante y las escrituras se agrupan en segundo plano (un solo `spawn_blocking` cada 75 ms). Antes de enviar cada mensaje cifrado se fuerza un `flush()` agrupado, así nunca sale un mensaje cuyo estado de ratchet no esté en disco. Benchmark: set+get secuencial **226 µs → 31 µs** (−86 %), 6400 operaciones concurrentes **1053 ms → 136 ms** (−87 %).
8. **Caché de metadatos de grupo:** los envíos a grupos ya no hacen un IQ `w:g2` por mensaje (TTL 5 min, single-flight, invalidación por `w:gp2`, cambios locales y `BadAck`).
9. **Recibos de reintento respondidos:** se reenvía el mensaje al dispositivo que no pudo descifrarlo (fin de *"Esperando el mensaje"*), con límite local de 5 reenvíos y verificación de destinatario.
10. **Despachador ordenado y paralelo:** `MessagesRecvSocket::spawn_node_dispatcher(rx, workers)` mantiene el orden por chat y procesa chats distintos en paralelo; `RecvError::Lagged` ya no cierra los bucles de eventos.
11. **Noise y Signal más ligeros:** el *key schedule* AES-GCM se calcula una vez por sesión, `decode_frame` no copia ni hace *drain* cuadrático, los locks de Signal llevan conteo de referencias (sin fugas) y el cifrado por dispositivo es concurrente.

Consulta [`CHANGELOG.md`](CHANGELOG.md) para la lista completa.

---

## 9. Eventos

La librería emite dos flujos independientes, ambos canales `tokio::sync::broadcast` de 8192 posiciones. Un receptor solo ve los eventos emitidos **después** de suscribirse, por eso hay que suscribirse antes de `start()`.

| Canal | Obtención | Tipo de evento |
| :--- | :--- | :--- |
| Socket (conexión, credenciales, nodos crudos) | `WaSocket::subscribe()` (en `MessagesSocket` es `messages.socket.subscribe()`) | `SocketEvent` |
| Recepción (mensajes, recibos, llamadas, ACK) | `MessagesRecvSocket::subscribe()` | `RecvEvent` |

### 9.1 `SocketEvent`

| Variante | Contenido | Cuándo llega |
| :--- | :--- | :--- |
| `ConnectionUpdate(ConnectionUpdate)` | Cambios de conexión (ver abajo). | `start()` (`Connecting`), nuevo QR, `pair-success`, login correcto (`Open`), fin de la sincronización offline, cierre (`Close`). |
| `CredsUpdate(Box<AuthenticationCreds>)` | Instantánea completa de las credenciales. | Pairing, recepción del LID tras el login, solicitud de código de emparejamiento. **Guárdala siempre** (`auth.write_creds(&creds)`). |
| `Node(BinaryNode)` | Nodo XMPP binario recibido tal cual. | Cada nodo entrante. Lo consume `spawn_node_dispatcher`; solo reacciona tú si necesitas nodos crudos. |

`ConnectionUpdate` es una estructura con campos opcionales: solo trae rellenos los que cambian.

| Campo | Tipo | Significado |
| :--- | :--- | :--- |
| `connection` | `Option<ConnectionState>` | `Connecting` (al llamar `start()`), `Open` (login completado) o `Close`. |
| `last_disconnect` | `Option<LastDisconnect>` | En `Close`: `error: Option<String>`, `status_code: Option<u16>` y `timestamp_ms: u64`. |
| `is_new_login` | `Option<bool>` | `Some(true)` justo tras `pair-success`. |
| `qr` | `Option<String>` | Cadena para dibujar el QR (solo con `generate_qr: true`). |
| `received_pending_notifications` | `Option<bool>` | `Some(false)` en `Connecting`; `Some(true)` cuando el servidor termina de entregar lo pendiente offline. |

**Códigos de desconexión** (`DisconnectReason`, `DisconnectReason::from_code(u16)`; `status_code` puede traer otros valores):

| Código | Variante | Causa habitual | Qué hacer |
| :--- | :--- | :--- | :--- |
| 428 | `ConnectionClosed` | WebSocket cerrado, EOF, error de red, `xmlstreamend` | Reconectar. |
| 408 | `ConnectionLost` | Keep-alive sin respuesta; QR sin escanear (`"QR refs attempts ended"`) | Reconectar (si fue el QR, mostrará uno nuevo). |
| 440 | `ConnectionReplaced` | Otra sesión reemplazó a esta (`conflict`/`replaced`) | No reconectar a ciegas: dos procesos competirían entre sí. |
| 401 | `LoggedOut` | Sesión cerrada (`logout`, `device_removed`, desde el teléfono) | No reconectar. Borrar la carpeta de sesión y vincular de nuevo. |
| 500 | `BadSession` | Error de descifrado Noise, `pair-success` inválido o error de flujo sin código | Reconectar; si persiste, empezar con sesión nueva. |
| 515 | `RestartRequired` | El servidor pide reiniciar (siempre justo tras vincular) | Reconectar de inmediato con las credenciales guardadas. |
| 411 | `MultideviceMismatch` | El servidor indica que falta el beta multidispositivo | Revisar la cuenta. |
| 403 | `Forbidden` | Rechazo del servidor (`failure`) | Revisar el estado de la cuenta; no reintentar en bucle. |
| 503 | `UnavailableService` | Servicio no disponible | Reconectar con espera. |

### 9.2 `RecvEvent`

| Variante | Campos | Cuándo llega |
| :--- | :--- | :--- |
| `MessageUpsert` | `message: WaMessage`, `is_offline: bool` | Mensaje entrante ya descifrado (`is_offline` indica que viene del backlog offline), mensajes propios enviados desde otros dispositivos (`key.from_me == Some(true)`) y mensajes de sistema generados a partir de notificaciones de grupo/comunidad (con `message_stub_type`; `message.message` puede ser `None`). También los mensajes que no pudo descifrar (marcados como stub de cifrado) tras pedir el reintento. |
| `MessageStatusUpdate` | `key`, `status: i32`, `timestamp: Option<u64>` | Estado de un mensaje **enviado por ti** en chats 1:1: entregado, leído, reproducido; también el `ServerAck`. |
| `MessageReceiptUpdate` | `key`, `user_jid: String`, `status: i32`, `timestamp` | Igual, pero en **grupos y estados**: un evento por participante. |
| `Call(WaCallEvent)` | `chat_id`, `from`, `caller_pn`, `id`, `timestamp_secs`, `offline`, `status`, `is_video`, `is_group`, `group_jid`, `latency_ms` | Oferta, rechazo, aceptación o fin de una llamada (`status`: `"offer"`, `"timeout"`, `"terminate"`, `"reject"`, `"accept"`…). Ver [sección 22](#22-llamadas). |
| `MessageAck` | `key`, `status`, `timestamp`, `phash: Option<String>` | El servidor confirmó la recepción de un mensaje tuyo (`status` = `ServerAck`). |
| `BadAck` | `key`, `error: String` | El servidor rechazó un mensaje tuyo (por ejemplo `479`, `smax-invalid`). En grupos, invalida la caché de participantes. |
| `Processed(ProcessMessageEvent)` | Ver [sección 17.1](#171-procesar-mensajes-process_message) | Resultado del procesamiento automático de mensajes de protocolo, reacciones, respuestas a eventos y mensajes de sistema (revocaciones, ediciones, reacciones, claves de app state, historial, cambios de grupo…). Nunca trae `ProcessMessageEvent::MessageUpsert` (ya llega como `RecvEvent::MessageUpsert`). Se desactiva con `set_process_messages(false)`. |
| `PresenceUpdate(PresenceUpdate)` | `id: String`, `presences: HashMap<String, PresenceData>` | Presencia o estado de chat (escribiendo, grabando, en línea, visto por última vez). Ver [sección 15](#15-presencia-perfil-privacidad-y-bloqueo). |

Valores de `status` (`proto::web_message_info::Status`, se compara con `Status::X as i32`): `Error = 0`, `Pending = 1`, `ServerAck = 2`, `DeliveryAck = 3`, `Read = 4`, `Played = 5`. Un `ServerAck` emite a la vez `MessageAck` y `MessageStatusUpdate`.

> `RecvEvent::Processed` envuelve el `ProcessMessageEvent` (módulo `utils::process_message`) que produce el procesamiento automático de cada mensaje. También puedes llamar tú a `process_message` (opcional, sección 17.1).

### 9.3 Patrón recomendado

1. Crear sockets sin conectar y **suscribirse a ambos canales**.
2. Lanzar `spawn_node_dispatcher(messages.socket.subscribe(), N)`: sin él no se procesa ningún mensaje entrante.
3. Un bucle por canal que **nunca** termine por `Lagged`:
   - `Err(RecvError::Lagged(n))` → registrar y `continue` (se perdieron `n` eventos porque el consumidor fue lento).
   - `Err(RecvError::Closed)` → el socket terminó: salir del bucle y, si procede, reconectar.
4. Trabajo pesado (descargas, IA, base de datos) fuera del bucle, con `tokio::spawn`.
5. Persistir siempre `CredsUpdate`.

Una función reutilizable que cumple lo anterior para cualquiera de los dos canales:

```rust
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
```

Y su uso con todas las variantes de ambos eventos:

```rust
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
```

---

## 10. Enviar mensajes

Todos los envíos pasan por `MessagesSocket::send_message(jid, contenido, opciones)`, que devuelve `Result<WaMessage, MessagesSendError>`. Los destinos son JID: `…@s.whatsapp.net` (usuario), `…@g.us` (grupo), `…@lid` (usuario con LID), `status@broadcast` (estados, ver [10.9](#109-estados-historias)) y `…@newsletter` (canales, en claro).

### 10.1 Variantes de `AnyMessageContent`

| Variante | Qué envía | Subsección |
| :--- | :--- | :--- |
| `Text(String)` | Texto (como `extendedTextMessage`; admite citas, menciones, fondo y fuente). | [10.2](#102-texto-con-opciones) |
| `Contacts { display_name, contacts: Vec<ContactInput> }` | Un contacto (`contactMessage`) o varios (`contactsArrayMessage`). Error `EmptyContacts` si la lista está vacía. | [10.3](#103-ubicación-contactos-reacciones) |
| `Location(LocationInput)` | Ubicación (`degrees_latitude`, `degrees_longitude`, `name`, `address`). | [10.3](#103-ubicación-contactos-reacciones) |
| `React(ReactionInput)` | Reacción a un mensaje (`key`, `text`, `sender_timestamp_ms`); `text` vacío quita la reacción. | [10.3](#103-ubicación-contactos-reacciones) |
| `Delete(WaMessageKey)` | Revocar ("borrar para todos") un mensaje. | [10.4](#104-editar-y-borrar) |
| `Forward { message: Box<WaMessage>, force: bool }` | Reenvía un mensaje (aumenta su contador de reenvíos). | [10.5](#105-encuestas-fijados-reenvíos-e-invitaciones) |
| `DisappearingMessagesInChat(Option<u32>)` | Activa (segundos) o desactiva (`None`) los mensajes temporales del chat. | [10.6](#106-mensajes-temporales-y-número-de-teléfono) |
| `GroupInvite(GroupInviteInput)` | Tarjeta de invitación a un grupo. | [10.5](#105-encuestas-fijados-reenvíos-e-invitaciones) |
| `Pin(PinInput)` | Fija o desfija un mensaje (`pin_type` 1 = fijar, 2 = desfijar). | [10.5](#105-encuestas-fijados-reenvíos-e-invitaciones) |
| `Poll(PollInput)` | Encuesta. Error `InvalidPollSelectableCount` si `selectable_count` supera las opciones. | [10.5](#105-encuestas-fijados-reenvíos-e-invitaciones) |
| `SharePhoneNumber` | Comparte tu número de teléfono con el chat. | [10.6](#106-mensajes-temporales-y-número-de-teléfono) |
| `RequestPhoneNumber` | Solicita el número de teléfono del otro usuario. | [10.6](#106-mensajes-temporales-y-número-de-teléfono) |
| `ChatTheme(ChatThemeInput)` | Tema o fondo del chat construido con `ChatThemeInput`. | [10.7](#107-temas-y-fondos-de-chat) |
| `RawChatTheme(ChatThemeSetting)` | Igual con el proto `ChatThemeSetting` ya construido. | [10.7](#107-temas-y-fondos-de-chat) |
| `Raw(Message)` | Cualquier `proto::Message` ya construido: multimedia, interactivos, AI Rich… | [10.8](#108-multimedia-imagen-vídeo-audio-documento-sticker), [10.10](#1010-mensajes-interactivos-experimental) |

### 10.2 Texto con opciones

```rust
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
```

`MessageGenerationOptions` (implementa `Default`; todos los campos son opcionales):

| Campo | Tipo | Efecto |
| :--- | :--- | :--- |
| `user_jid` | `Option<String>` | JID del remitente. `send_message` lo sustituye por el tuyo, así que no hace falta rellenarlo (sí al llamar a `generate_wa_message` directamente). |
| `message_id` | `Option<String>` | Id propio del mensaje. Por defecto se genera uno (`generate_message_id_v2`). |
| `timestamp` | `Option<u64>` | Marca de tiempo en segundos Unix. Por defecto, ahora. |
| `quoted` | `Option<Box<WaMessage>>` | Mensaje al que se responde (cita). Se ignora en canales. |
| `ephemeral_expiration` | `Option<u32>` | Segundos de caducidad (`Some(n)` con `n > 0`). No se aplica a mensajes de protocolo ni a canales. |
| `mentions` | `Vec<String>` | JIDs mencionados (`mentioned_jid`). El texto debe incluir `@número`. |
| `view_once` | `bool` | Envuelve el mensaje como "ver una vez". |
| `edit` | `Option<WaMessageKey>` | Convierte el envío en una edición del mensaje con esa clave. |
| `context_info` | `Option<ContextInfo>` | Mezcla campos de `ContextInfo` (`mentioned_jid`, `stanza_id`, `participant`, `remote_jid`, `quoted_message`, `expiration`, `forwarding_score`, `is_forwarded`). |
| `background_color` | `Option<String>` | Fondo del texto (`"#RRGGBB"`). Solo con `AnyMessageContent::Text`. |
| `font` | `Option<i32>` | Índice de fuente del texto. Solo con `AnyMessageContent::Text`. |

```rust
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
```

### 10.3 Ubicación, contactos, reacciones

```rust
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
```

### 10.4 Editar y borrar

```rust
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
```

### 10.5 Encuestas, fijados, reenvíos e invitaciones

```rust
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
```

Para votar encuestas, descifrar votos y reacciones cifradas consulta la [sección 16](#16-encuestas-reacciones-cifradas-y-mensajes-secretos).

### 10.6 Mensajes temporales y número de teléfono

```rust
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
```

### 10.7 Temas y fondos de chat

Funciona en chats individuales y en grupos (incluidos los efímeros). Los temas predefinidos están en `utils::chat_themes`: `DEFAULT`, `LIGHT_BLUE`, `EMERALD`, `MINT`, `TEAL`, `PLUM`, `LAVENDER`, `PINK`, `SALMON`, `TERRACOTTA`, `CANARY`, `OLIVE`, `OCEAN`, `ORANGE`, `RED` y `DARK_GRAY`. Hay equivalentes para grupos (`set_group_theme`, `set_group_theme_color`, `set_group_wallpaper`, `clear_group_theme`).

```rust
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
```

Un fondo propio se cifra con la clave HKDF `"WhatsApp Chat Wallpaper Keys"` y se sube a `/mms/chat-wallpaper-image`. Los cambios de tema entrantes se decodifican como `ProcessMessageEvent::ChatThemeUpdate { chat_id, setting, sender, sender_alt, message_timestamp }` con `process_message`.

### 10.8 Multimedia (imagen, vídeo, audio, documento, sticker)

`AnyMessageContent` no tiene variantes de multimedia: se sube el archivo cifrado y se envía el `proto::Message` correspondiente como `AnyMessageContent::Raw`. Primero un ayudante que cifra y sube (`encrypted_stream` + `upload_media_to_server`; necesita el crate `base64` en tu proyecto):

```rust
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
```

Imagen con pie de foto:

```rust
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
```

Vídeo, nota de voz, documento y sticker siguen el mismo patrón, cambiando el mensaje proto y el `MediaType`:

| Contenido | Campo de `Message` | `MediaType` de subida | Campos específicos habituales |
| :--- | :--- | :--- | :--- |
| Imagen | `image_message` (`ImageMessage`) | `Image` | `caption`, `mimetype`, `jpeg_thumbnail`, `width`, `height` |
| Vídeo / GIF | `video_message` (`VideoMessage`) | `Video` | `caption`, `seconds`, `gif_playback`, `jpeg_thumbnail` |
| Audio / nota de voz | `audio_message` (`AudioMessage`) | `Audio` | `ptt: Some(true)` para nota de voz, `seconds`, `waveform` |
| Documento | `document_message` (`DocumentMessage`) | `Document` | `file_name`, `title`, `page_count`, `caption` |
| Sticker | `sticker_message` (`StickerMessage`) | `Sticker` | `is_animated`, `width`, `height` |

```rust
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
```

Notas:

- La subida selecciona el host con `refresh_media_conn` y reintenta en los hosts de respaldo; el nodo de envío añade el atributo `mediatype` automáticamente.
- Estas recetas no generan miniaturas (`jpeg_thumbnail`). Para vídeos existe `extract_video_thumb` (requiere `ffmpeg`). Verifica en un teléfono real cómo se muestra el resultado.
- Más detalles de subida, descarga, reintento de multimedia y miniaturas en la [sección 21](#21-multimedia).

### 10.9 Estados (historias)

```rust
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
```

### 10.10 Mensajes interactivos (experimental)

Botones nativos, webview y carrusel (`utils::experiments`). Son mensajes que WhatsApp renderiza solo en algunos clientes y que se verificaron con pruebas unitarias de la forma de los nodos, no contra un teléfono real: úsalos como experimento. Los tipos de botón (`NativeButtonInput`) son `QuickReply`, `CtaUrl`, `CtaCopy`, `CtaCall`, `WebView`, `SingleSelect`, `Flow` y `Custom`.

```rust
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
```

También existen `build_interactive_message`, `build_webview_message` y `build_carousel_message` para obtener el `Message` sin enviarlo.

### 10.11 `relay_message` y `MessageRelayOptions` (uso avanzado)

`send_message` genera el mensaje (`generate_wa_message`) y llama a `relay_message(jid, &Message, MessageRelayOptions)`, que cifra y envía. Llámalo directamente cuando necesites controlar el reenvío o enviar un `Message` propio. Devuelve el id del mensaje.

| Campo de `MessageRelayOptions` | Tipo | Efecto |
| :--- | :--- | :--- |
| `message_id` | `Option<String>` | Id del mensaje (por defecto se genera). |
| `participant` | `Option<RetryParticipant { jid, count }>` | Reenvía solo a un dispositivo (respuesta a un recibo de reintento). |
| `additional_attributes` | `BinaryNodeAttributes` | Atributos extra del nodo `<message>`. |
| `additional_nodes` | `Vec<BinaryNode>` | Nodos hijos extra (por ejemplo `<meta polltype="creation"/>`). |
| `use_user_devices_cache` | `Option<bool>` | `Some(false)` ignora la caché de dispositivos y consulta USync. Por defecto usa la caché. |
| `status_jid_list` | `Vec<String>` | Audiencia de un estado (`status@broadcast`). |
| `group_participants` | `Option<Vec<String>>` | Lista de participantes conocida: evita consultar los metadatos del grupo. |
| `group_addressing_mode` | `Option<String>` | `"lid"` (por defecto) o `"pn"`. |
| `group_ephemeral_duration` | `Option<u32>` | Duración efímera del grupo (se añade como atributo `expiration`). |

```rust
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
```

Errores de envío (`MessagesSendError`): `Socket`, `Signal`, `SignalUtils`, `AuthState`, `MessageGeneration`, `Media`, `NotAuthenticated` (aún no hay JID propio: espera a `ConnectionState::Open`), `InvalidJid`, `MissingReceiptIds`, `MissingMediaConn`, `AllEncryptionsFailed` y `Json`.

---

## 11. Recibir y procesar mensajes

Los mensajes llegan como `RecvEvent::MessageUpsert { message: WaMessage, is_offline }` (ver [9.2](#92-recvevent)). Requiere `spawn_node_dispatcher` activo.

### 11.1 Estructura del mensaje recibido

`WaMessage` tiene, entre otros, los campos `key: WaMessageKey`, `message: Option<Message>` (contenido proto), `message_timestamp: Option<u64>` (segundos), `push_name: Option<String>` (nombre del remitente), `status`, `participant`, `message_stub_type` / `message_stub_parameters` (mensajes de sistema), `user_receipt`, `reactions` y `poll_updates`.

`WaMessageKey` contiene `remote_jid` (chat), `from_me`, `id`, `participant` (autor en grupos), las formas alternativas `remote_jid_alt` y `participant_alt` (PN ↔ LID), `addressing_mode`, `server_id` y otros.

```rust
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
```

### 11.2 Extraer el texto

```rust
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
```

`normalize_message_content` desenvuelve los contenedores (mensajes efímeros, "ver una vez", ediciones, `botForwardedMessage`, documentos con pie). `extract_rich_text` convierte las tarjetas AI Rich recibidas en texto legible.

### 11.3 Detectar el tipo

```rust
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
```

`get_content_type` devuelve, entre otros: `conversation`, `extendedTextMessage`, `imageMessage`, `videoMessage`, `audioMessage`, `documentMessage`, `stickerMessage`, `locationMessage`, `contactMessage`, `contactsArrayMessage`, `reactionMessage`, `pollCreationMessage` (también `pollCreationMessageV2` y `pollCreationMessageV3`), `protocolMessage`, `pinInChatMessage`, `groupInviteMessage`, `interactiveMessage`, `buttonsMessage`, `listMessage`, `richResponseMessage`, `eventMessage` y `albumMessage`.

### 11.4 Descargar multimedia

```rust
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
```

`download_content_from_message` descarga, verifica el MAC y descifra. `MediaDownloadOptions` permite elegir `host`, cabeceras, rango de bytes (`start_byte`, `end_byte`) y `timeout_ms`. Para multimedia que ya no está disponible, consulta el reintento de multimedia en la [sección 21](#21-multimedia).

### 11.5 Marcar como leído

```rust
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
```

### 11.6 Recibos y estados de entrega

```rust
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
```

La librería confirma por su cuenta los mensajes recibidos (ACK y recibo de entrega). Los recibos de lectura al remitente **no** se envían solos: usa `mark_read` o `read_messages`. Con `MessagesRecvSocket::set_send_active_receipts(false)` (valor por defecto) los recibos de entrega se envían como `inactive`; con `true`, como entrega normal.

### 11.7 Votos de encuestas

Los votos llegan cifrados dentro de un `pollUpdateMessage`. Para descifrarlos necesitas la encuesta original (su `messageSecret`):

```rust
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
```

Detalles de encuestas (votar, agregar votos, reacciones cifradas) en la [sección 16](#16-encuestas-reacciones-cifradas-y-mensajes-secretos).

### 11.8 Mensajes que no se pudieron descifrar

Si un mensaje no se puede descifrar, la librería pide al remitente que lo reenvíe (`send_retry_request`). Mientras tanto puede llegar un `WaMessage` con `message_stub_type` de cifrado y sin contenido; si el reintento tiene éxito, normalmente llega después un `MessageUpsert` con el contenido. Ver [Solución de problemas](#26-solución-de-problemas) para `Bad MAC` y "Esperando el mensaje".

---

## 12. Mensajes AI Rich

Los mensajes **AI Rich** son tarjetas (`richResponseMessage`) con texto Markdown, código resaltado, tablas, imágenes, mapas, LaTeX, reels o HTML, como las respuestas de Meta AI. Se construyen con `AiRichBuilder` (encadenable) y se envían en chats privados (`@s.whatsapp.net` / `@lid`) y en grupos (`@g.us`).

Cómo se envían: el `AiRichResponseMessage` va dentro de `bot_forwarded_message` (campo 104 de `FutureProofMessage`) junto a un `MessageContextInfo` (`device_list_metadata_version = 2`, `message_secret`, `bot_message_secret` y `bot_metadata` con `invoker_jid` y `bot_response_id`), sin inyectar el nodo de stanza `<bot biz_bot="1"/>`, que provocaba rechazos `479` (`smax-invalid`). `MessageGenerationOptions` (`quoted`, `mentions`, `ephemeral_expiration`) se aplica a la tarjeta interna.

El builder genera siempre `submessages` que reflejan el contenido, además del JSON `unified_response`, de modo que los clientes que ignoran el JSON unificado igualmente renderizan el mensaje. Las secciones HTML producen un submensaje de texto con las etiquetas eliminadas (salvo que uses `add_fallback_text`). El tipo de mensaje es siempre `AI_RICH_RESPONSE_TYPE_STANDARD`.

### 12.1 Referencia de `AiRichBuilder`

`AiRichBuilder::new()` crea el builder; todos los métodos consumen `self` y devuelven `Self` salvo que se indique.

**Metadatos y comportamiento**

| Método | Firma | Descripción |
| :--- | :--- | :--- |
| `new` | `fn new() -> Self` | Builder vacío (también `Default`). |
| `title` | `fn title(self, title: impl Into<String>) -> Self` | Título de la tarjeta. |
| `footer` | `fn footer(self, footer: impl Into<String>) -> Self` | Pie de la tarjeta. |
| `disclaimer` | `fn disclaimer(self, disclaimer: impl Into<String>) -> Self` | Aviso (por defecto vacío). |
| `bot_jid` | `fn bot_jid(self, bot_jid: impl Into<String>) -> Self` | JID del bot de los metadatos (por defecto `DEFAULT_AI_BOT_JID` = `13135550002@s.whatsapp.net`). |
| `persona_id` | `fn persona_id(self, persona_id: impl Into<String>) -> Self` | Identificador de persona del bot. |
| `response_id` | `fn response_id(self, response_id: impl Into<String>) -> Self` | Id de respuesta fijo (por defecto, un UUID v4 aleatorio). |
| `wrap_bot_forwarded` | `fn wrap_bot_forwarded(self, wrap: bool) -> Self` | Envuelve en `botForwardedMessage` (por defecto `true`). |
| `unified_primitives` | `fn unified_primitives(self, enabled: bool) -> Self` | Emite código/tablas como primitivas GenAI en `unified_response` además de los submensajes (por defecto `true`; con `false` van como Markdown). |
| `forwarded_context` | `fn forwarded_context(self, enabled: bool) -> Self` | **Opcional, desactivado por defecto.** Adjunta `forwardedAiBotMessageInfo` (`forwardOrigin = META_AI`, puntuación 1): los clientes pueden etiquetar la tarjeta como "reenviada desde Meta AI", es decir, atribuir a Meta el contenido de tu bot. Actívalo solo si lo necesitas. |
| `forwarded_bot_jid` | `fn forwarded_bot_jid(self, jid: impl Into<String>) -> Self` | JID usado en el contexto reenviado (por defecto `DEFAULT_AI_FORWARDED_BOT_JID` = `867051314767696@bot`). |
| `add_fallback_text` | `fn add_fallback_text(self, text: impl Into<String>) -> Self` | Submensaje de texto plano explícito. Si hay al menos uno, no se genera el texto de respaldo automático de las secciones HTML. |

**Bloques de contenido**

| Método | Firma | Descripción |
| :--- | :--- | :--- |
| `add_text` | `fn add_text(self, text: impl Into<String>) -> Self` | Bloque de texto Markdown. |
| `add_markdown_section` | `fn add_markdown_section(self, text: impl Into<String>) -> Self` | Igual que `add_text`. |
| `add_code` | `fn add_code(self, language: impl Into<String>, code: impl Into<String>) -> Self` | Bloque de código con resaltado simple de palabras clave, cadenas, números y comentarios. |
| `add_table` | `fn add_table(self, title: Option<String>, headers: Vec<String>, rows: Vec<Vec<String>>) -> Self` | Tabla; `headers` puede estar vacío (sin fila de encabezado). |
| `add_inline_image` | `fn add_inline_image(self, url: impl Into<String>, text: impl Into<String>) -> Self` | Imagen centrada (la URL sirve de vista previa y alta resolución). |
| `add_inline_image_with_link` | `fn add_inline_image_with_link(self, url: impl Into<String>, text: impl Into<String>, tap_link_url: Option<impl Into<String>>) -> Self` | Imagen con enlace al tocarla. |
| `add_grid_image` | `fn add_grid_image(self, urls: Vec<String>) -> Self` | Cuadrícula de imágenes. |
| `add_latex` | `fn add_latex(self, text: impl Into<String>, expressions: Vec<String>) -> Self` | Bloque LaTeX: `text` es el texto legible y `expressions` las fórmulas. |
| `add_map` | `fn add_map(self, lat: f64, lon: f64, pins: Vec<AiRichMapPin>) -> Self` | Mapa centrado en (`lat`, `lon`) con marcadores numerados. |
| `add_reels` | `fn add_reels(self, reels: Vec<AiRichReel>, carousel: bool) -> Self` | Vídeos/reels; `carousel = true` los muestra como carrusel horizontal. |
| `add_html_section` | `fn add_html_section(self, html: impl Into<String>, trusted_sources: Vec<String>) -> Self` | Tarjeta HTML (con texto plano de respaldo automático). |
| `add_native_html_section` | `fn add_native_html_section(self, html: impl Into<String>, url: impl Into<String>, trusted_sources: Vec<String>) -> Self` | Vista HTML nativa con URL. |
| `add_progress_section` | `fn add_progress_section(self, title: impl Into<String>, in_progress: bool) -> Self` | Indicador de progreso del bot. |
| `add_embedded_screen_html` | `fn add_embedded_screen_html(self, screen_title: impl Into<String>, tab_header: impl Into<String>, html: impl Into<String>, url: impl Into<String>, trusted_sources: Vec<String>) -> Self` | Pantalla HTML incrustada con pestaña. |
| `add_raw_section` | `fn add_raw_section(self, section: serde_json::Value) -> Self` | Sección JSON sin procesar para `unified_response`. |

**Salida e inspección** (toman `&self`)

| Método | Firma | Descripción |
| :--- | :--- | :--- |
| `build_message` | `fn build_message(&self) -> Message` | Construye el `proto::Message` completo (úsalo con `AnyMessageContent::Raw`). |
| `build_submessages` | `fn build_submessages(&self) -> Vec<AiRichResponseSubMessage>` | Submensajes que se enviarán (texto de respaldo explícito primero, luego uno por bloque). |
| `build_payload_value` | `fn build_payload_value(&self) -> serde_json::Value` | JSON `GenAIUnifiedResponse` con un id de respuesta resuelto. |
| `build_payload_value_with_id` | `fn build_payload_value_with_id(&self, response_id: &str) -> serde_json::Value` | Igual con id explícito. |
| `to_plain_text` | `fn to_plain_text(&self) -> String` | Texto plano (título, cuerpo, pie) para clientes sin soporte rich. |

Tipos auxiliares: `AiRichMapPin { latitude: f64, longitude: f64, title: String, body: String }` y `AiRichReel { title, profile_icon_url, thumbnail_url, video_url }` (todos `String`); ambos implementan `Default`.

### 12.2 Texto, código y tabla

```rust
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
```

### 12.3 HTML con respaldo en texto

```rust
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
```

### 12.4 Imágenes, mapa, LaTeX y reels

```rust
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
```

### 12.5 Funciones de envío

| Función (`MessagesSocket`) | Descripción |
| :--- | :--- |
| `send_ai_rich(jid, &builder, options)` | Envía la tarjeta rich. |
| `send_ai_rich_or_text(jid, &builder, rich_supported, options)` | Rich si `rich_supported`; si no, texto plano (`to_plain_text`). |
| `send_ai_rich_as_text(jid, &builder, options)` | Siempre texto plano. |
| `send_ai_rich_with_text_fallback(jid, &builder, options)` | Intenta rich y, si el envío falla, reintenta como texto plano. |
| `send_ai_rich_html(jid, title, footer, html, options)` | Atajo: tarjeta con una sección HTML. |
| `send_ai_rich_native_html(jid, title, footer, html, url, trusted_sources, options)` | Atajo: tarjeta con una sección HTML nativa. |
| `send_rich_response(jid, &RichResponseInput, options)` | API simplificada por bloques (`RichBlock::Text`, `Code`, `Table`, `Latex`). |

Además, `utils::build_rich_response_message(&RichResponseInput) -> Message` construye el mensaje sin enviarlo (delega en `AiRichBuilder`).

```rust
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
```

### 12.6 Opciones avanzadas y recepción

```rust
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
```

```rust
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
```

### 12.7 Limitaciones

- El formato de las tarjetas AI Rich **no está documentado** por WhatsApp: se ha obtenido por observación del tráfico y puede cambiar o dejar de funcionar sin aviso.
- Se verificó con pruebas unitarias (forma de los nodos y mensajes), **no en todos los clientes**; cada versión de WhatsApp (Android, iOS, Web, escritorio) puede renderizarlo distinto o mostrar solo el texto de respaldo.
- Para clientes sin soporte usa `send_ai_rich_with_text_fallback` o `send_ai_rich_or_text`.
- No actives `forwarded_context` salvo que sepas lo que haces: atribuye el contenido a Meta AI.
- Un envío rechazado con `479` (`smax-invalid`) llega como `RecvEvent::BadAck`.

---

## 13. Grupos y comunidades

Todas las operaciones de grupos y comunidades son métodos de `WaSocket` (módulos `src/Socket/groups.rs` y `src/Socket/communities.rs`). Si trabajas con un `MessagesSocket`, el `WaSocket` está en su campo público `socket`: `messages.socket.group_create(...)`.

Los JIDs de grupo terminan en `@g.us`; los de participantes, en `@s.whatsapp.net` (número de teléfono) o `@lid`. Los métodos que modifican participantes devuelven un resultado por participante (`ParticipantUpdateResult { status, jid, content }`): `status` es `"200"` si el servidor no devolvió error; en otro caso contiene el código de error de ese participante.

### 13.1 Grupos

| Método (`WaSocket`) | Qué hace | Parámetros clave |
| :--- | :--- | :--- |
| `group_create(subject, participants)` | Crea un grupo y devuelve su `GroupMetadata`. | `subject: &str`, `participants: &[String]` |
| `group_metadata(jid)` | Obtiene el metadato completo (asunto, descripción, participantes, ajustes). | `jid: &str` |
| `group_fetch_all_participating()` | Todos los grupos en los que participas, indexados por JID. | — |
| `group_leave(id)` | Sale del grupo. | `id: &str` |
| `group_update_subject(jid, subject)` | Cambia el nombre del grupo. | |
| `group_update_description(jid, description)` | Cambia o borra la descripción (`None` la elimina). | `description: Option<&str>` |
| `group_participants_update(jid, participants, action)` | Añade, quita, promueve o degrada participantes. | `action: ParticipantAction` (`Add`, `Remove`, `Promote`, `Demote`) |
| `group_setting_update(jid, setting)` | Restringe quién escribe o quién edita la información. | `setting: GroupSetting` (`Announcement`, `NotAnnouncement`, `Locked`, `Unlocked`) |
| `group_member_add_mode(jid, mode)` | Quién puede añadir miembros. | `mode: MemberAddMode` (`AdminAdd`, `AllMemberAdd`) |
| `group_join_approval_mode(jid, mode)` | Activa o desactiva la aprobación de solicitudes de ingreso. | `mode: JoinApprovalMode` (`On`, `Off`) |
| `group_toggle_ephemeral(jid, ephemeral_expiration)` | Mensajes temporales; `0` los desactiva. | segundos, p. ej. `WA_DEFAULT_EPHEMERAL` (7 días) |
| `group_invite_code(jid)` | Código del enlace de invitación (`https://chat.whatsapp.com/<código>`). | |
| `group_revoke_invite(jid)` | Invalida el enlace actual y devuelve el nuevo código. | |
| `group_accept_invite(code)` | Une la cuenta a un grupo con un código; devuelve el JID del grupo. | |
| `group_get_invite_info(code)` | Metadato de un grupo a partir de su código, sin unirse. | |
| `group_accept_invite_v4(admin_jid, invite_message)` | Acepta una invitación recibida como mensaje (`GroupInviteMessage`). | |
| `group_revoke_invite_v4(group_jid, invited_jid)` | Revoca una invitación v4 enviada a un usuario. | devuelve `bool` |
| `group_request_participants_list(jid)` | Solicitudes de ingreso pendientes (atributos del nodo, incluye `jid`). | |
| `group_request_participants_update(jid, participants, action)` | Aprueba o rechaza solicitudes. | `action: GroupRequestAction` (`Approve`, `Reject`) |

`GroupMetadata` incluye, entre otros: `id`, `subject`, `owner`, `desc`, `size`, `creation`, `participants: Vec<GroupParticipant>`, `addressing_mode` (`Pn` o `Lid`), `announce`, `restrict`, `join_approval_mode`, `member_add_mode`, `is_community`, `linked_parent` y `ephemeral_duration`. Cada `GroupParticipant` tiene `id`, `phone_number`, `lid`, `username` y `admin` (`Some("admin")` o `Some("superadmin")`).

```rust
let miembros = vec!["573001234567@s.whatsapp.net".to_string()];
let grupo = messages
    .socket
    .group_create("Equipo de soporte", &miembros)
    .await?;
println!("grupo {} creado con {} miembros", grupo.id, grupo.size);

// Añadir a otra persona y promover a la primera como administradora
let nuevos = vec!["573009876543@s.whatsapp.net".to_string()];
let resultados = messages
    .socket
    .group_participants_update(&grupo.id, &nuevos, ParticipantAction::Add)
    .await?;
for r in &resultados {
    println!("{:?}: estado {}", r.jid, r.status);
}
messages
    .socket
    .group_participants_update(&grupo.id, &miembros, ParticipantAction::Promote)
    .await?;
```

```rust
let grupo_jid = "120363000000000000@g.us";
messages
    .socket
    .group_update_subject(grupo_jid, "Nuevo nombre")
    .await?;
messages
    .socket
    .group_update_description(grupo_jid, Some("Reglas del grupo"))
    .await?;
// Solo administradores pueden escribir y editar la información del grupo
messages
    .socket
    .group_setting_update(grupo_jid, GroupSetting::Announcement)
    .await?;
messages
    .socket
    .group_setting_update(grupo_jid, GroupSetting::Locked)
    .await?;
messages
    .socket
    .group_member_add_mode(grupo_jid, MemberAddMode::AdminAdd)
    .await?;
messages
    .socket
    .group_join_approval_mode(grupo_jid, JoinApprovalMode::On)
    .await?;
// Mensajes temporales de 7 días (0 los desactiva)
messages
    .socket
    .group_toggle_ephemeral(grupo_jid, WA_DEFAULT_EPHEMERAL)
    .await?;
```

#### Invitaciones y solicitudes de ingreso

```rust
let grupo_jid = "120363000000000000@g.us";
let Some(codigo) = messages.socket.group_invite_code(grupo_jid).await? else {
    return Ok(());
};
println!("https://chat.whatsapp.com/{codigo}");

// Enviar la invitación como mensaje de invitación a un grupo
messages
    .send_message(
        "573001234567@s.whatsapp.net",
        AnyMessageContent::GroupInvite(GroupInviteInput {
            jid: grupo_jid.to_string(),
            invite_code: codigo,
            invite_expiration: unix_timestamp_seconds() as i64 + 3 * 24 * 60 * 60,
            subject: "Equipo de soporte".to_string(),
            text: "Únete a nuestro grupo".to_string(),
            jpeg_thumbnail: None,
        }),
        MessageGenerationOptions::default(),
    )
    .await?;

// Aprobar todas las solicitudes pendientes
let pendientes = messages
    .socket
    .group_request_participants_list(grupo_jid)
    .await?;
let jids: Vec<String> = pendientes
    .iter()
    .filter_map(|attrs| attrs.get("jid").cloned())
    .collect();
messages
    .socket
    .group_request_participants_update(grupo_jid, &jids, GroupRequestAction::Approve)
    .await?;
```

```rust
// Vista previa de un grupo y unión con un código recibido
let info = messages
    .socket
    .group_get_invite_info("CODIGO_DE_INVITACION")
    .await?;
println!("{} ({} miembros)", info.subject, info.size);
let unido = messages
    .socket
    .group_accept_invite("CODIGO_DE_INVITACION")
    .await?;
println!("grupo al que se unió la cuenta: {unido:?}");
```

#### Cambios de grupo recibidos

Las notificaciones de grupo (`w:gp2`) no tienen una variante propia en `RecvEvent`: `MessagesRecvSocket` las convierte en un `RecvEvent::MessageUpsert` cuyo `WaMessage` lleva `message_stub_type` y `message_stub_parameters` (creación, altas, bajas, cambios de asunto, ajustes, etc.; ver `handle_group_notification_node`). Además, mientras el procesamiento automático esté activo (`set_process_messages`, por defecto sí), cada notificación con `message_stub_type` se pasa por `process_message` justo después del `MessageUpsert` y emite `RecvEvent::Processed(..)` con: `GroupParticipantsUpdate { id, author, participants, action }` (`action`: `"add"`, `"remove"`, `"promote"`, `"demote"`, `"modify"`), `GroupUpdate(GroupMetadataPatch)` (asunto, descripción, `announce`, `restrict`, enlace de invitación, modo de alta de miembros, aprobación de ingreso) y `GroupJoinRequest`, más un `ChatUpdate` cuando cambia el chat (nombre/descripción, solo lectura al entrar o salir tú). Otros stubs solo generan el `MessageUpsert`. Ver sección 17.1.

#### Caché de metadatos de grupo

Para enviar a un grupo hace falta su lista de participantes y su modo de direccionamiento. `MessagesSocket` la guarda en una caché compartida con el `WaSocket` (TTL por defecto `DEFAULT_GROUP_CACHE_TTL`, 5 minutos; consultas simultáneas deduplicadas), de modo que enviar no vuelve a pedir `w:g2` cada vez.

- Se **invalida sola** al recibir una notificación `w:gp2` que cambia participantes, ante un `BadAck` en un grupo y tras cualquier operación de escritura (`set`) hecha con los métodos de grupo y comunidad de esta sección.
- `group_metadata` y `group_create` la **rellenan** con el resultado, pero solo para grupos con direccionamiento LID; los demás se resuelven en el siguiente envío.
- Para forzarla a mano: `invalidate_group_cache(jid)` (existe en `WaSocket` y en `MessagesSocket`), `cache_group_metadata(jid, participants, addressing_mode, ephemeral)` para sembrarla y `set_group_cache_ttl(Duration)` para cambiar el TTL.

```rust
let grupo_jid = "120363000000000000@g.us";
// Ajustar el TTL de la caché a 2 minutos y descartar la entrada de un grupo
messages.set_group_cache_ttl(Duration::from_secs(120));
messages.invalidate_group_cache(grupo_jid);
```

### 13.2 Comunidades

Las comunidades son grupos "padre" que agrupan subgrupos. Los métodos `community_*` replican a los de grupos y devuelven `CommunitiesError`.

| Método (`WaSocket`) | Qué hace |
| :--- | :--- |
| `community_create(subject, body)` | Crea una comunidad con descripción (`body`); devuelve `Option<GroupMetadata>`. |
| `community_create_group(subject, participants, parent_community_jid)` | Crea un subgrupo dentro de una comunidad. |
| `community_metadata(jid)` | Metadato de una comunidad. |
| `community_fetch_all_participating()` | Comunidades en las que participas. |
| `community_fetch_linked_groups(jid)` | Subgrupos vinculados (`LinkedGroupsResponse { community_jid, is_community, linked_groups }`). |
| `community_link_group(group_jid, parent_community_jid)` | Vincula un grupo existente a una comunidad. |
| `community_unlink_group(group_jid, parent_community_jid)` | Desvincula un grupo. |
| `community_leave(id)` | Sale de la comunidad. |
| `community_update_subject(jid, subject)` / `community_update_description(jid, description)` | Nombre y descripción. |
| `community_participants_update(jid, participants, action)` | Altas, bajas y cambios de rol (`ParticipantAction`). |
| `community_request_participants_list(jid)` / `community_request_participants_update(jid, participants, action)` | Solicitudes de ingreso. |
| `community_invite_code(jid)`, `community_revoke_invite(jid)`, `community_accept_invite(code)`, `community_get_invite_info(code)` | Enlaces de invitación. |
| `community_revoke_invite_v4(community_jid, invited_jid)`, `community_accept_invite_v4(admin_jid, invite_message)` | Invitaciones recibidas como mensaje. |
| `community_toggle_ephemeral(jid, ephemeral_expiration)` | Mensajes temporales. |
| `community_setting_update(jid, setting)` | `GroupSetting`. |
| `community_member_add_mode(jid, mode)` / `community_join_approval_mode(jid, mode)` | `MemberAddMode` / `JoinApprovalMode`. |

```rust
let miembros = vec!["573001234567@s.whatsapp.net".to_string()];
let creada = messages
    .socket
    .community_create("Mi comunidad", "Descripción de la comunidad")
    .await?;
if let Some(comunidad) = creada {
    let subgrupo = messages
        .socket
        .community_create_group("Anuncios", &miembros, &comunidad.id)
        .await?;
    println!("subgrupo creado: {:?}", subgrupo.map(|g| g.id));

    let vinculados = messages
        .socket
        .community_fetch_linked_groups(&comunidad.id)
        .await?;
    for g in &vinculados.linked_groups {
        println!("{:?}: {}", g.id, g.subject);
    }
}
```

---

## 14. Chats y app state

Archivar, fijar, silenciar, destacar, etiquetar o borrar chats se sincroniza entre dispositivos mediante **app state** (parches `Syncd` cifrados con LTHash). Estas operaciones son métodos de `MessagesSocket` (`src/Socket/app_state.rs`) y devuelven `AppStateError`.

### 14.1 Funciones de alto nivel

| Método (`MessagesSocket`) | Qué hace | Parámetros clave |
| :--- | :--- | :--- |
| `archive_chat(jid, archive, last_messages)` | Archiva o desarchiva un chat. | `last_messages: LastMessageList` |
| `pin_chat(jid, pin)` | Fija o desfija. | |
| `mute_chat(jid, until_ms)` | Silencia hasta un instante absoluto en ms Unix; `None` quita el silencio. | `until_ms: Option<i64>` |
| `mute_chat_for(jid, duration_ms)` | Silencia durante una duración desde ahora. | `duration_ms: i64` |
| `mute_chat_forever(jid)` | Silencia sin fecha de fin. | |
| `star_messages(jid, messages, star)` | Destaca o quita la estrella a mensajes. | `Vec<StarMessageTarget { id, from_me }>` |
| `mark_chat_as_read(jid, read, last_messages)` | Marca el chat completo como leído o no leído (app state). | `Vec<SyncActionMessage>` |
| `delete_message_for_me(jid, key, timestamp, delete_media)` | "Eliminar para mí" de un mensaje. | `key: WaMessageKey` |
| `clear_chat(jid, last_messages)` | Vacía el chat. | |
| `delete_chat(jid, last_messages)` | Elimina el chat. | |
| `label_chat(jid, label_id, labeled)` | Asigna o quita una etiqueta a un chat. | |
| `label_message(jid, message_id, label_id, labeled)` | Asigna o quita una etiqueta a un mensaje. | |
| `chat_modify(jid, modification)` | Cualquier `ChatModification` (incluye `AddLabel`, `QuickReply`, `PushNameSetting`, `DisableLinkPreviews`, `Contact`). | |

`mark_chat_as_read` no envía recibos de lectura a nadie: solo cambia el estado "leído / no leído" del chat. Para confirmar la lectura de mensajes concretos usa `mark_read` / `read_messages` (sección 11).

`LastMessageList` indica el rango de mensajes al que se refiere la acción: `LastMessageList::Messages(Vec<SyncActionMessage>)` (cada uno con `key` y `timestamp` distinto de cero; en grupos, un mensaje ajeno debe llevar `participant`) o `LastMessageList::Range(SyncActionMessageRange)`.

```rust
let chat = "573001234567@s.whatsapp.net";
// `msg` es el último mensaje recibido en el chat
let ultimo = LastMessageList::Messages(vec![SyncActionMessage {
    key: Some(msg.key.to_proto()),
    timestamp: Some(msg.message_timestamp.unwrap_or(0) as i64),
}]);

messages.archive_chat(chat, true, ultimo.clone()).await?;
messages.pin_chat(chat, true).await?;
messages.mute_chat_for(chat, 8 * 60 * 60 * 1000).await?; // 8 horas
messages.mute_chat_forever(chat).await?;
messages.mute_chat(chat, None).await?; // quitar el silencio
messages
    .star_messages(
        chat,
        vec![StarMessageTarget {
            id: msg.key.id.clone().unwrap_or_default(),
            from_me: msg.key.from_me.unwrap_or(false),
        }],
        true,
    )
    .await?;
```

```rust
let chat = "573001234567@s.whatsapp.net";
// Crear una etiqueta y asignarla al chat y a un mensaje
messages
    .chat_modify(
        chat,
        ChatModification::AddLabel(LabelActionBody {
            id: "1".to_string(),
            name: "Clientes".to_string(),
            color: 3,
            predefined_id: None,
            deleted: false,
        }),
    )
    .await?;
messages.label_chat(chat, "1", true).await?;
messages
    .label_message(chat, msg.key.id.as_deref().unwrap_or_default(), "1", true)
    .await?;

// Borrar un mensaje solo para mí y vaciar el chat
messages
    .delete_message_for_me(
        chat,
        msg.key.clone(),
        msg.message_timestamp.unwrap_or(0) as i64,
        false,
    )
    .await?;
let ultimo = LastMessageList::Messages(vec![SyncActionMessage {
    key: Some(msg.key.to_proto()),
    timestamp: Some(msg.message_timestamp.unwrap_or(0) as i64),
}]);
messages.clear_chat(chat, ultimo).await?;
```

### 14.2 Funciones de bajo nivel

| Elemento | Qué hace |
| :--- | :--- |
| `send_app_state_patch(patch: WaPatchCreate)` | Codifica, sube y guarda un parche. Si no hay estado local de esa colección hace antes una sincronización inicial, y ante un conflicto `409` resincroniza y reintenta una vez. |
| `fetch_app_state(names, full_sync)` | Descarga parches (o un snapshot con `full_sync = true`), los aplica, guarda versión y hash y devuelve las mutaciones por colección (`AppStateMutations`). `names` vacío = las 5 colecciones (`WaPatchName::ALL`). |
| `resync_app_state(full_sync)` | Sincroniza todas las colecciones y convierte las mutaciones en `Vec<SyncActionEvent>` (contactos, silencio, archivado, fijado, etiquetas, ajustes…). |
| `get_app_state_version(name)` / `set_app_state_version(name, state)` | Lee o escribe la versión y el hash local de una colección. |
| `build_archive_patch`, `build_pin_patch`, `build_mute_patch`, `build_star_patch`, `build_mark_chat_as_read_patch`, `build_delete_for_me_patch`, `build_clear_chat_patch`, `build_delete_chat_patch`, `build_label_chat_patch`, `build_label_message_patch`, `build_label_edit_patch` | Funciones libres que construyen el `WaPatchCreate` sin enviarlo. |

Las operaciones de app state se serializan con un cerrojo global para que versión y hash no compitan entre sí.

**`resync_app_state` no se ejecuta automáticamente.** Llámalo cuando necesites el estado de chats y contactos del teléfono (por ejemplo, tras la primera conexión, o tras un `AppStateError::MissingKey`):

```rust
// Sincronización completa: ignora el estado local y pide un snapshot
let eventos = messages.resync_app_state(true).await?;
for evento in eventos {
    match evento {
        SyncActionEvent::ContactsUpsert(contactos) => {
            println!("{} contactos sincronizados", contactos.len());
        }
        SyncActionEvent::ChatPinUpdate { id, pinned } => println!("{id} fijado: {pinned:?}"),
        SyncActionEvent::ChatArchiveUpdate { id, archived, .. } => {
            println!("{id} archivado: {archived}");
        }
        _ => {}
    }
}

// Solo una colección, sin snapshot (solo mutaciones nuevas)
let mutaciones = messages
    .fetch_app_state(&[WaPatchName::RegularHigh], false)
    .await?;
println!("colecciones recibidas: {}", mutaciones.len());
```

#### Clave de app state (requisito para enviar parches)

Para **enviar** un parche hace falta que `AuthenticationCreds::my_app_state_key_id` tenga valor; si no, `send_app_state_patch` (y todas las funciones de la tabla 14.1) devuelven `AppStateError::NoSyncKey`.

Desde esta versión **las claves llegan solas**: poco después de vincular, el teléfono envía un mensaje de protocolo `AppStateSyncKeyShare`. `MessagesRecvSocket` lo procesa automáticamente (sección 17.1): guarda las claves en el almacén, actualiza `my_app_state_key_id` en las credenciales del `WaSocket` mediante `WaSocket::update_creds`, emite `SocketEvent::CredsUpdate` con las credenciales nuevas y publica `RecvEvent::Processed(ProcessMessageEvent::CredsAppStateKeyUpdate(key_id))`. Tienes que **persistir las credenciales en cada `CredsUpdate`** (como ya haces tras vincular); a partir de ahí las funciones de app state (archivar, fijar, silenciar, destacar, etiquetas…) funcionan. Si tienes `set_process_messages(false)`, nada de esto ocurre y recibirás `NoSyncKey` hasta que proceses tú el mensaje (sección 17.1, ruta manual). `resync_app_state` sigue siendo manual.

```rust
// Las claves de app state llegan solas tras vincular; persiste las credenciales
// cada vez que cambien (aquí `my_app_state_key_id` pasa a tener valor).
let mut eventos = messages.socket.subscribe();
while let Ok(evento) = eventos.recv().await {
    if let SocketEvent::CredsUpdate(creds) = evento {
        messages.auth.write_creds(&creds).await?;
        if let Some(key_id) = &creds.my_app_state_key_id {
            println!("clave de app state lista: {key_id}");
        }
    }
}
```

Si una operación falla con `AppStateError::MissingKey(id)`, falta esa clave: pídela al teléfono principal con `request_app_state_sync_keys(&[id_en_bytes])` (sección 17).

---

## 15. Presencia, perfil, privacidad y bloqueo

Todos estos métodos pertenecen a `WaSocket` (`src/Socket/chats.rs`) y devuelven `ChatsError`.

| Método (`WaSocket`) | Qué hace | Parámetros clave |
| :--- | :--- | :--- |
| `send_presence_update(presence, to_jid)` | Presencia global (`Available`, `Unavailable`) o estado en un chat (`Composing`, `Recording`, `Paused`). | `presence: WaPresence`; `to_jid` es obligatorio para `Composing`, `Recording` y `Paused` |
| `presence_subscribe(to_jid, tc_token_content)` | Se suscribe a la presencia de un contacto (método síncrono, no `async`). | `tc_token_content: Option<Vec<BinaryNode>>` |
| `fetch_status(jids)` | Estado ("Info.") de uno o varios usuarios vía USync. | devuelve `Option<Vec<USyncQueryResultList>>` |
| `fetch_disappearing_duration(jids)` | Duración de mensajes temporales por defecto de usuarios. | |
| `update_profile_status(status)` | Cambia tu estado de texto. | |
| `update_profile_picture_bytes(jid, jpeg_bytes)` | Cambia la foto de perfil propia o de un grupo (JPEG ya preparado). | |
| `remove_profile_picture(jid)` | Elimina la foto de perfil. | |
| `profile_picture_url(jid, pic_type, tc_token_content, timeout_ms)` | URL de la foto de perfil. | `ProfilePictureType::Preview` o `Image` |
| `fetch_privacy_settings()` | Ajustes de privacidad actuales (`HashMap<String, String>` categoría → valor). | |
| `update_last_seen_privacy(value)` | Quién ve tu "últ. vez". | `WaPrivacyValue` (`All`, `Contacts`, `ContactBlacklist`, `None`) |
| `update_online_privacy(value)` | Quién ve que estás en línea. | `WaPrivacyOnlineValue` (`All`, `MatchLastSeen`) |
| `update_profile_picture_privacy(value)` | Quién ve tu foto. | `WaPrivacyValue` |
| `update_status_privacy(value)` | Quién ve tu estado. | `WaPrivacyValue` |
| `update_read_receipts_privacy(value)` | Confirmaciones de lectura. | `WaReadReceiptsValue` (`All`, `None`) |
| `update_groups_add_privacy(value)` | Quién puede añadirte a grupos. | `WaPrivacyGroupAddValue` (`All`, `Contacts`, `ContactBlacklist`) |
| `update_call_privacy(value)` | Quién puede llamarte. | `WaPrivacyCallValue` (`All`, `Known`) |
| `update_messages_privacy(value)` | Quién puede escribirte. | `WaPrivacyMessagesValue` (`All`, `Contacts`) |
| `update_default_disappearing_mode(duration)` | Duración por defecto de los chats nuevos (en segundos). | |
| `fetch_blocklist()` | JIDs bloqueados. | |
| `update_block_status(jid, action, lid_mapping)` | Bloquea o desbloquea. | `action: BlockAction`; `lid_mapping: &LidMappingStore` |
| `get_contact_qr_link(revoke)` | Código de tu QR / enlace de contacto (`https://wa.me/qr/<código>`); con `revoke = true` genera uno nuevo. | |
| `resolve_contact_qr_link(code)` | Resuelve un código QR de contacto (`ContactQrLinkTarget { jid, push_name, qr_type }`). | |
| `resolve_business_message_link(code)` | Resuelve un enlace de mensaje a un negocio (`BusinessMessageLinkTarget`). | |
| `get_bot_list_v2()` | Lista de bots disponibles (`Vec<BotListInfo>`). | |
| `fetch_props(last_prop_hash)` / `clean_dirty_bits(dirty_type, from_timestamp)` | Propiedades AB del servidor y limpieza de "dirty bits" (`DirtyBitsType::AccountSync`, `Groups`). | |

`update_block_status` necesita resolver el LID o el número del contacto; usa el almacén de mapeo de la sesión (`messages.signal_repository.lid_mapping`). Si no encuentra la equivalencia devuelve `ChatsError::UnableToResolveLid` o `UnableToResolvePn`.

`send_presence_update` con `Available` o `Unavailable` solo envía algo si la cuenta ya tiene nombre (`push_name`) en sus credenciales; con `Recording` envía un `composing` con `media="audio"`.

```rust
let chat = "573001234567@s.whatsapp.net";
// Presencia global y estado "escribiendo…" en un chat
messages
    .socket
    .send_presence_update(WaPresence::Available, None)
    .await?;
messages
    .socket
    .send_presence_update(WaPresence::Composing, Some(chat))
    .await?;
messages
    .socket
    .send_presence_update(WaPresence::Paused, Some(chat))
    .await?;

// Suscribirse a la presencia de un contacto
messages.socket.presence_subscribe(chat, None)?;
```

**Recibir presencia.** Los nodos `presence` y `chatstate` (escribiendo, grabando audio, en línea, visto por última vez) llegan como `RecvEvent::PresenceUpdate(PresenceUpdate)`, con `id` (chat) y `presences: HashMap<String, PresenceData>` (por participante). Sigue siendo necesario llamar a `presence_subscribe` para recibir la presencia de un contacto; sin suscripción el servidor no la envía. (`parse_presence_update` sigue disponible si prefieres interpretar tú los `SocketEvent::Node`.)

```rust
let mut rx = recv.subscribe();
loop {
    match rx.recv().await {
        Ok(RecvEvent::PresenceUpdate(p)) => {
            for (quien, datos) in &p.presences {
                println!(
                    "{quien} en {}: {:?} (visto: {:?})",
                    p.id, datos.last_known_presence, datos.last_seen
                );
            }
        }
        Ok(_) => {}
        Err(broadcast::error::RecvError::Lagged(n)) => {
            eprintln!("se perdieron {n} eventos");
        }
        Err(broadcast::error::RecvError::Closed) => break,
    }
}
```

```rust
// Perfil propio
let yo = messages.socket.me_jids().ok_or("sesión no iniciada")?;
let jpeg = std::fs::read("avatar.jpg")?;
messages
    .socket
    .update_profile_picture_bytes(&yo.id, jpeg)
    .await?;
messages
    .socket
    .update_profile_status("Disponible de lunes a viernes")
    .await?;
let url = messages
    .socket
    .profile_picture_url(&yo.id, ProfilePictureType::Image, None, None)
    .await?;
println!("foto: {url:?}");
```

```rust
// Privacidad
let ajustes = messages.socket.fetch_privacy_settings().await?;
println!("ajustes actuales: {ajustes:?}");
messages
    .socket
    .update_last_seen_privacy(WaPrivacyValue::Contacts)
    .await?;
messages
    .socket
    .update_online_privacy(WaPrivacyOnlineValue::MatchLastSeen)
    .await?;
messages
    .socket
    .update_groups_add_privacy(WaPrivacyGroupAddValue::Contacts)
    .await?;
messages
    .socket
    .update_call_privacy(WaPrivacyCallValue::Known)
    .await?;
messages
    .socket
    .update_default_disappearing_mode(WA_DEFAULT_EPHEMERAL)
    .await?;

// Bloqueo
let lid_store = &messages.signal_repository.lid_mapping;
messages
    .socket
    .update_block_status("573001234567@s.whatsapp.net", BlockAction::Block, lid_store)
    .await?;
let bloqueados = messages.socket.fetch_blocklist().await?;
println!("{} contactos bloqueados", bloqueados.len());
```

---

## 16. Encuestas, reacciones cifradas y mensajes secretos

Las encuestas, las reacciones en ciertos chats y las respuestas a eventos se cifran con el `messageSecret` del mensaje original (`messageContextInfo.messageSecret`). La derivación de claves, el cifrado AES-GCM y la serialización están en `src/Utils/message_builders.rs`; el envío está en `MessagesSocket` (`src/Socket/peer.rs`) y devuelve `PeerError`.

| Elemento | Qué hace |
| :--- | :--- |
| `AnyMessageContent::Poll(PollInput)` | Crea una encuesta con `send_message`. `PollInput { name, values, selectable_count, to_announcement_group, message_secret }`; si `message_secret` es `None` se genera uno aleatorio de 32 bytes. |
| `send_poll_vote(chat, poll_msg_key, poll_message_secret, selected_options)` | Vota (o retira el voto con un slice vacío). `selected_options` son los **nombres** de las opciones; se envían como hash SHA-256. Devuelve el id del mensaje de voto. |
| `send_encrypted_reaction(chat, target_key, target_message_secret, text)` | Reacciona a un mensaje que tenga `messageSecret`. |
| `build_poll_vote_message(poll, voter_jid, selected_option_names)` / `encrypt_poll_vote(vote, poll, voter_jid)` | Construyen el mensaje de voto sin enviarlo (`poll: &SecretTarget`). |
| `build_encrypted_reaction_message(text, target, reactor_jid)` / `encrypt_reaction(...)` / `decrypt_reaction(enc, message_secret, orig_sender, reactor_jid)` | Reacciones cifradas. |
| `encrypt_event_response(response, event, responder_jid)` / `decrypt_enc_event_response(enc, message_secret, orig_sender, responder_jid)` | Respuestas (RSVP) a eventos. |
| `decrypt_poll_vote(enc_payload, enc_iv, &PollDecryptContext)` / `decrypt_event_response(..., &EventDecryptContext)` | Descifran votos y respuestas recibidos (`src/Utils/process_message.rs`). |
| `derive_msg_secret_key`, `msg_secret_aad`, `encrypt_msg_secret`, `decrypt_msg_secret` | Primitivas genéricas; los casos de uso son `ENC_SECRET_POLL_VOTE`, `ENC_SECRET_REACTION` y `ENC_SECRET_EVENT_RESPONSE`. |
| `hash_poll_options(names)` | Hash SHA-256 de cada nombre de opción (así viajan los votos). |
| `get_aggregate_votes_in_poll_message(msg, me_id)`, `update_message_with_poll_update`, `update_message_with_reaction` | Mantienen y agregan votos y reacciones sobre un `WaMessage` que guardes tú. |
| `SecretTarget { key, orig_sender, message_secret }` | Describe el mensaje original de un complemento cifrado. |

```rust
let chat = "120363000000000000@g.us";
let encuesta = messages
    .send_message(
        chat,
        AnyMessageContent::Poll(PollInput {
            name: "¿Lenguaje favorito?".to_string(),
            values: vec!["Rust".to_string(), "TypeScript".to_string()],
            selectable_count: 1,
            to_announcement_group: false,
            message_secret: None,
        }),
        MessageGenerationOptions::default(),
    )
    .await?;

// El secreto de la encuesta es necesario para votar y para leer los votos
let secreto = encuesta
    .message
    .as_ref()
    .and_then(|m| m.message_context_info.as_ref())
    .and_then(|c| c.message_secret.clone())
    .ok_or("la encuesta no tiene messageSecret")?;

// Votar por "Rust" (la clave `encuesta.key` identifica la encuesta)
let voto_id = messages
    .send_poll_vote(chat, &encuesta.key, &secreto, &["Rust".to_string()])
    .await?;
println!("voto enviado: {voto_id}");
```

**Leer votos recibidos.** El mensaje de voto llega como `RecvEvent::MessageUpsert` con `poll_update_message`. Con el `messageSecret` de la encuesta (que debes haber guardado al enviarla o recibirla) lo descifras y comparas el hash de cada opción:

```rust
// `msg`: mensaje recibido; `secreto`: messageSecret de la encuesta; `opciones`: nombres de las opciones
let me = messages.socket.me_jids().ok_or("sesión no iniciada")?;
let Some(contenido) = msg.message.as_ref().map(normalize_message_content) else {
    return Ok(());
};
if let Some(update) = contenido.poll_update_message.as_ref() {
    let (Some(vote), Some(poll_key)) = (
        update.vote.as_ref(),
        update.poll_creation_message_key.as_ref(),
    ) else {
        return Ok(());
    };
    let creador = get_proto_key_author(Some(poll_key), Some(&me.id));
    let votante = get_key_author(Some(&msg.key), Some(&me.id));
    let ctx = PollDecryptContext {
        poll_creator_jid: &creador,
        poll_msg_id: poll_key.id.as_deref().unwrap_or_default(),
        poll_enc_key: secreto,
        voter_jid: &votante,
    };
    let voto = decrypt_poll_vote(
        vote.enc_payload.as_deref().unwrap_or_default(),
        vote.enc_iv.as_deref().unwrap_or_default(),
        &ctx,
    )?;
    for opcion in opciones {
        if voto.selected_options.contains(&sha256(opcion.as_bytes())) {
            println!("{votante} votó: {opcion}");
        }
    }
}
```

**Reacciones cifradas.** Solo se usan cuando el mensaje de destino lleva `messageSecret`; en el resto de chats basta `AnyMessageContent::React` (sección 10):

```rust
let chat = "120363000000000000@g.us";
// `target_key`: clave del mensaje; `secreto`: su messageSecret
messages
    .send_encrypted_reaction(chat, target_key, secreto, "\u{1F44D}")
    .await?;

// Descifrar una reacción cifrada recibida
let me = messages.socket.me_jids().ok_or("sesión no iniciada")?;
if let Some(enc) = msg
    .message
    .as_ref()
    .and_then(|m| m.enc_reaction_message.as_ref())
{
    let autor = get_key_author(Some(&msg.key), Some(&me.id));
    let reaccion = decrypt_reaction(enc, secreto, &autor, &autor)?;
    println!("reacción: {:?}", reaccion.text);
}
```

> **Nota.** En `decrypt_reaction` y en `PollDecryptContext`, `orig_sender` / `poll_creator_jid` es el autor del mensaje **original** y el último parámetro es quien reacciona o vota. En el ejemplo de la reacción se usa el mismo valor en ambos para abreviar; en uso real calcula cada uno con `get_key_author` / `get_proto_key_author` sobre su clave correspondiente.

---

## 17. Historial y mensajes peer

### 17.1 Procesar mensajes: `process_message`

`MessagesRecvSocket` descifra cada mensaje y lo emite como `RecvEvent::MessageUpsert`. Después, **automáticamente**, los mensajes que lo necesitan (mensajes de protocolo, reacciones, respuestas cifradas a eventos y mensajes de sistema con `message_stub_type`, incluidas las notificaciones de grupo) se pasan por `process_message` (`src/Utils/process_message.rs`) y cada `ProcessMessageEvent` resultante se emite como `RecvEvent::Processed(evento)` (salvo `MessageUpsert`, que ya se emitió). El `MessageUpsert` y los ACK no esperan al procesamiento. Un mensaje de texto normal no se procesa. Los votos de encuesta (`poll_update_message`) llegan como `MessageUpsert`; `process_message` no genera evento para ellos (descífralos tú con `decrypt_poll_vote`, sección 16).

| Método (`MessagesRecvSocket`) | Valor por defecto | Efecto |
| :--- | :--- | :--- |
| `set_process_messages(bool)` | `true` | Activa o desactiva todo el procesamiento automático. Con `false` solo recibes `MessageUpsert` y las claves de app state **no** se guardan (ver `NoSyncKey` en la sección 14). |
| `set_process_history(bool)` | `false` | Descarga y procesa las notificaciones de historial (`MessagingHistorySet`). Un bot normalmente no lo necesita y cuesta ancho de banda y CPU. Actívalo antes de vincular o de conectar si quieres el historial; también requiere `SocketConfig::sync_full_history` (solo se solicita al vincular). |

Efectos secundarios: al recibir `AppStateSyncKeyShare`, además de `RecvEvent::Processed(CredsAppStateKeyUpdate(key_id))` se actualiza `my_app_state_key_id` con `WaSocket::update_creds` y se emite `SocketEvent::CredsUpdate`. `update_creds(|creds| ..)` es público: aplica el cambio bajo el bloqueo de credenciales, sincroniza `me_jids()` y emite `CredsUpdate`, así que guarda las credenciales en cada `CredsUpdate`. Para `get_message` (respuestas a eventos) el procesamiento usa la caché de mensajes enviados (`get_recent_sent_message`).

```rust
// Activo por defecto; solo hace falta llamarlo para desactivarlo
recv.set_process_messages(true);
// Desactivado por defecto: descarga y procesa el historial (consume ancho de banda y CPU)
recv.set_process_history(true);

let mut rx = recv.subscribe();
loop {
    match rx.recv().await {
        Ok(RecvEvent::Processed(evento)) => match evento {
            ProcessMessageEvent::MessageRevoke { key, .. } => {
                println!("mensaje revocado: {:?}", key.id);
            }
            ProcessMessageEvent::MessageEdit {
                key,
                edited_message,
                ..
            } => {
                println!(
                    "mensaje {:?} editado: {:?}",
                    key.id, edited_message.conversation
                );
            }
            ProcessMessageEvent::MessageReaction { key, reaction } => {
                println!("reacción {:?} a {:?}", reaction.text, key.id);
            }
            ProcessMessageEvent::GroupParticipantsUpdate {
                id,
                participants,
                action,
                ..
            } => {
                println!("grupo {id}: {action} {} participantes", participants.len());
            }
            _ => {}
        },
        Ok(_) => {}
        Err(broadcast::error::RecvError::Lagged(n)) => {
            eprintln!("se perdieron {n} eventos");
        }
        Err(broadcast::error::RecvError::Closed) => break,
    }
}
```

#### Ruta manual (opcional, avanzado)

Con `set_process_messages(false)` (o para procesar mensajes que guardaste tú) puedes llamar a `process_message` directamente con un `WaMessage`; devuelve `Vec<ProcessMessageEvent>`. En este caso eres responsable de guardar `my_app_state_key_id` al recibir `CredsAppStateKeyUpdate`. Los eventos posibles son los mismos:

| `ProcessMessageEvent` | Cuándo aparece |
| :--- | :--- |
| `MessagingHistorySet { data, is_latest, chunk_order, peer_data_request_session_id }` | Llegó un bloque de historial (`ProcessedHistory`). |
| `CredsAppStateKeyUpdate(key_id)` | El teléfono compartió claves de app state (ya guardadas en el almacén; ver sección 14). |
| `CredsProcessedHistory { key, message_timestamp }` | Se registró una notificación de historial procesada. |
| `MessageUpsert { message, request_id }` | Mensaje recuperado por `request_placeholder_resend`. |
| `MessageRevoke { key, protocol_key }` / `MessageEdit { key, edited_message, message_timestamp }` / `MessageReaction { key, reaction }` | Revocación, edición y reacción. |
| `ChatUpdate(ChatUpdateDelta)` | Cambios derivados de un mensaje (no leídos, marca de tiempo, archivado, efímeros…). |
| `GroupParticipantsUpdate`, `GroupUpdate(GroupMetadataPatch)`, `GroupJoinRequest`, `GroupMemberTagUpdate` | Cambios de grupo. |
| `ChatThemeUpdate`, `EventResponseUpdate` | Tema de chat y respuestas a eventos. |

```rust
// `msg`: mensaje recibido en RecvEvent::MessageUpsert
let creds = messages.socket.creds().await;
let opciones = MediaDownloadOptions::default();
let eventos = process_message(
    msg,
    true,
    None,
    &creds,
    &messages.signal_repository,
    &messages.auth,
    &opciones,
    |_clave: WaMessageKey| async { None::<Message> },
)
.await?;

for evento in eventos {
    match evento {
        ProcessMessageEvent::MessagingHistorySet {
            data, is_latest, ..
        } => {
            println!(
                "historial: {} chats, {} contactos, {} mensajes (último bloque: {:?})",
                data.chats.len(),
                data.contacts.len(),
                data.messages.len(),
                is_latest
            );
        }
        ProcessMessageEvent::CredsAppStateKeyUpdate(key_id) => {
            let mut creds = messages.socket.creds().await;
            creds.my_app_state_key_id = Some(key_id);
            messages.auth.write_creds(&creds).await?;
        }
        _ => {}
    }
}
```

El cuarto argumento de cierre (`get_message`) permite devolver un mensaje propio guardado cuando hace falta (por ejemplo, para descifrar una respuesta a evento); devolver `None` es válido si no lo necesitas. El historial solo se recibe si `SocketConfig::sync_full_history` es `true` (valor por defecto) y, en la ruta automática, además `set_process_history(true)`.

### 17.2 Historial manual

Si no quieres el procesamiento automático del historial, `get_history_msg` extrae la notificación de un mensaje y `download_and_process_history_sync_notification` la descarga, descomprime y convierte en `ProcessedHistory { chats, contacts, messages, lid_pn_mappings, past_participants, sync_type, progress }`:

```rust
if let Some(notificacion) = msg.message.as_ref().and_then(get_history_msg) {
    let historial = download_and_process_history_sync_notification(
        &notificacion,
        &MediaDownloadOptions::default(),
    )
    .await?;
    println!(
        "{} mensajes en {} chats",
        historial.messages.len(),
        historial.chats.len()
    );
}
```

### 17.3 Mensajes peer (hacia tus otros dispositivos)

Los mensajes peer se envían a tu propia cuenta (a los dispositivos distintos del actual) con `category="peer"`. Los siguientes métodos son de `MessagesSocket` y devuelven el id del mensaje enviado:

| Método | Qué hace |
| :--- | :--- |
| `send_peer_message(message, extra_attributes)` | Envía un `Message` peer arbitrario; `extra_attributes: &[(&str, &str)]` se añaden al stanza. |
| `request_history_sync(oldest_msg_key, oldest_msg_timestamp, count)` | Pide al teléfono principal `count` mensajes anteriores a un mensaje dado. La respuesta llega después como mensaje de protocolo (`MessagingHistorySet` con `peer_data_request_session_id`). |
| `request_placeholder_resend(keys)` | Pide al teléfono que reenvíe mensajes que no se pudieron descifrar ("Esperando el mensaje"). |
| `request_app_state_sync_keys(key_ids)` | Pide claves de app state (ids sin codificar en base64); úsalo tras `AppStateError::MissingKey`. |

```rust
// `mas_antiguo`: clave del mensaje más antiguo que conservas; `ts_ms`: su marca de tiempo en milisegundos
let id = messages
    .request_history_sync(mas_antiguo, ts_ms, 50)
    .await?;
println!("petición de historial enviada: {id}");

// Recuperar mensajes que quedaron sin descifrar
messages
    .request_placeholder_resend(std::slice::from_ref(mas_antiguo))
    .await?;
```

## 18. Canales (newsletters)

Los canales de WhatsApp usan JIDs `@newsletter`. La mayoría de operaciones de administración van por GraphQL (`mex`, `src/Socket/mex.rs`) y devuelven `MexError`; las que usan nodos directos devuelven `SocketError`. Todos son métodos de `WaSocket` (`src/Socket/newsletter.rs`).

| Método (`WaSocket`) | Qué hace | Devuelve |
| :--- | :--- | :--- |
| `newsletter_create(name, description)` | Crea un canal. | `NewsletterMetadata` |
| `newsletter_metadata(lookup_type, key)` | Metadato por JID (`NewsletterLookupType::Jid`) o por código de invitación (`NewsletterLookupType::Invite`). | `Option<NewsletterMetadata>` |
| `get_newsletter_info_with_invite(key)` | Igual que la anterior por invitación; acepta el código o el enlace `https://whatsapp.com/channel/<código>`. | `Option<NewsletterMetadata>` |
| `get_subscribed_newsletters()` | Canales que sigues o administras (entradas JSON sin procesar). | `Vec<serde_json::Value>` |
| `newsletter_follow(jid)` / `newsletter_unfollow(jid)` | Seguir o dejar de seguir. | `Value` |
| `newsletter_mute(jid)` / `newsletter_unmute(jid)` | Silenciar o reactivar notificaciones. | `Value` |
| `newsletter_subscribers(jid)` | Número de suscriptores. | `u64` |
| `newsletter_admin_count(jid)` | Número de administradores. | `u64` |
| `newsletter_update(jid, updates)` | Actualiza nombre, descripción o imagen (`NewsletterUpdate { name, description, picture }`). | `Value` |
| `newsletter_update_name(jid, name)` / `newsletter_update_description(jid, description)` | Atajos de la anterior. | `Value` |
| `newsletter_update_picture_bytes(jid, jpeg_bytes)` / `newsletter_remove_picture(jid)` | Cambia o elimina la imagen del canal. | `Value` |
| `newsletter_change_owner(jid, new_owner_jid)` / `newsletter_demote(jid, user_jid)` | Traspasa la propiedad o degrada a un administrador. | `Value` |
| `newsletter_delete(jid)` | Elimina el canal. | `Value` |
| `newsletter_react_message(jid, server_id, reaction)` | Reacciona a una publicación por su `server_id`; `None` quita la reacción. | `BinaryNode` |
| `newsletter_fetch_messages(jid, count, since, after)` | Pide publicaciones recientes (nodo `message_updates` sin procesar). | `BinaryNode` |
| `subscribe_newsletter_updates(jid)` | Se suscribe a actualizaciones en vivo; devuelve la duración de la suscripción. | `Option<String>` |
| `newsletter_mark_viewed(jid, server_ids)` | Marca publicaciones como vistas (incrementa sus contadores); método síncrono. | `()` |

`NewsletterMetadata` contiene `id`, `owner`, `name`, `description`, `invite`, `creation_time`, `subscribers`, `picture`, `verification`, `reaction_codes`, `mute_state` y `thread_metadata`.

Se puede publicar en un canal que administras con `MessagesSocket::send_message` y un JID `@newsletter`: `relay_message` detecta el destino y envía el mensaje sin cifrado de extremo a extremo (`encode_newsletter_message`).

```rust
// Crear un canal y consultarlo
let canal = messages
    .socket
    .newsletter_create("Novedades de Rust", Some("Canal oficial del proyecto"))
    .await?;
println!("canal {} creado", canal.id);

let info = messages
    .socket
    .newsletter_metadata(NewsletterLookupType::Invite, "CODIGO_DEL_CANAL")
    .await?;
if let Some(canal) = info {
    messages.socket.newsletter_follow(&canal.id).await?;
    let total = messages.socket.newsletter_subscribers(&canal.id).await?;
    println!("{} tiene {total} suscriptores", canal.name);
}
```

```rust
let canal_jid = "120363000000000000@newsletter";
// Publicar un texto en un canal propio
messages
    .send_message(
        canal_jid,
        AnyMessageContent::Text("Hola, canal".to_string()),
        MessageGenerationOptions::default(),
    )
    .await?;

// Reaccionar a una publicación y quitar la reacción
messages
    .socket
    .newsletter_react_message(canal_jid, "100", Some("\u{1F44D}"))
    .await?;
messages
    .socket
    .newsletter_react_message(canal_jid, "100", None)
    .await?;

// Leer publicaciones recientes y marcarlas como vistas
let respuesta = messages
    .socket
    .newsletter_fetch_messages(canal_jid, 20, None, None)
    .await?;
println!("respuesta del servidor: <{}>", respuesta.tag);
messages
    .socket
    .newsletter_mark_viewed(canal_jid, &["100".to_string()])?;
```

---

## 19. Business y catálogo

Funciones para cuentas de WhatsApp Business, todas en `WaSocket` (`src/Socket/business.rs`, error `BusinessError`; `get_business_profile` está en `chats.rs` con `ChatsError`).

| Método (`WaSocket`) | Qué hace | Tipos |
| :--- | :--- | :--- |
| `get_business_profile(jid)` | Perfil comercial de un contacto. | `Option<WaBusinessProfile>` (`wid`, `address`, `description`, `website`, `email`, `category`, `business_hours`) |
| `update_business_profile(args)` | Actualiza dirección, sitios web, correo, descripción y horario de tu cuenta. | `UpdateBusinessProfileProps { address, websites, email, description, hours }` |
| `update_cover_photo_metadata(fbid, token, ts)` | Registra una foto de portada ya subida; devuelve el `fbid`. | tipo de subida: `MediaType::BizCoverPhoto` |
| `remove_cover_photo(id)` | Elimina la foto de portada. | |
| `get_catalog(opts)` | Una página de productos del catálogo. | `GetCatalogOptions { cursor, limit, jid }` → `CatalogPage { products, next_page_cursor }` |
| `get_collections(jid, limit)` | Colecciones y sus productos (51 por defecto). | `CollectionsResult` |
| `product_create(create)` | Crea un producto. | `ProductCreate` → `Product` |
| `product_update(product_id, update)` | Edita un producto. | `ProductUpdate` → `Product` |
| `product_delete(product_ids)` | Elimina productos. | `ProductDeleteResult { deleted }` |
| `get_order_details(order_id, token_base64)` | Detalle de un pedido recibido. | `OrderDetails { price, products }` |

Si omites el JID en `get_catalog` o `get_collections`, se usa el de tu propia cuenta. Los horarios usan `HoursDay::SpecificHours { day, open_time_in_minutes, close_time_in_minutes }`, `HoursDay::Open24h { day }` o `HoursDay::AppointmentOnly { day }`, con `DayOfWeekBusiness` (`Sun`…`Sat`) y minutos desde medianoche como texto.

No hay una función de alto nivel que suba la foto de portada: debes cifrarla y subirla con `encrypted_stream` y `upload_media_to_server` con `MediaType::BizCoverPhoto` (sección 21) y pasar a `update_cover_photo_metadata` los datos de la respuesta de subida (`fbid`, `ts` y el token de metadatos).

```rust
let perfil = messages
    .socket
    .get_business_profile("573001234567@s.whatsapp.net")
    .await?;
println!("{:?}", perfil.map(|p| p.description));

messages
    .socket
    .update_business_profile(&UpdateBusinessProfileProps {
        address: Some("Calle 1 # 2-3, Bogotá".to_string()),
        websites: Some(vec!["https://ejemplo.com".to_string()]),
        email: Some("contacto@ejemplo.com".to_string()),
        description: Some("Tienda de repuestos".to_string()),
        hours: Some(BusinessHours {
            timezone: "America/Bogota".to_string(),
            days: vec![
                HoursDay::SpecificHours {
                    day: DayOfWeekBusiness::Mon,
                    open_time_in_minutes: "540".to_string(),
                    close_time_in_minutes: "1080".to_string(),
                },
                HoursDay::AppointmentOnly {
                    day: DayOfWeekBusiness::Sat,
                },
            ],
        }),
    })
    .await?;
```

```rust
// Listar el catálogo propio
let pagina = messages
    .socket
    .get_catalog(GetCatalogOptions {
        limit: Some(20),
        ..Default::default()
    })
    .await?;
for p in &pagina.products {
    println!("{} - {} {}", p.name, p.price, p.currency);
}

// Crear, editar y borrar un producto
let creado = messages
    .socket
    .product_create(&ProductCreate {
        name: "Filtro de aceite".to_string(),
        retailer_id: Some("SKU-001".to_string()),
        url: None,
        description: "Compatible con motores 1.6".to_string(),
        price: 19.99,
        currency: "USD".to_string(),
        is_hidden: None,
        origin_country_code: None,
        image_urls: vec!["https://ejemplo.com/filtro.jpg".to_string()],
    })
    .await?;
messages
    .socket
    .product_update(
        &creado.id,
        &ProductUpdate {
            name: "Filtro de aceite".to_string(),
            retailer_id: Some("SKU-001".to_string()),
            url: None,
            description: "Compatible con motores 1.6 y 2.0".to_string(),
            price: 17.5,
            currency: "USD".to_string(),
            is_hidden: Some(false),
            image_urls: vec!["https://ejemplo.com/filtro.jpg".to_string()],
        },
    )
    .await?;
let borrados = messages
    .socket
    .product_delete(std::slice::from_ref(&creado.id))
    .await?;
println!("productos eliminados: {}", borrados.deleted);
```

---

## 20. Usuarios, USync y LID

### 20.1 Consultar usuarios

| Método | Qué hace |
| :--- | :--- |
| `WaSocket::on_whatsapp(phone_numbers)` | Indica qué números tienen WhatsApp. Devuelve solo los que existen (`OnWhatsAppResult { jid, exists }`). Pasa los números con prefijo de país y solo dígitos (`"573001234567"`); los JIDs `@lid` se ignoran. |
| `WaSocket::execute_usync_query(&USyncQuery)` | Ejecuta una consulta USync personalizada (`Option<USyncQueryResult>` con `list` y `side_list`). Falla si la consulta no tiene ningún protocolo. |
| `WaSocket::fetch_status(jids)` / `fetch_disappearing_duration(jids)` | Estado de texto y duración de mensajes temporales. |
| `WaSocket::pn_from_lid_usync(jids)` | Pregunta al servidor el LID de números de teléfono (`Vec<LidMapping { pn, lid }>`); ignora los JIDs que ya son LID. |
| `MessagesSocket::get_usync_devices(jids, use_cache, ignore_zero_devices)` | Dispositivos de una lista de usuarios (`Vec<DeviceWithJid { user, device, jid }>`). |
| `WaSocket::me_jids()` | Tu propio `MeJids { id, lid }`, sin clonar todas las credenciales; es el método a usar en rutas calientes. |

`USyncQuery` se construye con un patrón *builder*: protocolos `with_contact_protocol()`, `with_device_protocol()`, `with_status_protocol()`, `with_disappearing_mode_protocol()`, `with_bot_profile_protocol()`, `with_lid_protocol()` y `with_username_protocol()`; usuarios con `with_user(USyncUser::new().with_id(..) / with_phone(..) / with_lid(..) / with_username(..))`; y `with_context` / `with_mode`. Cada elemento de `list` es un `USyncQueryResultList { id, data }` con accesores `contact()`, `devices()`, `status()`, `disappearing_mode()`, `username()`, `bot_profile()` y `lid()`.

```rust
// ¿Tienen WhatsApp estos números?
let existentes = messages
    .socket
    .on_whatsapp(&["573001234567", "573009876543"])
    .await?;
for r in &existentes {
    println!("{} existe={}", r.jid, r.exists);
}

// Consulta personalizada: estado y LID
let consulta = USyncQuery::new()
    .with_context("interactive")
    .with_status_protocol()
    .with_lid_protocol()
    .with_user(USyncUser::new().with_id("573001234567@s.whatsapp.net"));
if let Some(resultado) = messages.socket.execute_usync_query(&consulta).await? {
    for item in &resultado.list {
        println!("{}: lid={:?}", item.id, item.lid());
    }
}

// Dispositivos de un usuario
let dispositivos = messages
    .get_usync_devices(&["573001234567@s.whatsapp.net".to_string()], false, true)
    .await?;
for d in &dispositivos {
    println!("{} dispositivo {:?}", d.user, d.device);
}
```

### 20.2 Mapeo LID ↔ número de teléfono

WhatsApp está migrando las cuentas a identificadores `@lid`. El mapeo LID ↔ número se guarda en el almacén de claves (categoría `lid-mapping`) y se consulta con `LidMappingStore`, accesible como `messages.signal_repository.lid_mapping` (campo público de `LibSignalRepository`). `MessagesRecvSocket` lo actualiza con los mensajes recibidos que traen la equivalencia (`remote_jid_alt` / `participant_alt`); también puedes guardar pares tú mismo con `store_lid_pn_mappings`.

| Método (`LidMappingStore`) | Qué hace |
| :--- | :--- |
| `store_lid_pn_mappings(&[LidMapping])` | Guarda pares; descarta los que no sean un LID con un número válido. |
| `get_lid_for_pn(pn)` / `get_lids_for_pns(pns)` | LID de uno o varios números (con el dispositivo si el JID lo traía). Si no está en caché ni en el almacén y se configuró un `PnToLidCallback` en `LibSignalRepository::new`, lo consulta por esa vía. |
| `get_pn_for_lid(lid)` / `get_pns_for_lids(lids)` | Número de uno o varios LID. |
| `close()` | Libera recursos. |

```rust
let lid_store = &messages.signal_repository.lid_mapping;
let pn = "573001234567@s.whatsapp.net";

match lid_store.get_lid_for_pn(pn).await {
    Some(lid) => println!("{pn} -> {lid}"),
    None => {
        // Pedirlo al servidor y guardarlo
        let pares = messages.socket.pn_from_lid_usync(&[pn.to_string()]).await?;
        lid_store.store_lid_pn_mappings(&pares).await?;
    }
}
let inverso = lid_store.get_pn_for_lid("1234567890@lid").await;
println!("{inverso:?}");
```

Los JIDs se manipulan con las funciones de `wa_binary`: `jid_decode`, `jid_encode`, `jid_normalized_user`, `are_jids_same_user`, `is_pn_user`, `is_lid_user`, `is_jid_group`, `is_jid_broadcast`, `is_jid_status_broadcast`, `is_jid_newsletter`, `is_jid_bot`, `is_jid_meta_ai`, `is_hosted_pn_user` e `is_hosted_lid_user`.

---

## 21. Multimedia

`MessagesSocket` **no** tiene funciones de alto nivel `send_image`, `send_video`…; `AnyMessageContent` no tiene variantes de imagen o vídeo. El flujo es: (1) cifrar con `encrypted_stream`, (2) subir con `upload_media_to_server`, (3) construir el mensaje protobuf (`ImageMessage`, `VideoMessage`, `AudioMessage`, `DocumentMessage` o `StickerMessage`) con los datos de la subida y (4) enviarlo con `AnyMessageContent::Raw(Message { .. })`.

| Elemento (`src/Utils/messages_media.rs`) | Qué hace |
| :--- | :--- |
| `WaMediaUpload::{Bytes, File, Url}` | Origen del archivo. `Url` acepta `http(s)://`, `data:` en base64 o una ruta local. |
| `encrypted_stream(media, media_type, save_original)` | Cifra el archivo (AES-CBC + HMAC), lo escribe cifrado en el directorio temporal y devuelve `EncryptedMediaResult { media_key, enc_file_path, file_enc_sha256, file_sha256, file_length, mac, original_file_path }`. Debes borrar `enc_file_path` al terminar. |
| `encrypt_media_bytes(plaintext, media_type)` / `decrypt_media_bytes(encrypted_with_mac, media_key, media_type)` | Cifrado y descifrado en memoria (comprueba el MAC de 10 bytes). |
| `upload_media_to_server(file_path, media_type, file_enc_sha256_b64, messages, custom_hosts, custom_headers, timeout_ms)` | Sube el archivo cifrado a los hosts de `refresh_media_conn` y devuelve `MediaUploadResponse { media_url, direct_path, meta_hmac, ts, fbid }`. Reintenta con el resto de hosts si uno falla. |
| `download_content_from_message(&DownloadableMessage, media_type, &MediaDownloadOptions)` | Descarga y descifra el contenido de un mensaje recibido; admite rangos (`start_byte`, `end_byte`), `host`, `headers` y `timeout_ms`. |
| `download_encrypted_content(url, keys, opts)` / `get_media_keys(media_key, media_type)` | Descarga a partir de una URL y claves ya derivadas. |
| `get_url_from_direct_path(direct_path, host)` / `extract_host(url)` | Construye la URL de descarga. |
| `extract_video_thumb(path, dest_path, time, width)` | Miniatura de un vídeo con `ffmpeg` (debe estar instalado). |
| `media_message_sha256_b64(msg)` / `extension_for_media_message(msg)` | SHA-256 en base64 y extensión de un mensaje con multimedia. |
| `refresh_media_conn(force)` / `get_media_host()` (`MessagesSocket`) | Credenciales y host de subida vigentes. |
| `encrypt_media_retry_request`, `decode_media_retry_node`, `decrypt_media_retry_data`, `get_status_code_for_media_retry` | Piezas del reintento de multimedia (ver más abajo). |
| `get_url_info(text, &UrlGenerationOptions)` (`src/Utils/link_preview.rs`) | Obtiene título, descripción y miniatura de un enlace para una vista previa. |

Notas importantes:

- Para audio y notas de voz sube siempre con `MediaType::Audio`: `MediaType::Ptt`, `Gif` y `Ptv` no tienen ruta de subida (`upload_media_to_server` devuelve `MediaError::MissingMediaPath`). Para una nota de voz, marca `ptt: Some(true)` en el `AudioMessage`.
- La librería no calcula dimensiones, duración ni miniaturas JPEG; si las necesitas, rellena `width`, `height`, `seconds` y `jpeg_thumbnail` tú mismo.
- Los ejemplos de esta sección usan además la dependencia `base64` (`base64 = "0.22"`) para codificar el hash que pide `upload_media_to_server`.

```rust
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use std::collections::HashMap;

let chat = "573001234567@s.whatsapp.net";
let bytes = std::fs::read("foto.jpg")?;

// 1) cifrar  2) subir
let enc = encrypted_stream(&WaMediaUpload::Bytes(bytes), MediaType::Image, false).await?;
let subida = upload_media_to_server(
    &enc.enc_file_path,
    MediaType::Image,
    &BASE64.encode(&enc.file_enc_sha256),
    messages,
    &[],
    &HashMap::new(),
    None,
)
.await;
let _ = tokio::fs::remove_file(&enc.enc_file_path).await;
let subida = subida?;

// 3) construir el mensaje  4) enviarlo
let imagen = ImageMessage {
    url: Some(subida.media_url),
    direct_path: Some(subida.direct_path),
    media_key: Some(enc.media_key),
    file_enc_sha256: Some(enc.file_enc_sha256),
    file_sha256: Some(enc.file_sha256),
    file_length: Some(enc.file_length),
    mimetype: Some("image/jpeg".to_string()),
    caption: Some("Hola desde Rust".to_string()),
    ..Default::default()
};
messages
    .send_message(
        chat,
        AnyMessageContent::Raw(Message {
            image_message: Some(imagen.into()),
            ..Default::default()
        }),
        MessageGenerationOptions::default(),
    )
    .await?;
```

**Descargar** la multimedia de un mensaje recibido (`msg`):

```rust
let Some(contenido) = msg.message.as_ref().map(normalize_message_content) else {
    return Ok(());
};
if let Some(img) = contenido.image_message.as_ref() {
    let origen = DownloadableMessage {
        media_key: img.media_key.clone(),
        direct_path: img.direct_path.clone(),
        url: img.url.clone(),
    };
    let datos = download_content_from_message(
        &origen,
        MediaType::Image,
        &MediaDownloadOptions::default(),
    )
    .await?;
    std::fs::write("descarga.jpg", datos)?;
}
```

Para vídeo usa `MediaType::Video`, para audio y notas de voz `MediaType::Audio`, para documentos `MediaType::Document` y para stickers `MediaType::Sticker` (ver el comando de stickers de `examples/cmd/sticker`, que descarga una imagen, la convierte con `ffmpeg` y la envía como sticker).

**Vista previa de enlaces.** `send_message` con `AnyMessageContent::Text` no añade la vista previa; obtén los datos con `get_url_info` y envía un `ExtendedTextMessage`:

```rust
let chat = "573001234567@s.whatsapp.net";
let enlace = "https://www.rust-lang.org";
if let Some(info) = get_url_info(enlace, &UrlGenerationOptions::default()).await? {
    let texto = ExtendedTextMessage {
        text: Some(format!("Mira esto: {enlace}")),
        matched_text: Some(info.matched_text),
        title: Some(info.title),
        description: info.description,
        jpeg_thumbnail: info.jpeg_thumbnail,
        ..Default::default()
    };
    messages
        .send_message(
            chat,
            AnyMessageContent::Raw(Message {
                extended_text_message: Some(texto.into()),
                ..Default::default()
            }),
            MessageGenerationOptions::default(),
        )
        .await?;
}
```

**Reintento de multimedia.** Cuando una descarga falla porque el archivo ya no está disponible en los servidores, se puede pedir al teléfono que lo vuelva a subir (flujo equivalente al de Baileys). En `baileys-rs` están las piezas, pero **no** hay integración automática: tú envías el recibo, recibes la notificación como `SocketEvent::Node` y la decodificas.

```rust
// Pedir la resubida: `key` es la clave del mensaje y `media_key` su clave de multimedia
let me = messages.socket.me_jids().ok_or("sesión no iniciada")?;
let peticion = encrypt_media_retry_request(key, media_key, &me.id)?;
messages.socket.send_node(&peticion)?;

// Al recibir el nodo de respuesta (`nodo`, con hijos `rmr` y `encrypt`)
let evento = decode_media_retry_node(nodo)?;
if let Some(cifrado) = evento.media {
    let aviso = decrypt_media_retry_data(
        &cifrado.ciphertext,
        &cifrado.iv,
        media_key,
        key.id.as_deref().unwrap_or_default(),
    )?;
    println!("nueva ruta de descarga: {:?}", aviso.direct_path);
} else {
    println!("error del reintento: {:?}", evento.error_code);
}
```

---

## 22. Llamadas

`baileys-rs` no puede contestar ni iniciar llamadas (no implementa el audio/vídeo): solo **detecta** las entrantes, puede **rechazarlas** o terminarlas y crear **enlaces de llamada**.

| Elemento | Qué hace |
| :--- | :--- |
| `RecvEvent::Call(WaCallEvent)` | Evento de llamada. `WaCallEvent { chat_id, from, caller_pn, id, timestamp_secs, offline, status, is_video, is_group, group_jid, latency_ms }`. `status` es `"offer"`, `"accept"`, `"reject"`, `"terminate"`, `"timeout"` o el nombre del nodo (p. ej. `"relaylatency"`). |
| `MessagesRecvSocket::reject_call(call_id, call_from)` | Rechaza una llamada y espera la respuesta del servidor. |
| `MessagesRecvSocket::reject_call_fast(call_id, call_from, call_creator)` | Rechazo con tiempo de espera de 2 s que ignora errores (para rechazar sin retrasar el bucle de eventos). |
| `MessagesRecvSocket::terminate_call(call_id, to)` | Termina una llamada (`reason="user_ended"`). |
| `WaSocket::create_call_link(media, start_time, timeout_ms)` | Crea un enlace de llamada: devuelve el *token*. `media: CallLinkMedia` (`Audio` o `Video`); `start_time` opcional (segundos Unix) para llamadas programadas. |
| `WaSocket::update_call_privacy(value)` | Quién puede llamarte (`WaPrivacyCallValue::All` o `Known`). |
| `parse_call_event(node)`, `get_call_status_from_node(node)`, `extract_call_telemetry(node)` | Funciones libres para interpretar nodos de llamada; la última devuelve `CallTelemetry` (plataforma, medio de red, relays). |

La URL de un enlace de llamada es `CALL_VIDEO_PREFIX` (`https://call.whatsapp.com/video/`) o `CALL_AUDIO_PREFIX` (`https://call.whatsapp.com/voice/`) seguido del token. Con `SubBotManager`, las llamadas llegan como `SubBotEvent::Call { telemetry, .. }`.

```rust
// En tu bucle de eventos: rechazar automáticamente toda llamada entrante
if let RecvEvent::Call(llamada) = evento {
    if llamada.status == "offer" && !llamada.offline {
        recv.reject_call(&llamada.id, &llamada.from).await?;
        println!(
            "llamada {} rechazada (video: {})",
            llamada.id, llamada.is_video
        );
    }
}

// Crear un enlace de videollamada
if let Some(token) = messages
    .socket
    .create_call_link(CallLinkMedia::Video, None, None)
    .await?
{
    println!("{CALL_VIDEO_PREFIX}{token}");
}
```

## 23. Referencia de API por tipo

Referencia compacta de lo público. Las firmas completas están en el código fuente (`cargo doc --open` las genera). Todos los tipos se importan desde `baileys_rs::socket`, `baileys_rs::utils`, `baileys_rs::signal`, `baileys_rs::types`, `baileys_rs::wa_binary` y `baileys_rs::defaults` (cada módulo reexporta el contenido de su carpeta `src/Socket`, `src/Utils`, `src/Signal`, `src/Types` y `src/WABinary`, de modo que no necesitas la ruta del archivo).

### 23.1 `WaSocket` (`src/Socket/socket.rs`)

`WaSocket` es barato de clonar internamente (un `Arc` por dentro) y es el tipo sobre el que se implementan las consultas del protocolo.

#### Ciclo de vida y conexión

| Método | Descripción |
| :--- | :--- |
| `WaSocket::new(config, creds)` | Crea el socket sin conectar, para poder suscribirse antes de `start()`. |
| `WaSocket::new_with_events(config, creds, events_tx)` | Igual, con tu propio `broadcast::Sender<SocketEvent>`. |
| `WaSocket::event_channel(capacity)` | Crea un canal de eventos (capacidad mínima 16). |
| `WaSocket::connect(config, creds)` / `connect_with_events(config, creds, events_tx)` | Crean el socket y llaman a `start()`. |
| `start()` | Abre el WebSocket, hace el handshake Noise y arranca los bucles internos. |
| `subscribe()` | Nuevo receptor de `SocketEvent`. |
| `logout(msg)` | Cierra la sesión en el teléfono (`remove-companion-device`) y cierra el socket con código 401. |
| `end(error, status_code)` | Cierra el socket y emite `ConnectionState::Close`. |
| `is_open()`, `peer_addr()`, `local_addr()` | Estado y direcciones de la conexión. |
| `ping_ms(timeout_ms)` | Latencia del servidor en milisegundos (3 s de espera por defecto). |
| `request_pairing_code(phone_number, custom_pairing_code)` | Código de emparejamiento de 8 caracteres; desactiva el QR. |
| `set_qr_enabled(enabled)` / `is_qr_enabled()` | Activa o consulta la emisión de QR. |
| `send_passive_iq(active)` | Marca el dispositivo como activo o pasivo. |
| `get_unified_session_id()` / `send_unified_session()` | Identificador de sesión unificada y su envío. |

#### Credenciales, nodos y caché

| Método | Descripción |
| :--- | :--- |
| `creds()` | Copia de las credenciales actuales (`AuthenticationCreds`). |
| `me_jids()` | `Option<MeJids { id, lid }>` sin clonar las credenciales. |
| `update_adv_secret_key(key)` | Cambia la clave ADV y emite `SocketEvent::CredsUpdate`. |
| `update_creds(f: FnOnce(&mut AuthenticationCreds))` | `async`. Aplica `f` bajo el bloqueo de credenciales, vuelve a sincronizar `me_jids()` y emite `SocketEvent::CredsUpdate` con la copia nueva (persístela). La usa `MessagesRecvSocket` al recibir las claves de app state. |
| `generate_message_tag()` | Genera un id de stanza único. |
| `query(node, timeout_ms)` | Envía un nodo y espera su respuesta. |
| `send_node(&BinaryNode)` / `send_raw_message(&[u8])` | Envío sin esperar respuesta. |
| `group_cache()` / `invalidate_group_cache(jid)` | Acceso a la caché de metadatos de grupo y su invalidación. |

#### Grupos, comunidades, chats, negocio, canales y USync

Descritos con detalle en las secciones 13 a 20. Lista completa:

| Área | Métodos |
| :--- | :--- |
| Grupos | `group_metadata`, `group_fetch_all_participating`, `group_create`, `group_leave`, `group_update_subject`, `group_update_description`, `group_participants_update`, `group_request_participants_list`, `group_request_participants_update`, `group_invite_code`, `group_revoke_invite`, `group_accept_invite`, `group_revoke_invite_v4`, `group_accept_invite_v4`, `group_get_invite_info`, `group_toggle_ephemeral`, `group_setting_update`, `group_member_add_mode`, `group_join_approval_mode` |
| Comunidades | `community_metadata`, `community_fetch_all_participating`, `community_create`, `community_create_group`, `community_leave`, `community_update_subject`, `community_update_description`, `community_link_group`, `community_unlink_group`, `community_fetch_linked_groups`, `community_request_participants_list`, `community_request_participants_update`, `community_participants_update`, `community_invite_code`, `community_revoke_invite`, `community_accept_invite`, `community_revoke_invite_v4`, `community_accept_invite_v4`, `community_get_invite_info`, `community_toggle_ephemeral`, `community_setting_update`, `community_member_add_mode`, `community_join_approval_mode` |
| Privacidad | `fetch_privacy_settings`, `update_messages_privacy`, `update_call_privacy`, `update_last_seen_privacy`, `update_online_privacy`, `update_profile_picture_privacy`, `update_status_privacy`, `update_read_receipts_privacy`, `update_groups_add_privacy`, `update_default_disappearing_mode` |
| Perfil y presencia | `update_profile_picture_bytes`, `remove_profile_picture`, `update_profile_status`, `profile_picture_url`, `send_presence_update`, `presence_subscribe`, `fetch_status`, `fetch_disappearing_duration` |
| Bloqueo, enlaces, bots | `fetch_blocklist`, `update_block_status`, `get_contact_qr_link`, `resolve_contact_qr_link`, `resolve_business_message_link`, `get_bot_list_v2`, `create_call_link`, `fetch_props`, `clean_dirty_bits` |
| Negocio | `get_business_profile`, `update_business_profile`, `update_cover_photo_metadata`, `remove_cover_photo`, `get_catalog`, `get_collections`, `get_order_details`, `product_create`, `product_update`, `product_delete` |
| Canales | `newsletter_create`, `newsletter_update`, `newsletter_metadata`, `get_newsletter_info_with_invite`, `get_subscribed_newsletters`, `newsletter_follow`, `newsletter_unfollow`, `newsletter_mute`, `newsletter_unmute`, `newsletter_subscribers`, `newsletter_admin_count`, `newsletter_update_name`, `newsletter_update_description`, `newsletter_update_picture_bytes`, `newsletter_remove_picture`, `newsletter_change_owner`, `newsletter_demote`, `newsletter_delete`, `newsletter_react_message`, `newsletter_fetch_messages`, `subscribe_newsletter_updates`, `newsletter_mark_viewed` |
| USync y LID | `execute_usync_query`, `on_whatsapp`, `pn_from_lid_usync` |

Utilidades de consulta GraphQL (`src/Socket/mex.rs`): `build_w_mex_query_node`, `parse_w_mex_response` y `execute_w_mex_query`; constantes de identificadores en `QueryIds` y `XwaPaths` (`src/Types/mex.rs`).

### 23.2 `MessagesSocket` (`src/Socket/messages_send.rs`, `app_state.rs`, `peer.rs`)

`MessagesSocket::new(socket, auth, signal_repository)` envuelve un `WaSocket`, el `Arc<MultiFileAuthState>` y el `Arc<LibSignalRepository>`; sus campos públicos son `socket`, `auth` y `signal_repository`.

#### Envío y reenvío

| Método | Descripción |
| :--- | :--- |
| `send_message(jid, content, options)` | Genera, cifra y envía un `AnyMessageContent`; devuelve el `WaMessage` enviado. |
| `relay_message(jid, message, opts)` | Cifra y envía un `Message` ya construido con `MessageRelayOptions`; devuelve el id. |
| `send_interactive(jid, input, options)` | Mensajes interactivos (`InteractiveInput`). |
| `send_webview(jid, title, body, footer, button_label, url, in_app, options)` | Mensaje con botón que abre una URL. |
| `send_carousel(jid, body, footer, cards, wrap_view_once, options)` | Carrusel de tarjetas interactivas. |
| `send_rich_response(jid, input, options)` | Respuesta rica a partir de `RichResponseInput`. |
| `send_ai_rich`, `send_ai_rich_or_text`, `send_ai_rich_as_text`, `send_ai_rich_with_text_fallback`, `send_ai_rich_html`, `send_ai_rich_native_html` | Mensajes AI Rich (sección 12). |
| `send_chat_theme_setting`, `set_chat_theme`, `set_group_theme`, `set_chat_theme_color`, `set_group_theme_color`, `set_chat_stock_wallpaper`, `set_chat_animated_wallpaper`, `set_chat_wallpaper`, `set_group_wallpaper`, `clear_chat_theme`, `clear_group_theme` | Temas y fondos de chat y de grupo. |
| `get_recent_sent_message(id)` | Mensaje enviado recientemente (capacidad 1000, 15 min). |

#### Recibos, sesiones, dispositivos y multimedia

| Método | Descripción |
| :--- | :--- |
| `send_receipt(jid, participant, message_ids, receipt_type)` / `send_receipts(keys, receipt_type)` | Envían recibos (`MessageReceiptType`). |
| `mark_read`, `mark_read_with_type`, `read_messages`, `read_messages_with_type` | Marcan mensajes como leídos (`src/Socket/peer.rs`; respetan la privacidad de confirmaciones de lectura). |
| `issue_privacy_tokens(jids, timestamp)` | Solicita tokens de privacidad (`tctoken`). |
| `assert_sessions(jids, force)` | Garantiza sesiones Signal con los dispositivos indicados. |
| `get_usync_devices(jids, use_cache, ignore_zero_devices)` | Dispositivos de usuarios. |
| `refresh_media_conn(force_get)` / `get_media_host()` | Credenciales y host de subida de multimedia. |

#### Caché de grupos

| Método | Descripción |
| :--- | :--- |
| `cache_group_metadata(jid, participants, addressing_mode, ephemeral)` | Siembra la caché de un grupo. |
| `invalidate_group_cache(jid)` | Descarta la entrada de un grupo. |
| `set_group_cache_ttl(ttl)` | Cambia el TTL (5 minutos por defecto). |

#### App state (`app_state.rs`)

`get_app_state_version`, `set_app_state_version`, `fetch_app_state`, `resync_app_state`, `send_app_state_patch`, `chat_modify`, `archive_chat`, `pin_chat`, `mute_chat`, `mute_chat_for`, `mute_chat_forever`, `star_messages`, `mark_chat_as_read`, `delete_message_for_me`, `clear_chat`, `delete_chat`, `label_chat`, `label_message` (sección 14).

#### Peer, historial y secretos (`peer.rs`)

`send_peer_message`, `request_history_sync`, `request_placeholder_resend`, `request_app_state_sync_keys`, `send_poll_vote`, `send_encrypted_reaction` (secciones 16 y 17).

### 23.3 `MessagesRecvSocket` (`src/Socket/messages_recv.rs`)

| Método | Descripción |
| :--- | :--- |
| `MessagesRecvSocket::new(messages: Arc<MessagesSocket>)` | Crea el receptor. |
| `subscribe()` | Receptor de `RecvEvent` (capacidad `RECV_EVENT_CHANNEL_CAPACITY` = 8192). |
| `spawn_node_dispatcher(rx, workers)` | Lanza el despachador de nodos con `workers` tareas (orden por chat, paralelo entre chats, aislamiento de pánicos); devuelve su `JoinHandle`. |
| `process_node(node)` | Procesa un nodo (`message`, `receipt`, `notification`, `call`, `presence`, `chatstate`, `ack`); ignora el resto. |
| `handle_message`, `handle_receipt`, `handle_notification`, `handle_call`, `handle_message_ack`, `handle_bad_ack` | Manejadores por tipo de nodo. |
| `send_message_ack(node, error_code)` | Envía el ACK de un nodo. |
| `send_retry_request(node, force_include_keys)` | Pide al remitente que reenvíe un mensaje que no se pudo descifrar. |
| `set_send_active_receipts(active)` | Si es `false`, los recibos de entrega se envían como `inactive`. |
| `set_process_messages(enabled)` | Activa/desactiva el procesamiento automático con `process_message` (por defecto `true`; sección 17.1). |
| `set_process_history(enabled)` | Activa/desactiva el procesamiento de notificaciones de historial (por defecto `false`). |
| `reject_call`, `reject_call_fast`, `terminate_call` | Llamadas (sección 22). |

Eventos: `RecvEvent::{MessageUpsert, MessageStatusUpdate, MessageReceiptUpdate, Call, MessageAck, BadAck, Processed, PresenceUpdate}` (sección 9). Funciones libres relacionadas: `needs_processing(&WaMessage) -> bool` (decide si un mensaje pasa por `process_message`), `get_status_from_receipt_type`, `get_call_status_from_node`, `parse_call_event`, `handle_group_notification_node`, `group_notification_changes_participants`.

### 23.4 `MultiFileAuthState` (`src/Utils/use_multi_file_auth_state.rs`)

| Elemento | Descripción |
| :--- | :--- |
| `use_multi_file_auth_state(folder)` | Función libre (no es un método): atajo de `MultiFileAuthState::new(folder)` con las opciones por defecto. |
| `MultiFileAuthState::new(folder)` / `new_with_options(folder, MultiFileAuthStateOptions)` | Abre (o crea) la carpeta y carga `creds.json` si existe. |
| campo `creds: AuthenticationCreds` | Credenciales cargadas al abrir. |
| `set_write_behind(enabled)` / `write_behind_enabled()` | Activa o consulta la escritura diferida. |
| `set_flush_interval_ms(ms)` | Retardo del volcado agrupado (75 ms por defecto). |
| `set_max_cache_entries(max)` | Entradas máximas en la caché (16 384 por defecto). |
| `pending_writes()` / `cached_entries()` | Cambios pendientes de escribir y entradas en caché. |
| `flush()` | Fuerza el volcado a disco; llámalo antes de salir. |
| `save_creds()` / `write_creds(&creds)` | Escribe `creds.json` (de `self.creds` o de las credenciales que pases). |
| `get_keys(key_type, ids)` / `set_keys(data)` | Lectura y escritura de claves por categoría. |
| `get_key_typed::<T>(key_type, id)` / `set_key_typed(key_type, id, Some(&valor))` | Lo mismo con tipos de `serde`. |
| `clear_cache()` | Vacía la caché en memoria. |

`MultiFileAuthStateOptions { write_behind, flush_interval_ms, max_cache_entries }` (por defecto `true`, `DEFAULT_FLUSH_INTERVAL_MS` = 75 y `DEFAULT_MAX_KEY_CACHE_ENTRIES` = 16 384). Al soltar (`Drop`) un `MultiFileAuthState` se intenta un último volcado síncrono. Detalles de durabilidad en la sección 6.

### 23.5 `LibSignalRepository` y mapeo LID (`src/Signal/`)

| Elemento | Descripción |
| :--- | :--- |
| `LibSignalRepository::new(auth, pn_to_lid_func)` | Repositorio Signal; el segundo argumento es un `Option<PnToLidCallback>` para resolver LID desde fuera. Campo público `lid_mapping: Arc<LidMappingStore>`. |
| `encrypt_message(jid, data)` / `decrypt_message(jid, cipher_type, ciphertext)` | Cifrado 1:1 (`pkmsg` / `msg`). |
| `encrypt_group_message(group, me_id, data)` / `decrypt_group_message(group, author_jid, msg)` | Cifrado de grupos con SenderKey. |
| `process_sender_key_distribution_message`, `get_sender_key_distribution_message`, `has_sender_key` | Gestión de SenderKey. |
| `inject_e2e_session(jid, session)` | Instala una sesión a partir de un paquete de claves. |
| `load_identity_key(id)` / `save_identity(id, key)` | Identidades de contactos. |
| `get_session_info(jid)` / `validate_session(jid)` | Estado y validación de una sesión. |
| `delete_session(jids)` / `migrate_session(from_jid, to_jid)` | Borrado y migración PN → LID de sesiones. |
| `close()` | Libera recursos. |
| `LidMappingStore` | `store_lid_pn_mappings`, `get_lid_for_pn`, `get_lids_for_pns`, `get_pn_for_lid`, `get_pns_for_lids`, `close` (sección 20.2). |

Funciones libres: `jid_to_signal_protocol_address(jid)`, `jid_to_signal_sender_key_name(group, user)`, `extract_identity_from_pkmsg(ciphertext)`. El protocolo de bajo nivel (`SessionState`, `SessionRecord`, `SenderKey*`, `GroupCipher`, `GroupSessionBuilder`) también es público.

### 23.6 Otros tipos de `Socket`

| Tipo | Descripción |
| :--- | :--- |
| `SubBotManager` | `new(channel_capacity)`, `spawn(SubBotConfig)`, `stop(session_id)`, `stop_all()`, `active_count()`, `list_statuses()`, `get_messages_socket(session_id)`, `subscribe()` (eventos `SubBotEvent`). |
| `GroupMetadataCache` | `new(ttl)`, `get`, `insert`, `insert_if_epoch`, `invalidate`, `clear`, `set_ttl`, `ttl`, `epoch`, `len`, `is_empty`. |
| `SentMessageCache` | `new(capacity, ttl)`, `insert`, `get`, `len`, `is_empty`. |
| `WebSocketClient`, `WebSocketSender`, `WebSocketReceiver` (`src/Socket/Client`) | Capa WebSocket: `send_bytes`, `send_text`, `close`, `ready_state`, `is_open`, `recv`. |

Errores (todos con `thiserror`): `SocketError`, `MessagesSendError`, `MessagesRecvError`, `GroupsError`, `CommunitiesError`, `ChatsError`, `BusinessError`, `MexError`, `PeerError`, `AppStateError`, `AuthStateError`, `MediaError`, `HistoryError`, `ChatUtilsError`, `ProcessMessageError`, `MessageBuilderError`, `MessageGenerationError`, `SignalError`.

### 23.7 Utilidades principales de `src/Utils`

| Módulo | Elementos públicos principales |
| :--- | :--- |
| `messages.rs` | `AnyMessageContent`, `MessageGenerationOptions`, `generate_wa_message`, `generate_wa_message_content`, `generate_wa_message_from_content`, `generate_forward_message_content`, `normalize_message_content`, `extract_message_content`, `get_content_type`, `get_device`, `extract_url_from_text`, `assert_color_hex`, `assert_media_content`, `prepare_disappearing_message_setting_content`, `update_message_with_receipt` / `_reaction` / `_poll_update`, `get_aggregate_votes_in_poll_message`, `aggregate_message_keys_not_from_me`, `ChatThemeInput`, `build_chat_theme_setting`, constantes `chat_themes::*`. |
| `messages_media.rs` | Cifrado, subida, descarga y reintento de multimedia (sección 21). |
| `message_builders.rs` | Construcción y cifrado de votos, reacciones y respuestas a eventos; `build_history_sync_request`, `build_unavailable_message_request`, `build_app_state_sync_key_request` (secciones 16 y 17). |
| `process_message.rs` | `process_message`, `decrypt_poll_vote`, `decrypt_event_response`, `clean_message`, `is_real_message`, `should_increment_chat_unread`, `get_chat_id`, `PlaceholderResendCache`, `ProcessMessageEvent`. |
| `history.rs` | `download_history`, `process_history_message`, `download_and_process_history_sync_notification`, `get_history_msg`, `ProcessedHistory`. |
| `ai_rich.rs`, `ai_rich_render.rs` | `AiRichBuilder`, `AiRichMapPin`, `AiRichReel`, `extract_rich_text`, `html_to_plain_text`, `tokenize_code` y render a texto (sección 12). |
| `experiments.rs` | Interactivos, `InteractiveInput`, `NativeButtonInput`, `RichBlock`, `RichResponseInput`, `build_interactive_message`, `build_webview_message`, `build_carousel_message`, `build_rich_response_message`, `wrap_view_once_message`. |
| `generics.rs` | `generate_message_id`, `generate_message_id_v2`, `now_millis`, `unix_timestamp_seconds`, `delay`, `fetch_latest_wa_web_version`, `fetch_latest_baileys_version`, `get_key_author`, `get_proto_key_author`, `encode_wa_message`, `generate_participant_hash_v2`, `pad_random_max_16` / `unpad_random_max_16`, `bytes_to_crockford`, `FALLBACK_BAILEYS_VERSION`. |
| `browser_utils.rs` | `Browsers::{ubuntu, macos, baileys, windows, android, appropriate}(nombre) -> [String; 3]`, `get_platform_id`. |
| `crypto.rs` | `Curve` (`generate_key_pair`, `shared_key`, `sign`, `verify`), `aes_encrypt_gcm` / `aes_decrypt_gcm`, `aes_encrypt_ctr` / `aes_decrypt_ctr`, `aes_encrypt` / `aes_decrypt` (con y sin IV), `hmac_sign`, `sha256`, `md5`, `hkdf`, `signed_key_pair`, `derive_pairing_code_key`. |
| `chat_utils.rs` | Codificación y decodificación de parches de app state (`encode_syncd_patch`, `decode_syncd_patch`, `decode_syncd_snapshot`, `decode_patches`, `extract_syncd_patches`), `chat_modification_to_app_patch`, `process_sync_action`, `LtHashGenerator`, `new_lt_hash_state`, `parse_wa_patch_name`. |
| `lt_hash.rs` | `LtHashAntiTampering` y la constante `LT_HASH_ANTI_TAMPERING`. |
| `event_buffer.rs` | `EventBuffer` y tipos `Buffered*` / `BaileysEventBatch` para agrupar eventos. |
| `link_preview.rs` | `get_url_info`, `parse_html_link_metadata`, `UrlGenerationOptions`, `WaUrlInfo`. |
| `business.rs` | `parse_catalog_node`, `parse_collections_node`, `parse_order_details_node`, `parse_product_node`, `to_product_node_create` / `_update`. |
| `use_multi_file_auth_state.rs`, `auth_utils.rs` | Almacén de sesión; `CacheableSignalKeyStore`, `TransactionSignalKeyStore`, `assert_me_id`. |
| `signal.rs`, `pre_key_manager.rs` | Pre-keys (`get_next_pre_keys`, `get_next_pre_keys_node`, `generate_or_get_pre_keys`), `parse_e2e_sessions`, `extract_device_jids`, `PreKeyManager`. |
| `decode_wa_message.rs`, `stanza_ack.rs` | `decode_message_node`, `decrypt_message_node`, `extract_addressing_context`, `build_ack_stanza`, `NackReason` y constantes de error (`SERVER_ERROR_SMAX_INVALID` = `"479"`, `SERVER_ERROR_MESSAGE_ACCOUNT_RESTRICTION` = `"463"`). |
| `message_retry_manager.rs`, `identity_change_handler.rs`, `offline_node_processor.rs` | `MessageRetryManager`, `RetryReason`, `handle_identity_change`, `OfflineNodeProcessor`. |
| `tc_token_utils.rs`, `reporting_utils.rs`, `call_telemetry.rs` | Tokens de confianza (`tctoken`), tokens de reporte y telemetría de llamadas. |
| `validate_connection.rs`, `noise_handler.rs`, `companion_reg_client_utils.rs` | Handshake, `NoiseHandler`, emparejamiento por QR / código. |
| `logger.rs`, `make_mutex.rs` | `BaileysLogger`, `LogLevel`; `AsyncMutexLock`, `KeyedMutex`. |

Tipos de datos (`src/Types`): `SocketConfig`, `AuthenticationCreds`, `ConnectionUpdate`, `ConnectionState`, `DisconnectReason`, `SocketEvent`, `WaMessage`, `WaMessageKey`, `GroupMetadata`, `ChatModification`, `WaPatchName`, `LidMapping`, `NewsletterMetadata`, tipos de negocio y los enums de privacidad y presencia (secciones 13 a 20). Constantes y `MediaType` en `baileys_rs::defaults` (sección 7).

---

## 24. Equivalencias whatsmeow → baileys-rs

`baileys-rs` es un port de Baileys (TypeScript), pero muchas de sus funciones se diseñaron a la vez que sus equivalentes de [whatsmeow](https://github.com/tulir/whatsmeow) (Go). La tabla relaciona los métodos de whatsmeow con su contraparte en Rust. "Sin equivalente" significa que la función no existe en esta versión.

Convención: `messages` es un `MessagesSocket`; `socket` es su campo `WaSocket` (`messages.socket`). En whatsmeow no hay eventos en un canal `broadcast`, sino manejadores (`AddEventHandler`); aquí se usa `subscribe()` (secciones 4 y 9).

### Conexión y sesión

| whatsmeow | baileys-rs | Notas |
| :--- | :--- | :--- |
| `Connect`, `ConnectContext` | `WaSocket::start()` (o `WaSocket::connect`) | Suscríbete antes de `start()`. |
| `Disconnect` | `WaSocket::end(error, status_code)` | |
| `Logout` | `WaSocket::logout(msg)` | Elimina el dispositivo vinculado y cierra con código 401. |
| `GetQRChannel` | `SocketEvent::ConnectionUpdate` con `qr: Some(..)` | Controla la emisión con `SocketConfig::generate_qr` y `set_qr_enabled`. |
| `PairPhone` | `WaSocket::request_pairing_code(phone, custom_code)` | |
| `AddEventHandler` | `WaSocket::subscribe()` / `MessagesRecvSocket::subscribe()` | Canales `tokio::sync::broadcast`. |
| `SetPassive` | `WaSocket::send_passive_iq(active)` | |
| `SetForceActiveDeliveryReceipts` | `MessagesRecvSocket::set_send_active_receipts(active)` | |
| `store.Device`, `sqlstore` | `MultiFileAuthState` | Solo hay almacén en archivos; **sin equivalente** para SQL. |

### Mensajes

| whatsmeow | baileys-rs | Notas |
| :--- | :--- | :--- |
| `SendMessage` | `MessagesSocket::send_message(jid, content, options)` | `AnyMessageContent` + `MessageGenerationOptions`. |
| `GenerateMessageID` | `generate_message_id_v2(user_id)` | |
| `BuildEdit` | `send_message` con `MessageGenerationOptions { edit: Some(key), .. }` | |
| `BuildRevoke` | `AnyMessageContent::Delete(key)` | |
| `BuildReaction` | `AnyMessageContent::React(ReactionInput)` | |
| `BuildPollCreation` | `AnyMessageContent::Poll(PollInput)` | |
| `BuildPollVote`, `EncryptPollVote` | `build_poll_vote_message`, `encrypt_poll_vote`, `MessagesSocket::send_poll_vote` | |
| `DecryptPollVote` | `decrypt_poll_vote` | Sección 16. |
| `EncryptReaction`, `DecryptReaction` | `encrypt_reaction`, `decrypt_reaction`, `MessagesSocket::send_encrypted_reaction` | |
| `EncryptComment`, `DecryptComment` | **Sin equivalente** | |
| `MarkRead` | `MessagesSocket::mark_read`, `read_messages` | |
| `SendChatPresence` | `WaSocket::send_presence_update(Composing / Recording / Paused, Some(jid))` | |
| `SendPresence` | `WaSocket::send_presence_update(Available / Unavailable, None)` | |
| `SubscribePresence` | `WaSocket::presence_subscribe(jid, tc_token)` | |
| `SendPeerMessage` | `MessagesSocket::send_peer_message` | |
| `BuildHistorySyncRequest` | `build_history_sync_request` / `MessagesSocket::request_history_sync` | |
| `BuildUnavailableMessageRequest` | `build_unavailable_message_request` / `request_placeholder_resend` | |
| `SendFBMessage`, mensajes de Messenger (`ConsumerApplication`) | **Sin equivalente** | |

### Multimedia

| whatsmeow | baileys-rs | Notas |
| :--- | :--- | :--- |
| `Upload` | `encrypted_stream` + `upload_media_to_server` | No hay una función que haga ambos pasos (sección 21). |
| `Download`, `DownloadAny` | `download_content_from_message` | Se elige el `MediaType` a mano. |
| `DownloadToFile` | **Sin equivalente** (guarda los bytes tú mismo) | |
| `SendMediaRetryReceipt` | `encrypt_media_retry_request` | Debes enviar el nodo con `send_node`. |
| `DecryptMediaRetryNotification` | `decode_media_retry_node` + `decrypt_media_retry_data` | |
| `UploadNewsletter` | **Sin equivalente** (la subida de multimedia a canales no está implementada) | |

### Usuarios, perfil y privacidad

| whatsmeow | baileys-rs | Notas |
| :--- | :--- | :--- |
| `IsOnWhatsApp` | `WaSocket::on_whatsapp(&[..])` | Solo devuelve los números que existen. |
| `GetUserInfo` | `fetch_status`, `fetch_disappearing_duration` o `execute_usync_query` | No hay una única función. |
| `GetUserDevices` | `MessagesSocket::get_usync_devices` | |
| `GetProfilePictureInfo` | `WaSocket::profile_picture_url` | Devuelve solo la URL. |
| `SetGroupPhoto` | `WaSocket::update_profile_picture_bytes(group_jid, jpeg)` | |
| `SetStatusMessage` | `WaSocket::update_profile_status` | |
| `GetPrivacySettings` | `WaSocket::fetch_privacy_settings` | |
| `SetPrivacySetting` | `update_last_seen_privacy`, `update_online_privacy`, `update_profile_picture_privacy`, `update_status_privacy`, `update_read_receipts_privacy`, `update_groups_add_privacy`, `update_call_privacy`, `update_messages_privacy` | Un método por categoría. |
| `SetDefaultDisappearingTimer` | `update_default_disappearing_mode` | |
| `GetBlocklist` | `fetch_blocklist` | |
| `UpdateBlocklist` | `update_block_status(jid, BlockAction, &LidMappingStore)` | |
| `GetBusinessProfile` | `get_business_profile` | |
| `GetContactQRLink` | `get_contact_qr_link` | |
| `ResolveContactQRLink` | `resolve_contact_qr_link` | |
| `ResolveBusinessMessageLink` | `resolve_business_message_link` | |
| `GetBotListV2` | `get_bot_list_v2` | |
| `GetBotProfiles` | `USyncQuery::with_bot_profile_protocol` | Vía `execute_usync_query`. |
| `appstate.BuildSettingPushName` | `chat_modify(jid, ChatModification::PushNameSetting(nombre))` | |

### Grupos y comunidades

| whatsmeow | baileys-rs |
| :--- | :--- |
| `GetJoinedGroups` | `group_fetch_all_participating` |
| `GetGroupInfo` | `group_metadata` |
| `CreateGroup` | `group_create` (participantes como `&[String]`) |
| `LeaveGroup` | `group_leave` |
| `UpdateGroupParticipants` | `group_participants_update` (`ParticipantAction`) |
| `GetGroupRequestParticipants` / `UpdateGroupRequestParticipants` | `group_request_participants_list` / `group_request_participants_update` |
| `GetGroupInviteLink` (con revocación) | `group_invite_code` / `group_revoke_invite` |
| `JoinGroupWithLink` | `group_accept_invite` |
| `GetGroupInfoFromLink` | `group_get_invite_info` |
| `JoinGroupWithInvite` | `group_accept_invite_v4` |
| `SetGroupName` | `group_update_subject` |
| `SetGroupTopic` | `group_update_description` |
| `SetGroupLocked` / `SetGroupAnnounce` | `group_setting_update(GroupSetting::..)` |
| `SetGroupMemberAddMode` | `group_member_add_mode` (y `group_join_approval_mode` para la aprobación de solicitudes) |
| `SetDisappearingTimer` (grupos) | `group_toggle_ephemeral`; en chats 1:1, `AnyMessageContent::DisappearingMessagesInChat` |
| `LinkGroup` / `GetSubGroups` | `community_link_group` / `community_fetch_linked_groups` |

### Canales

| whatsmeow | baileys-rs |
| :--- | :--- |
| `CreateNewsletter` | `newsletter_create` |
| `GetNewsletterInfo` / `GetNewsletterInfoWithInvite` | `newsletter_metadata` / `get_newsletter_info_with_invite` |
| `GetSubscribedNewsletters` | `get_subscribed_newsletters` |
| `FollowNewsletter` / `UnfollowNewsletter` | `newsletter_follow` / `newsletter_unfollow` |
| `NewsletterToggleMute` | `newsletter_mute` / `newsletter_unmute` |
| `GetNewsletterMessages` | `newsletter_fetch_messages` (devuelve el nodo sin procesar) |
| `NewsletterMarkViewed` | `newsletter_mark_viewed` |
| `NewsletterSendReaction` | `newsletter_react_message` |
| `NewsletterSubscribeLiveUpdates` | `subscribe_newsletter_updates` |
| `AcceptTOSNotice` | **Sin equivalente** |

### App state y llamadas

| whatsmeow | baileys-rs |
| :--- | :--- |
| `FetchAppState` | `fetch_app_state` / `resync_app_state` |
| `SendAppState` | `send_app_state_patch` |
| `appstate.BuildMute`, `BuildPin`, `BuildArchive`, `BuildStar`, `BuildMarkChatAsRead`, `BuildDeleteChat`, `BuildLabelChat`, `BuildLabelMessage`, `BuildLabelEdit` | `build_mute_patch`, `build_pin_patch`, `build_archive_patch`, `build_star_patch`, `build_mark_chat_as_read_patch`, `build_delete_chat_patch`, `build_label_chat_patch`, `build_label_message_patch`, `build_label_edit_patch` |
| `MarkNotDirty` | `clean_dirty_bits` |
| `RejectCall` | `MessagesRecvSocket::reject_call` / `reject_call_fast` |
| `AcceptCall`, medios de llamada | **Sin equivalente** (solo se detectan, rechazan y terminan llamadas) |

### Eventos

| Evento de whatsmeow | Dónde está en baileys-rs |
| :--- | :--- |
| `events.Message` | `RecvEvent::MessageUpsert` |
| `events.Receipt` | `RecvEvent::MessageStatusUpdate` (chats 1:1) y `RecvEvent::MessageReceiptUpdate` (grupos) |
| `events.Connected` / `events.Disconnected` | `ConnectionState::Open` / `ConnectionState::Close` en `SocketEvent::ConnectionUpdate` |
| `events.LoggedOut` | `ConnectionUpdate` con `LastDisconnect.status_code == Some(401)` |
| `events.QR` / `events.PairSuccess` | `ConnectionUpdate.qr` / `ConnectionUpdate.is_new_login` y `SocketEvent::CredsUpdate` |
| `events.CallOffer`, `CallTerminate`… | `RecvEvent::Call(WaCallEvent)` con `status` |
| `events.HistorySync` | `RecvEvent::Processed(MessagingHistorySet)` con `set_process_history(true)`, o `get_history_msg` + `download_and_process_history_sync_notification` |
| `events.Presence`, `events.ChatPresence` | `RecvEvent::PresenceUpdate` (o `SocketEvent::Node` + `parse_presence_update`) |
| `events.JoinedGroup`, `events.GroupInfo` | `RecvEvent::MessageUpsert` con `message_stub_type`, y `RecvEvent::Processed(GroupUpdate / GroupParticipantsUpdate)` |
| `events.Mute`, `Archive`, `Pin`, `Star`, `LabelEdit`… | `SyncActionEvent` (resultado de `resync_app_state`) |

---

## 25. Ejemplos incluidos

El repositorio incluye ejemplos ejecutables en [`examples/`](examples/) y un binario principal. Todos guardan la sesión en una carpeta local (ver sección 6); al ejecutarlos por primera vez muestran un QR en la terminal o, con `--pair`, un código de emparejamiento.

| Ejemplo | Qué hace | Cómo ejecutarlo |
| :--- | :--- | :--- |
| [`examples/quickstart.rs`](examples/quickstart.rs) | Bot mínimo completo de la sección 4: sesión, QR o código, despachador, bucle de eventos con manejo de `Lagged` y respuesta a "ping". | `cargo run --example quickstart` |
| [`examples/bot.rs`](examples/bot.rs) | Bot con reconexión automática (carpeta `auth_info_bot`), suscripción previa a `start()`, confirmaciones `MessageAck` / `BadAck` y los comandos `.info`, `.aihtml` y `.ainative` (tarjetas AI Rich). No lee argumentos. | `cargo run --example bot` |
| [`examples/aura_reed.rs`](examples/aura_reed.rs) | Bot modular con manejador de comandos, métricas, límite de comandos concurrentes y 16 grupos de comandos en `examples/cmd/` (`ai`, `download`, `economy`, `funy`, `gacha`, `games`, `group`, `interaccion`, `nsfw`, `profile`, `search`, `socket`, `stalk`, `sticker`, `system`, `utils`). Carpeta por defecto `auth_info_aura`; prefijos `.` y `/`. | `cargo run --example aura_reed -- --pair 573001234567 --threads 4 --debug` |

Opciones de `aura_reed`: `--auth <carpeta>`, `--pair <teléfono>`, `--threads <n>` y `--debug`; variables de entorno `PAIR_NUMBER`, `AURA_THREADS`, `AURA_DEBUG` (`1`, `true`, `yes` u `on`) y `AURA_PREFIX` (prefijos separados por comas). El comando de stickers usa `ffmpeg` y la variable `PREFIX` (Termux) para el directorio temporal.

`examples/debug.rs`, `examples/handler.rs` y `examples/cmd/` no son ejemplos independientes: son módulos de `aura_reed` (`autoexamples = false` en `Cargo.toml`). `examples/readme_snippets_1.rs` y `examples/readme_snippets_2.rs` contienen todos los bloques de código de este README para que el compilador los compruebe; no están pensados para ejecutarse.

### Binario principal (`src/main.rs`)

El binario `baileys-rs` es un bot de diagnóstico (comando `.info`: ping, memoria, hilos, versión del protocolo y módulos activos).

```bash
# Autoprueba: imprime la versión y el informe `.info` sin conectarse a WhatsApp
cargo run -- --self-test

# Iniciar sesión mostrando el QR (carpeta por defecto: auth_info)
cargo run

# Vincular con código de emparejamiento, sin QR
cargo run -- --auth auth_bot --pair 573001234567

# Sin QR (bots sin pantalla o emparejamiento diferido)
cargo run -- --auth auth_bot --no-qr
```

Opciones: `--auth <carpeta>`, `--pair <teléfono>` (se descartan los caracteres que no sean dígitos), `--no-qr` y `--self-test`. Variables de entorno: `PAIR_NUMBER` (valor por defecto de `--pair`) y `NO_QR=1`. `--self-test` no abre ninguna conexión con WhatsApp, pero sí puede consultar la última versión de WA Web (espera máxima de 2,5 s) salvo que exista una caché de menos de 24 horas en `<carpeta>/wa_version.json`.

---

## 26. Solución de problemas

### Bad MAC / errores de descifrado

**Síntoma:** `Bad MAC`, `InvalidMac` o mensajes que no se pueden descifrar con un contacto concreto.

**Causas habituales:**

- Dos procesos usando la misma carpeta de sesión a la vez (cada cuenta necesita su propia carpeta y un único proceso).
- Haber borrado o restaurado archivos sueltos de la carpeta de sesión (`session-*`, `sender-key-*`, `creds.json`…) mientras hay chats activos. Borra la carpeta completa y vuelve a vincular, o no toques nada.
- Cerrar el proceso sin volcar las claves pendientes (modo write-behind). Llama a `auth.flush()` al desconectar y al apagar (sección 6).

La versión 0.2.0 corrige una carrera en la caché del almacén de claves que podía devolver sesiones viejas y provocar este error. Cuando un mensaje entrante no se puede descifrar, `MessagesRecvSocket` envía un recibo de reintento al remitente (`send_retry_request`) para que lo reenvíe con una sesión nueva. Si el problema se limita a un contacto, puedes descartar su sesión con `messages.signal_repository.delete_session(&[jid])`; se negociará otra en el siguiente intercambio.

### "Esperando el mensaje" en el teléfono del destinatario

Aparecía cuando un dispositivo pedía el reenvío de un mensaje (recibo `retry`) y no se le respondía. Desde 0.2.0 `MessagesRecvSocket` reenvía el mensaje original cifrado solo para el dispositivo que lo pide. Para que funcione:

- El despachador debe estar en marcha (`spawn_node_dispatcher`): es quien procesa los recibos.
- El mensaje debe seguir en la caché de enviados (`get_recent_sent_message`: 1000 mensajes o 15 minutos, solo en memoria; los mensajes enviados antes de un reinicio no se pueden reenviar).
- Hay un límite de 5 reenvíos por mensaje y dispositivo. Si se supera verás `[retry] giving up ...` o `[retry] skipping ...` en `stderr`.

### Sesión cerrada (401) o credenciales inválidas

`DisconnectReason::LoggedOut` (401) significa que el teléfono (o el servidor) cerró la sesión. No reconectes en bucle: borra la carpeta de sesión y vuelve a vincular. `UNAUTHORIZED_CODES` agrupa 401, 403 y 419. Otros códigos habituales: `ConnectionReplaced` (440, otra sesión abrió las mismas credenciales), `ConnectionLost` (408) y `ConnectionClosed` (428), tras los que sí conviene reconectar con *backoff*.

```rust
// Decidir si reconectar al recibir ConnectionState::Close
let codigo = update.last_disconnect.as_ref().and_then(|d| d.status_code);
let reconectar = codigo != Some(DisconnectReason::LoggedOut as u16);
println!("código {codigo:?}, reconectar: {reconectar}");
```

### `BadAck` con error 479 (`smax-invalid`)

El servidor rechazó la estructura del stanza enviado. Llega como `RecvEvent::BadAck { key, error }` con `error == "479"` (constante `SERVER_ERROR_SMAX_INVALID`). En este proyecto se debía a inyectar el nodo `<bot biz_bot="1"/>` en mensajes AI Rich; ya no se envía y el contenido viaja dentro del protobuf cifrado (sección 12). Si lo ves con nodos propios (`MessageRelayOptions::additional_nodes`), quita los nodos extra. Un `BadAck` en un grupo invalida además la caché de participantes, de modo que el siguiente envío la vuelve a pedir. El código `463` (`SERVER_ERROR_MESSAGE_ACCOUNT_RESTRICTION`) indica una restricción de la cuenta.

### Reinicio requerido (515)

Tras vincular un dispositivo nuevo, WhatsApp cierra el flujo con el código `DisconnectReason::RestartRequired` (515) y hay que abrir una conexión nueva con las credenciales ya guardadas. `baileys-rs` no reconecta por ti: guarda las credenciales en cada `SocketEvent::CredsUpdate`, reabre `use_multi_file_auth_state` y crea un `WaSocket` nuevo (el bucle de `examples/bot.rs` y de `src/main.rs` ya lo hace). Es normal ver este cierre una sola vez justo después de escanear el QR o introducir el código.

### `AppStateError::NoSyncKey` al archivar, fijar, silenciar o etiquetar

**Causa:** `my_app_state_key_id` aún no tiene valor. El teléfono envía las claves (`AppStateSyncKeyShare`) poco después de vincular y `MessagesRecvSocket` las guarda solo, así que verás este error si:

- Acabas de vincular y la clave todavía no ha llegado: espera unos segundos a `RecvEvent::Processed(CredsAppStateKeyUpdate(..))` o a un `SocketEvent::CredsUpdate` con `my_app_state_key_id`.
- Llamaste a `set_process_messages(false)`: el procesamiento automático está apagado (sección 17.1).
- No ejecutas `spawn_node_dispatcher`, o el mensaje de claves se perdió (sesión vinculada con una versión anterior): vuelve a vincular o pide las claves con `request_app_state_sync_keys`.
- No persistes `CredsUpdate`: tras reiniciar, `creds.json` no tiene la clave. Guarda siempre las credenciales en cada `CredsUpdate`.

### `RecvError::Lagged`

Un receptor `broadcast` fue más lento que los emisores y se perdieron `n` eventos (la capacidad de los canales es 8192, `DEFAULT_EVENT_CHANNEL_CAPACITY` y `RECV_EVENT_CHANNEL_CAPACITY`). **No es fatal:** registra el aviso y sigue leyendo. Solo `RecvError::Closed` significa que el emisor desapareció y que debes salir del bucle. Para evitarlo, no hagas trabajo pesado dentro del bucle (lanza una tarea por evento o usa una cola propia) y suscríbete antes de `start()` (sección 9).

### Uso alto de CPU o RAM

- Compila y ejecuta con `--release` (LTO completo); el perfil de depuración es mucho más lento.
- Ajusta el número de workers de `spawn_node_dispatcher` (16 en los ejemplos) y el tamaño de la caché de claves (`set_max_cache_entries`, 16 384 por defecto): sección 8.
- La sincronización de historial (`SocketConfig::sync_full_history`, `true` por defecto) genera mucha carga justo tras vincular; desactívala si no necesitas el historial. El procesamiento del historial recibido está además desactivado por defecto (`set_process_history(false)`).
- Si procesas todos los eventos en una sola tarea, el trabajo de tus manejadores puede acumularse; mide con el comando `.info` del bot de ejemplo (RAM actual, RAM pico, hilos).

### Compilación lenta o proceso terminado por falta de memoria (OOM)

El perfil `release` usa `lto = "fat"` y `codegen-units = 1`, que consume mucha RAM y tarda varios minutos en equipos de 2 núcleos. Opciones:

```bash
# Limitar el paralelismo de rustc a un solo trabajo
CARGO_BUILD_JOBS=1 cargo build --release

# Probar sin LTO completo (menos RAM; el binario resultante es algo menos optimizado)
CARGO_PROFILE_RELEASE_LTO=thin cargo build --release

# Durante el desarrollo, compila en modo depuración o solo comprueba
cargo check
```

También ayuda cerrar otras aplicaciones y añadir *swap*. No hace falta instalar `protoc`: `build.rs` compila `WAProto/WAProto.proto` con `protox`.

### Termux (Android)

- Instala las dependencias con `pkg install -y rust git pkg-config ffmpeg` (`ffmpeg` solo es necesario para miniaturas de vídeo y stickers).
- Compila fuera del almacenamiento compartido: `export CARGO_TARGET_DIR=$HOME/.cargo-target` evita la lentitud de E/S de `/sdcard`.
- En equipos con poca RAM usa `CARGO_BUILD_JOBS=1` y evita `--release` con LTO completo si el sistema mata el proceso.
- Las optimizaciones de CPU ARM64 (`+neon,+aes,+sha2,+crc`) se activan solo en `aarch64` mediante `.cargo/config.toml`.
- Android puede detener procesos en segundo plano: desactiva la optimización de batería para Termux y, si hace falta, usa `termux-wake-lock` para mantener el bot activo.

---

## 27. Desarrollo y pruebas

### Comandos de verificación

```bash
# Pruebas unitarias de la librería (133 pruebas)
cargo test --lib

# Lint estricto de la librería, el binario y todos los ejemplos
cargo clippy --all-targets -- -D warnings

# Compilar todos los objetivos (incluidos los ejemplos con los bloques del README)
cargo build --all-targets

# Autoprueba del binario principal (no abre conexión con WhatsApp)
cargo run -- --self-test
```

Compilar solo los bloques de código de este README:

```bash
cargo build --example readme_snippets_1 --example readme_snippets_2
```

Si `cargo` termina por falta de memoria, repite con `CARGO_BUILD_JOBS=1` (sección 26).

### Benchmark

El repositorio no incluye un objetivo `cargo bench`: las cifras del changelog (almacén de claves 226 → 31 µs por operación; 6400 operaciones concurrentes 1053 → 136 ms; el codec WABinary sin cambios) se midieron con un arnés temporal. Para reproducir una medición equivalente escribe una prueba temporal (por ejemplo, un `#[tokio::test]` en `src/Utils/use_multi_file_auth_state.rs`) y ejecútala en modo `release` con salida visible:

```bash
cargo test --release --lib nombre_de_tu_prueba -- --nocapture
```

El cuerpo de la medición es, en esencia:

```rust
let carpeta = std::env::temp_dir().join("bench_auth_state");
let auth = MultiFileAuthState::new(&carpeta).await?;
let inicio = Instant::now();
for i in 0..1000 {
    let id = format!("bench-{i}");
    auth.set_key_typed("session", &id, Some(&serde_json::json!({ "n": i })))
        .await?;
    let _leido: Option<serde_json::Value> = auth.get_key_typed("session", &id).await;
}
println!("{:?} por operación", inicio.elapsed() / 1000);
auth.flush().await?;
```

Anota siempre el hardware, el perfil y el número de repeticiones; los resultados del changelog son la mediana de 3 ejecuciones.

### Estructura del repositorio

```text
.
├── Cargo.toml              Paquete baileys-rs 0.2.0 (edición 2021, Apache-2.0)
├── build.rs                Compila WAProto/WAProto.proto con prost-build + protox
├── CHANGELOG.md            Historial de cambios
├── LICENSE / NOTICE        Apache-2.0 y atribución
├── .cargo/config.toml      Flags de CPU para aarch64
├── WAProto/                Definiciones Protobuf (WAProto.proto)
├── src/
│   ├── lib.rs              Declara los módulos públicos
│   ├── main.rs             Binario baileys-rs (bot de diagnóstico, --self-test)
│   ├── proto.rs            Incluye el código Protobuf generado por build.rs
│   ├── Defaults/           Versión de WA Web, timeouts, constantes, MediaType
│   ├── Types/              SocketConfig, eventos, mensajes, grupos, sync, negocio, mex
│   ├── Utils/              Cripto, Noise, multimedia, mensajes, app state, historial, AI Rich, auth state
│   ├── Signal/             Sesiones Signal 1:1, SenderKey (Group/), mapeo LID <-> PN
│   ├── Socket/             WaSocket, MessagesSocket, MessagesRecvSocket, grupos, comunidades,
│   │                       chats, app state, peer, newsletter, mex, business, usync, subbots, Client/
│   ├── WABinary/           Codec binario, constantes y utilidades de JID
│   ├── WAUSync/            Consultas USync y sus protocolos
│   └── WAM/                Codificador de telemetría WAM
└── examples/
    ├── quickstart.rs       Bot mínimo (sección 4)
    ├── bot.rs              Bot con reconexión y tarjetas AI Rich
    ├── aura_reed.rs        Bot modular (usa debug.rs, handler.rs y cmd/)
    └── readme_snippets_*.rs  Bloques del README comprobados por el compilador
```

### Cómo contribuir

1. Abre un issue describiendo el cambio (incluye la salida de `rustc --version` y la plataforma).
2. Mantén el código libre de advertencias: `cargo clippy --all-targets -- -D warnings` debe pasar.
3. Añade pruebas unitarias junto al código que cambies (`#[cfg(test)]`); `cargo test --lib` debe seguir en verde.
4. Si cambias la API pública, actualiza el bloque correspondiente del README **y** `examples/readme_snippets_*.rs`: el compilador comprueba que los ejemplos siguen siendo válidos.
5. Añade una entrada en `CHANGELOG.md`.

Para reportar errores, abre un issue en el repositorio e incluye el área afectada (`src/WABinary`, `src/Signal`, `src/Socket`, multimedia en `src/Utils/messages_media.rs`, generación de mensajes en `src/Utils/messages.rs`, `src/Utils/process_message.rs` o `src/WAM`), la salida de `RUST_BACKTRACE=1 cargo test --lib` o los registros relevantes, un fragmento mínimo reproducible y el tipo de chat (`@s.whatsapp.net`, `@g.us`, `@lid` o `@newsletter`).

---

## 28. Changelog, licencia y aviso legal

- **Changelog:** consulta [`CHANGELOG.md`](CHANGELOG.md) para la lista completa de cambios de la versión 0.2.0 (latencia, consumo, AI Rich y funciones de whatsmeow).
- **Licencia:** [Apache License 2.0](LICENSE). Consulta también el archivo [`NOTICE`](NOTICE): cualquier redistribución u obra derivada debe conservar la atribución que contiene.
- **Aviso legal:** `baileys-rs` es una implementación **independiente y no oficial**. No está afiliada, respaldada ni autorizada por WhatsApp LLC ni por Meta Platforms, Inc.; "WhatsApp" y "Meta" son marcas de sus respectivos propietarios.
- **Uso responsable:** automatizar cuentas de WhatsApp puede incumplir sus Términos de servicio y provocar la suspensión o el bloqueo permanente de los números utilizados. Úsala bajo tu propia responsabilidad, respeta los Términos de servicio y la privacidad de las personas, y no la utilices para spam, mensajes masivos o no solicitados, acoso ni ninguna actividad ilícita. Los autores no se hacen responsables de las consecuencias de su uso.
