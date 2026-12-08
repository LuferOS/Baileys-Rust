//! Bloques de codigo de la parte 2 del README (secciones 13 a 28), comprobados por el compilador.
//! Cada bloque ```rust del README es el cuerpo de una funcion `snippet_<seccion>_<n>`.
//! No esta pensado para ejecutarse.
#![allow(
    unused_imports,
    unused_variables,
    unused_mut,
    dead_code,
    clippy::needless_return
)]

use baileys_rs::defaults::*;
use baileys_rs::proto::message::{ExtendedTextMessage, ImageMessage};
use baileys_rs::proto::sync_action_value::SyncActionMessage;
use baileys_rs::proto::Message;
use baileys_rs::signal::{LibSignalRepository, LidMappingStore};
use baileys_rs::socket::*;
use baileys_rs::types::*;
use baileys_rs::utils::*;
use baileys_rs::wa_binary::*;
use baileys_rs::wa_usync::{USyncQuery, USyncUser};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

type Res = Result<(), Box<dyn std::error::Error>>;

#[allow(dead_code)]
async fn snippet_13_1(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_13_2(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_13_3(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_13_4(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_13_5(messages: &MessagesSocket) -> Res {
    let grupo_jid = "120363000000000000@g.us";
    // Ajustar el TTL de la caché a 2 minutos y descartar la entrada de un grupo
    messages.set_group_cache_ttl(Duration::from_secs(120));
    messages.invalidate_group_cache(grupo_jid);
    Ok(())
}

#[allow(dead_code)]
async fn snippet_13_6(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_14_1(messages: &MessagesSocket, msg: &WaMessage) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_14_2(messages: &MessagesSocket, msg: &WaMessage) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_14_3(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_14_4(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_15_1(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_15_2(messages: &MessagesSocket, recv: &MessagesRecvSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_15_3(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_15_4(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_16_1(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_16_2(
    messages: &MessagesSocket,
    msg: &WaMessage,
    secreto: &[u8],
    opciones: &[String],
) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_16_3(
    messages: &MessagesSocket,
    msg: &WaMessage,
    target_key: &WaMessageKey,
    secreto: &[u8],
) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_17_1(recv: &MessagesRecvSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_17_1b(messages: &MessagesSocket, msg: &WaMessage) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_17_2(messages: &MessagesSocket, msg: &WaMessage) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_17_3(messages: &MessagesSocket, mas_antiguo: &WaMessageKey, ts_ms: i64) -> Res {
    // `mas_antiguo`: clave del mensaje más antiguo que conservas; `ts_ms`: su marca de tiempo en milisegundos
    let id = messages
        .request_history_sync(mas_antiguo, ts_ms, 50)
        .await?;
    println!("petición de historial enviada: {id}");

    // Recuperar mensajes que quedaron sin descifrar
    messages
        .request_placeholder_resend(std::slice::from_ref(mas_antiguo))
        .await?;
    Ok(())
}

#[allow(dead_code)]
async fn snippet_18_1(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_18_2(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_19_1(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_19_2(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_20_1(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_20_2(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_21_1(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_21_2(msg: &WaMessage) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_21_3(messages: &MessagesSocket) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_21_4(
    messages: &MessagesSocket,
    key: &WaMessageKey,
    media_key: &[u8],
    nodo: &BinaryNode,
) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_22_1(
    messages: &MessagesSocket,
    recv: &MessagesRecvSocket,
    evento: RecvEvent,
) -> Res {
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
    Ok(())
}

#[allow(dead_code)]
async fn snippet_26_1(update: &ConnectionUpdate) -> Res {
    // Decidir si reconectar al recibir ConnectionState::Close
    let codigo = update.last_disconnect.as_ref().and_then(|d| d.status_code);
    let reconectar = codigo != Some(DisconnectReason::LoggedOut as u16);
    println!("código {codigo:?}, reconectar: {reconectar}");
    Ok(())
}

#[allow(dead_code)]
async fn snippet_27_1() -> Res {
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
    Ok(())
}

fn main() {}
