# Changelog

## 0.2.0 — Optimización de latencia, consumo, AI Rich y funciones de whatsmeow

Trabajo realizado por un equipo de agentes: **Opus** (arquitecto: análisis, plan, decisiones críticas e integración), **Sonnet** (desarrollo) y **Haiku** (inventario, revisión de código, pruebas y benchmarks).

### Resultados medidos (benchmark, 3 ejecuciones, mediana)
| Métrica | Antes | Ahora | Cambio |
|---|---|---|---|
| Almacén de claves: set+get secuencial | 226 µs/op | 31 µs/op | −86 % |
| Almacén de claves: 6400 ops concurrentes (64 tareas) | 1053 ms | 136 ms | −87 % |
| Codec WABinary encode+decode | 8,4 µs/op | 8,6 µs/op | sin cambio (ruido) |

Además se eliminan viajes de red por mensaje: el IQ `w:g2` en cada envío a grupo (ahora en caché) y las escrituras síncronas a disco de cada sesión Signal en cada cifrado/descifrado.

### Latencia (envío / recepción)
- **Caché de metadatos de grupo** (`src/Socket/caches.rs`): los envíos a grupos ya no hacen un IQ `w:g2` por cada mensaje. TTL de 5 min, deduplicación de consultas simultáneas (single-flight) e invalidación automática con notificaciones `w:gp2`, con cambios locales (añadir/quitar participantes, salir, efímeros, comunidades) y ante `BadAck`. Se rellena también desde `group_metadata`.
- **Respuesta a recibos de reintento** (`messages_recv.rs`): antes se ignoraban y el destinatario se quedaba en *"Esperando el mensaje"*. Ahora se reenvía el mensaje original cifrado solo para el dispositivo que lo pide (como `handleRetryReceipt` de whatsmeow), en una tarea aparte para no retrasar el ACK. Protecciones: máximo 5 reenvíos por mensaje y dispositivo (contador local, no el que envía el par), deduplicación de reintentos en curso, verificación de chat (resolviendo LID↔PN) y de que el dispositivo pertenezca al destinatario, a nuestra cuenta o a un miembro del grupo.
- **Despachador de nodos ordenado y paralelo** (`MessagesRecvSocket::spawn_node_dispatcher`): reparte los nodos entrantes en N workers según el chat; mantiene el orden dentro de cada chat y procesa chats distintos en paralelo. Aísla pánicos por nodo.
- **Cifrado por dispositivo concurrente** (`encrypt_participant_nodes`, `assert_sessions`).
- **Sin clonar las credenciales en cada mensaje**: nuevo `WaSocket::me_jids()` (ligero) en las rutas calientes.
- **Bucles de eventos que ya no mueren con carga**: `RecvError::Lagged` se registra y se continúa (antes cerraba el bucle y forzaba reconexión). Capacidad de canales: 8192.
- **Keep-alive**: el ping ya no bloquea el bucle 60 s; se detectan conexiones muertas antes, con tolerancia de 2 pings perdidos.
- `sender-key-memory` solo se escribe cuando cambia; `me_msg` solo se construye en chats 1:1; la identidad del dispositivo se obtiene solo cuando hace falta.

### Consumo y velocidad (almacenamiento / Signal / Noise)
- **Persistencia write-behind** del almacén de claves (`use_multi_file_auth_state.rs`): `set_keys` actualiza la memoria al instante y un hilo agrupa las escrituras (cada 75 ms, un único `spawn_blocking`). Antes cada sesión Signal se escribía a disco de forma síncrona en cada cifrado/descifrado.
- **Durabilidad**: antes de enviar cada mensaje cifrado se fuerza un `flush()` agrupado, de modo que nunca sale un mensaje cuyo estado de ratchet no esté en disco. También se hace `flush()` al desconectar. Modo síncrono disponible (`MultiFileAuthStateOptions { write_behind: false, .. }`).
- **Corrección de carrera en la caché** que podía devolver sesiones viejas (→ *Bad MAC*).
- Caché de 16 384 entradas (antes 1024) con desalojo O(1) que nunca descarta cambios pendientes.
- Deserialización tipada por referencia (sin clonar `serde_json::Value` en cada carga).
- **Locks de Signal** con `KeyedMutex` con conteo de referencias (antes el mapa crecía para siempre) y por dirección resuelta (los alias PN/LID de una misma sesión ya no compiten).
- **Noise**: el *key schedule* AES-GCM se calcula una vez por sesión (antes por trama) y `decode_frame` ya no copia cada trama ni hace *drain* cuadrático.
- Cachés LID↔PN y de sesiones migradas acotadas.

### AI Rich (visualización)
- `AiRichBuilder` genera siempre `submessages` que reflejan el contenido además del JSON `unified_response`: los clientes que ignoran el JSON ya muestran el mensaje.
- Nuevos bloques: `add_text`, `add_code` (resaltado), `add_table`, `add_inline_image`, `add_grid_image`, `add_latex`, `add_map`, `add_reels`; HTML → texto plano de respaldo automático.
- `build_rich_response_message` delega en el builder (misma API).
- Envío con respaldo: `send_ai_rich_or_text`, `send_ai_rich_as_text`, `send_ai_rich_with_text_fallback`.
- Recepción: `extract_rich_text(&Message)` convierte los mensajes rich recibidos a texto legible (antes salían vacíos en los logs/handlers).
- El contexto "reenviado desde Meta AI" es **opcional** (`.forwarded_context(true)`), desactivado por defecto para no atribuir a Meta el contenido del bot.

### Funciones nuevas al estilo whatsmeow
- **App state**: `send_app_state_patch`, `fetch_app_state`, `resync_app_state`, `chat_modify`, `archive_chat`, `pin_chat`, `mute_chat`/`mute_chat_for`/`mute_chat_forever`, `star_messages`, `mark_chat_as_read`, `delete_message_for_me`, `clear_chat`, `delete_chat`, `label_chat`, `label_message` + builders `build_*_patch`.
- **Encuestas**: `encrypt_poll_vote`, `build_poll_vote_message`, `send_poll_vote`.
- **Leído**: `mark_read`, `read_messages` (respeta la privacidad de confirmaciones de lectura).
- **Peer / historial**: `send_peer_message`, `request_history_sync`, `request_placeholder_resend`, `request_app_state_sync_keys`.
- **Mensajes secretos**: `encrypt_reaction`/`decrypt_reaction`, `send_encrypted_reaction`, `encrypt_event_response`/`decrypt_enc_event_response`.
- **Enlaces/QR**: `get_contact_qr_link`, `resolve_contact_qr_link`, `resolve_business_message_link`.
- **Canales**: `newsletter_mark_viewed`, `get_subscribed_newsletters`, `get_newsletter_info_with_invite`.

### Limpieza
- Eliminados archivos basura de la raíz (`{`, `{}`, `tatus -s`).

### Procesamiento automático de mensajes y presencia (recepción)
- **`MessagesRecvSocket` ejecuta `process_message` automáticamente** tras el `MessageUpsert` (también en notificaciones de grupo con `message_stub_type`) para los mensajes que lo necesitan (protocolo, reacciones, respuestas a eventos, stubs; predicado `needs_processing`). Los resultados se emiten como el nuevo `RecvEvent::Processed(ProcessMessageEvent)` (sin duplicar `MessageUpsert`). Corrige que las funciones de app state (archivar, fijar, silenciar, destacar, etiquetas) fallaran con `AppStateError::NoSyncKey` porque las claves de `AppStateSyncKeyShare` nunca se procesaban, y que revocaciones, ediciones, reacciones, eventos de grupo e historial no se emitieran.
- Al recibir las claves de app state se actualiza `my_app_state_key_id` y se emite `SocketEvent::CredsUpdate` (persístelas).
- Nuevo `WaSocket::update_creds(|creds| ..)`: modifica las credenciales bajo el bloqueo, sincroniza `me_jids()` y emite `CredsUpdate`.
- Nuevos `MessagesRecvSocket::set_process_messages(bool)` (por defecto `true`) y `set_process_history(bool)` (por defecto `false`).
- Nuevo `RecvEvent::PresenceUpdate(PresenceUpdate)` para los nodos `presence` y `chatstate`.

### Notas
- Las funciones nuevas y el formato AI Rich se verificaron con pruebas unitarias (forma de nodos, cifrado ida y vuelta), no contra un teléfono real.
- `resync_app_state` no se ejecuta automáticamente; llámalo tras conectar si necesitas sincronizar chats.
