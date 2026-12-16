use std::borrow::Cow;
use std::collections::HashMap;
use std::env;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use dashmap::DashMap;
use msedge_tts::tts::client::connect as edge_tts_connect;
use msedge_tts::tts::SpeechConfig;
use poise::serenity_prelude as serenity;
use regex::Regex;
use serenity::{ChannelId, GuildId, Message, MessageType, UserId};
use songbird::input::HttpRequest;
use songbird::{Event, EventContext, EventHandler as VoiceEventHandler, SerenityInit, TrackEvent};

type Error = Box<dyn std::error::Error + Send + Sync>;
type Context<'a> = poise::Context<'a, Data, Error>;

#[derive(Clone, Debug)]
struct EstadoServidor {
    canal_voz: ChannelId,
    canal_texto: ChannelId,
    ultimo_hablante: Option<(UserId, Instant)>,
}

const COOLDOWN_NOMBRE_AUTOR: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, poise::ChoiceParameter)]
enum VozPreferida {
    #[name = "Dalia (Español MX)"]
    Dalia,
    #[name = "Jorge (Español MX)"]
    Jorge,
    #[name = "Alvaro (Español ES)"]
    Alvaro,
    #[name = "Elvira (Español ES)"]
    Elvira,
    #[name = "Alonso (Español US)"]
    Alonso,
    #[name = "Paloma (Español US)"]
    Paloma,
    #[name = "Ryan (Inglés UK)"]
    Ryan,
    #[name = "Jenny (Inglés US)"]
    Jenny,
    #[name = "google (Google Translate TTS Español)"]
    Google,
}

impl Default for VozPreferida {
    fn default() -> Self {
        Self::Dalia
    }
}

impl VozPreferida {
    fn api_name(self) -> &'static str {
        match self {
            Self::Dalia => "es-MX-DaliaNeural",
            Self::Jorge => "es-MX-JorgeNeural",
            Self::Alvaro => "es-ES-AlvaroNeural",
            Self::Elvira => "es-ES-ElviraNeural",
            Self::Alonso => "es-US-AlonsoNeural",
            Self::Paloma => "es-US-PalomaNeural",
            Self::Ryan => "en-GB-RyanNeural",
            Self::Jenny => "en-US-JennyNeural",
            Self::Google => "google",
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            Self::Dalia => "Dalia (es-MX-DaliaNeural)",
            Self::Jorge => "Jorge (es-MX-JorgeNeural)",
            Self::Alvaro => "Alvaro (es-ES-AlvaroNeural)",
            Self::Elvira => "Elvira (es-ES-ElviraNeural)",
            Self::Alonso => "Alonso (es-US-AlonsoNeural)",
            Self::Paloma => "Paloma (es-US-PalomaNeural)",
            Self::Ryan => "Ryan (en-GB-RyanNeural)",
            Self::Jenny => "Jenny (en-US-JennyNeural)",
            Self::Google => "google",
        }
    }
}

struct TrackErrorNotifier;

#[serenity::async_trait]
impl VoiceEventHandler for TrackErrorNotifier {
    async fn act(&self, ctx: &EventContext<'_>) -> Option<Event> {
        if let EventContext::Track(track_list) = ctx {
            for (state, handle) in *track_list {
                eprintln!(
                    "[TTS] Error reproduciendo pista {:?}: {:?}",
                    handle.uuid(),
                    state.playing
                );
            }
        }
        None
    }
}

struct Data {
    estado_servidores: DashMap<GuildId, EstadoServidor>,
    voces_usuarios: DashMap<UserId, VozPreferida>,
    http_client: reqwest::Client,
}

impl Data {
    fn new() -> Self {
        Self {
            estado_servidores: DashMap::new(),
            voces_usuarios: DashMap::new(),
            http_client: reqwest::Client::new(),
        }
    }

    fn voz_de_usuario(&self, user_id: UserId) -> VozPreferida {
        self.voces_usuarios
            .get(&user_id)
            .map(|v| *v)
            .unwrap_or_default()
    }
}

fn regex_url() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"https?://[^\s<>]+").expect("regex_url válida")
    })
}

fn regex_custom_emoji() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"<a?:([a-zA-Z0-9_]+):\d+>").expect("regex_custom_emoji válida")
    })
}

fn regex_mencion_usuario() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"<@!?(\d+)>").expect("regex_mencion_usuario válida")
    })
}

fn regex_mencion_canal() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"<#\d+>").expect("regex_mencion_canal válida")
    })
}

fn regex_mencion_rol() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"<@&\d+>").expect("regex_mencion_rol válida")
    })
}

fn diccionario_emojis_es() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        HashMap::from([
            ("😂", "cara llorando de risa"),
            ("🤣", "cara revolcándose de la risa"),
            ("❤️", "corazón rojo"),
            ("❤", "corazón rojo"),
            ("💔", "corazón roto"),
            ("🔥", "fuego"),
            ("👍", "pulgar arriba"),
            ("👎", "pulgar abajo"),
            ("😭", "cara llorando fuerte"),
            ("😢", "cara llorando"),
            ("😍", "cara con ojos de corazón"),
            ("🥰", "cara sonriente con corazones"),
            ("😊", "cara sonriente"),
            ("😁", "cara radiante con ojos sonrientes"),
            ("😄", "cara muy feliz"),
            ("😅", "cara sonriente con sudor frío"),
            ("😉", "cara guiñando un ojo"),
            ("😎", "cara con lentes de sol"),
            ("🥳", "cara de fiesta"),
            ("🥺", "cara de súplica"),
            ("🤔", "cara pensativa"),
            ("😡", "cara muy enojada"),
            ("🤬", "cara con símbolos en la boca"),
            ("😱", "cara gritando de miedo"),
            ("💀", "calavera"),
            ("🤡", "cara de payaso"),
            ("💩", "caca sonriente"),
            ("🙏", "manos en oración"),
            ("👏", "manos aplaudiendo"),
            ("🎉", "confeti de fiesta"),
            ("✨", "chispas"),
            ("👀", "ojos mirando"),
            ("💯", "cien puntos"),
            ("🥶", "cara congelada"),
            ("🥵", "cara acalorada"),
            ("😴", "cara durmiendo"),
            ("🤗", "cara abrazando"),
            ("🫡", "cara haciendo saludo"),
            ("🫶", "manos formando corazón"),
            ("⭐", "estrella"),
            ("🌟", "estrella brillante"),
        ])
    })
}

fn nombre_emoji_unicode(emoji_str: &str) -> Option<String> {
    if let Some(&nombre_es) = diccionario_emojis_es().get(emoji_str) {
        return Some(nombre_es.to_string());
    }
    emojis::get(emoji_str).map(|e| e.name().to_string())
}

fn reemplazar_emojis_unicode(texto: &str) -> String {
    let mut resultado = String::with_capacity(texto.len());
    let mut chars_restantes = texto;

    while !chars_restantes.is_empty() {
        let mut encontrado = None;

        // Buscamos el prefijo más largo que coincida con un emoji Unicode conocido
        // (máximo ~32 bytes para secuencias ZWJ o tonos de piel).
        let max_bytes = chars_restantes
            .char_indices()
            .nth(10)
            .map(|(idx, _)| idx)
            .unwrap_or(chars_restantes.len());
        let ventana = &chars_restantes[..max_bytes];

        for (byte_idx, ch) in ventana.char_indices().rev() {
            let end = byte_idx + ch.len_utf8();
            let candidato = &ventana[..end];
            if let Some(nombre) = nombre_emoji_unicode(candidato) {
                encontrado = Some((end, nombre));
                break;
            }
        }

        if let Some((len, nombre)) = encontrado {
            if !resultado.ends_with(' ') && !resultado.is_empty() {
                resultado.push(' ');
            }
            resultado.push_str("emoji ");
            resultado.push_str(&nombre);
            resultado.push(' ');
            chars_restantes = &chars_restantes[len..];
        } else if let Some(ch) = chars_restantes.chars().next() {
            resultado.push(ch);
            chars_restantes = &chars_restantes[ch.len_utf8()..];
        }
    }

    resultado
}

fn normalizar_espacios(texto: &str) -> String {
    texto.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn escapar_xml(texto: &str) -> String {
    texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

async fn sintetizar_edge_tts(voz: VozPreferida, texto: String) -> Result<Vec<u8>, Error> {
    let voice_name = voz.api_name().to_owned();
    let texto_xml = escapar_xml(&texto);

    let bytes = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, Error> {
        let config = SpeechConfig {
            voice_name,
            audio_format: "audio-24khz-48kbitrate-mono-mp3".to_owned(),
            pitch: 0,
            rate: 0,
            volume: 0,
        };
        let mut tts = edge_tts_connect()?;
        let audio = tts.synthesize(&texto_xml, &config)?;
        Ok(audio.audio_bytes)
    })
    .await??;

    Ok(bytes)
}

async fn encolar_tts(
    serenity_ctx: &serenity::Context,
    http_client: &reqwest::Client,
    guild_id: GuildId,
    voz: VozPreferida,
    texto: String,
) -> Result<(), Error> {
    let texto_limpio = normalizar_espacios(&texto);
    if texto_limpio.is_empty() {
        return Ok(());
    }

    let manager = songbird::get(serenity_ctx)
        .await
        .ok_or("Songbird no está inicializado en el cliente")?;

    let handler_lock = match manager.get(guild_id) {
        Some(h) => h,
        None => return Ok(()),
    };

    if voz == VozPreferida::Google {
        let texto_codificado = urlencoding::encode(&texto_limpio);
        let url = format!(
            "https://translate.google.com/translate_tts?ie=UTF-8&tl=es&client=tw-ob&q={}",
            texto_codificado
        );
        let fuente = HttpRequest::new(http_client.clone(), url);
        let mut handler = handler_lock.lock().await;
        handler.enqueue_input(fuente.into()).await;
    } else {
        let audio_bytes = sintetizar_edge_tts(voz, texto_limpio).await?;
        if audio_bytes.is_empty() {
            return Err("Edge TTS devolvió audio vacío".into());
        }
        let mut handler = handler_lock.lock().await;
        handler.enqueue_input(audio_bytes.into()).await;
    }

    Ok(())
}

fn obtener_nombre_autor(cache: &serenity::Cache, msg: &Message) -> String {
    if let Some(nick) = msg.member.as_ref().and_then(|m| m.nick.as_deref()) {
        return nick.to_string();
    }
    if let Some(guild_id) = msg.guild_id {
        if let Some(guild) = cache.guild(guild_id) {
            if let Some(nick) = guild
                .members
                .get(&msg.author.id)
                .and_then(|m| m.nick.as_deref())
            {
                return nick.to_string();
            }
        }
    }
    if let Some(global) = msg.author.global_name.as_deref() {
        return global.to_string();
    }
    msg.author.name.clone()
}

fn tipo_adjunto_texto(msg: &Message) -> Option<&'static str> {
    let adjunto = msg.attachments.first()?;
    let tipo = match adjunto.content_type.as_deref() {
        Some(ct) if ct.starts_with("image/") => "una imagen",
        Some(ct) if ct.starts_with("video/") => "un video",
        Some(ct) if ct.starts_with("audio/") => "un audio",
        _ => "un archivo",
    };
    Some(tipo)
}

pub fn formatear_mensaje_tts(autor: &str, msg: &Message, incluir_autor: bool) -> Option<String> {
    // 1. Stickers
    if let Some(sticker) = msg.sticker_items.first() {
        return Some(if incluir_autor {
            format!("{} envió el sticker {}", autor, sticker.name)
        } else {
            format!("Envió el sticker {}", sticker.name)
        });
    }

    let contenido_original = msg.content.trim();
    let adjunto = tipo_adjunto_texto(msg);

    // 2. Mensaje vacío sin adjuntos
    if contenido_original.is_empty() {
        return adjunto.map(|tipo| {
            if incluir_autor {
                format!("{} envió {}", autor, tipo)
            } else {
                format!("Envió {}", tipo)
            }
        });
    }

    // 3. Caso especial: mensaje es únicamente un emoji Unicode
    if adjunto.is_none() {
        if let Some(nombre_emoji) = nombre_emoji_unicode(contenido_original) {
            return Some(if incluir_autor {
                format!("{} envió el emoji {}", autor, nombre_emoji)
            } else {
                format!("Envió el emoji {}", nombre_emoji)
            });
        }
    }

    // 4. Caso especial: mensaje es únicamente un emoji personalizado de Discord
    if adjunto.is_none() {
        if let Some(caps) = regex_custom_emoji().captures(contenido_original) {
            if let Some(full) = caps.get(0) {
                if full.as_str() == contenido_original {
                    let nombre = caps
                        .get(1)
                        .map(|m| m.as_str().replace('_', " "))
                        .unwrap_or_default();
                    return Some(if incluir_autor {
                        format!("{} envió el emoji {}", autor, nombre)
                    } else {
                        format!("Envió el emoji {}", nombre)
                    });
                }
            }
        }
    }

    // 5. Caso especial: mensaje es únicamente una URL
    if adjunto.is_none() {
        if let Some(m) = regex_url().find(contenido_original) {
            if m.as_str() == contenido_original {
                return Some(if incluir_autor {
                    format!("{} envió un enlace", autor)
                } else {
                    "Envió un enlace".to_string()
                });
            }
        }
    }

    // 6. Transformación general del contenido
    // 6a. Menciones de usuarios
    let con_menciones_usuario =
        regex_mencion_usuario().replace_all(contenido_original, |caps: &regex::Captures<'_>| {
            let id_num: Option<u64> = caps.get(1).and_then(|m| m.as_str().parse().ok());
            if let Some(id) = id_num {
                let target_id = UserId::new(id);
                if let Some(user) = msg.mentions.iter().find(|u| u.id == target_id) {
                    let nombre = user
                        .global_name
                        .as_deref()
                        .unwrap_or(&user.name);
                    return Cow::Owned(nombre.to_string());
                }
            }
            Cow::Borrowed("alguien")
        });

    // 6b. Menciones de canales y roles
    let con_menciones_canal =
        regex_mencion_canal().replace_all(&con_menciones_usuario, "un canal");
    let con_menciones_rol =
        regex_mencion_rol().replace_all(&con_menciones_canal, "un rol");

    // 6c. URLs dentro del texto
    let con_urls = regex_url().replace_all(&con_menciones_rol, "un enlace");

    // 6d. Emojis personalizados de Discord
    let con_custom_emojis =
        regex_custom_emoji().replace_all(&con_urls, |caps: &regex::Captures<'_>| {
            let nombre = caps
                .get(1)
                .map(|m| m.as_str().replace('_', " "))
                .unwrap_or_default();
            format!(" emoji {} ", nombre)
        });

    // 6e. Emojis Unicode inline
    let con_unicode_emojis = reemplazar_emojis_unicode(&con_custom_emojis);
    let texto_final = normalizar_espacios(&con_unicode_emojis);

    if texto_final.is_empty() {
        return adjunto.map(|tipo| {
            if incluir_autor {
                format!("{} envió {}", autor, tipo)
            } else {
                format!("Envió {}", tipo)
            }
        });
    }

    match adjunto {
        Some(tipo) => Some(if incluir_autor {
            format!("{} envió {} y dice: {}", autor, tipo, texto_final)
        } else {
            format!("Envió {} y dice: {}", tipo, texto_final)
        }),
        None => Some(if incluir_autor {
            format!("{} dice: {}", autor, texto_final)
        } else {
            texto_final
        }),
    }
}

/// Conecta el bot a un canal de voz y vincula el chat para lectura automática.
#[poise::command(slash_command, guild_only)]
async fn conectar(
    ctx: Context<'_>,
    #[description = "Canal de voz al que conectarse (opcional)"]
    #[channel_types("Voice", "Stage")]
    canal_voz: Option<serenity::Channel>,
) -> Result<(), Error> {
    ctx.defer().await?;

    let guild_id = match ctx.guild_id() {
        Some(id) => id,
        None => {
            ctx.say("Este comando solo funciona en servidores.").await?;
            return Ok(());
        }
    };

    let canal_objetivo: Option<ChannelId> = match canal_voz {
        Some(ch) => Some(ch.id()),
        None => ctx.guild().and_then(|g| {
            g.voice_states
                .get(&ctx.author().id)
                .and_then(|vs| vs.channel_id)
        }),
    };

    let voice_channel_id = match canal_objetivo {
        Some(id) => id,
        None => {
            ctx.send(
                poise::CreateReply::default()
                    .content("Debes estar en un canal de voz o especificar uno.")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    };

    let manager = match songbird::get(ctx.serenity_context()).await {
        Some(m) => m,
        None => {
            ctx.say("Error interno: Songbird no está disponible.").await?;
            return Ok(());
        }
    };

    match manager.join(guild_id, voice_channel_id).await {
        Ok(handler_lock) => {
            {
                let mut handler = handler_lock.lock().await;
                handler.add_global_event(TrackEvent::Error.into(), TrackErrorNotifier);
            }
            let texto_channel_id = ctx.channel_id();
            ctx.data().estado_servidores.insert(
                guild_id,
                EstadoServidor {
                    canal_voz: voice_channel_id,
                    canal_texto: texto_channel_id,
                    ultimo_hablante: None,
                },
            );
            ctx.say(format!(
                "Conectado a <#{}>. Leeré los mensajes de <#{}> y del chat del canal de voz.",
                voice_channel_id, texto_channel_id
            ))
            .await?;
        }
        Err(err) => {
            ctx.say(format!("No pude conectarme al canal de voz: {}", err))
                .await?;
        }
    }

    Ok(())
}

/// Desconecta el bot del canal de voz y detiene la lectura automática.
#[poise::command(slash_command, guild_only)]
async fn desconectar(ctx: Context<'_>) -> Result<(), Error> {
    ctx.defer().await?;

    let guild_id = match ctx.guild_id() {
        Some(id) => id,
        None => {
            ctx.say("Este comando solo funciona en servidores.").await?;
            return Ok(());
        }
    };

    ctx.data().estado_servidores.remove(&guild_id);

    if let Some(manager) = songbird::get(ctx.serenity_context()).await {
        if let Some(handler_lock) = manager.get(guild_id) {
            let handler = handler_lock.lock().await;
            handler.queue().stop();
        }
        if let Err(err) = manager.remove(guild_id).await {
            ctx.say(format!("Error al desconectar: {}", err)).await?;
            return Ok(());
        }
    }

    ctx.say("Desconectado del canal de voz y cola de audio limpiada.")
        .await?;
    Ok(())
}

/// Elige tu voz preferida para el TTS.
#[poise::command(slash_command, guild_only)]
async fn voz(
    ctx: Context<'_>,
    #[description = "Selecciona la voz para tus mensajes"] nombre: VozPreferida,
) -> Result<(), Error> {
    ctx.data().voces_usuarios.insert(ctx.author().id, nombre);
    ctx.send(
        poise::CreateReply::default()
            .content(format!(
                "Tu voz preferida ahora es **{}**.",
                nombre.display_name()
            ))
            .ephemeral(true),
    )
    .await?;
    Ok(())
}

/// Lee inmediatamente un texto en el canal de voz usando tu voz preferida.
#[poise::command(slash_command, guild_only)]
async fn decir(
    ctx: Context<'_>,
    #[description = "Texto a reproducir en el canal de voz"] texto: String,
) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;

    let guild_id = match ctx.guild_id() {
        Some(id) => id,
        None => {
            ctx.say("Este comando solo funciona en servidores.").await?;
            return Ok(());
        }
    };

    let conectado = match songbird::get(ctx.serenity_context()).await {
        Some(manager) => manager.get(guild_id).is_some(),
        None => false,
    };

    if !conectado {
        ctx.send(
            poise::CreateReply::default()
                .content("No estoy conectado a ningún canal de voz. Usa `/conectar` primero.")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }

    let voz = ctx.data().voz_de_usuario(ctx.author().id);
    if let Err(err) = encolar_tts(
        ctx.serenity_context(),
        &ctx.data().http_client,
        guild_id,
        voz,
        texto,
    )
    .await
    {
        ctx.send(
            poise::CreateReply::default()
                .content(format!("No se pudo reproducir el audio: {}", err))
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }

    ctx.send(
        poise::CreateReply::default()
            .content("Mensaje enviado a la cola de voz.")
            .ephemeral(true),
    )
    .await?;
    Ok(())
}

async fn event_handler(
    ctx: &serenity::Context,
    event: &serenity::FullEvent,
    _framework: poise::FrameworkContext<'_, Data, Error>,
    data: &Data,
) -> Result<(), Error> {
    if let serenity::FullEvent::Message { new_message: msg } = event {
        if msg.author.bot || msg.webhook_id.is_some() {
            return Ok(());
        }
        if msg.kind != MessageType::Regular && msg.kind != MessageType::InlineReply {
            return Ok(());
        }

        let guild_id = match msg.guild_id {
            Some(id) => id,
            None => return Ok(()),
        };

        let incluir_autor = match data.estado_servidores.get_mut(&guild_id) {
            Some(mut estado) => {
                let vinculado =
                    msg.channel_id == estado.canal_texto || msg.channel_id == estado.canal_voz;
                if !vinculado {
                    return Ok(());
                }

                let ahora = Instant::now();
                let debe_leer_autor = match estado.ultimo_hablante {
                    Some((ultimo_id, momento))
                        if ultimo_id == msg.author.id
                            && ahora.duration_since(momento) < COOLDOWN_NOMBRE_AUTOR =>
                    {
                        false
                    }
                    _ => true,
                };
                estado.ultimo_hablante = Some((msg.author.id, ahora));
                debe_leer_autor
            }
            None => return Ok(()),
        };

        let autor = obtener_nombre_autor(&ctx.cache, msg);
        if let Some(texto_tts) = formatear_mensaje_tts(&autor, msg, incluir_autor) {
            let voz = data.voz_de_usuario(msg.author.id);
            if let Err(err) =
                encolar_tts(ctx, &data.http_client, guild_id, voz, texto_tts).await
            {
                eprintln!("[TTS] Error encolando audio en guild {}: {}", guild_id, err);
            }
        }
    }

    Ok(())
}

#[tokio::main]
async fn main() {
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("instalar CryptoProvider");

    let _ = dotenvy::dotenv();

    let token = match env::var("DISCORD_TOKEN") {
        Ok(t) if !t.trim().is_empty() => t,
        _ => {
            eprintln!("Error: define DISCORD_TOKEN en el entorno o en el archivo .env");
            std::process::exit(1);
        }
    };

    let intents = serenity::GatewayIntents::GUILDS
        | serenity::GatewayIntents::GUILD_VOICE_STATES
        | serenity::GatewayIntents::GUILD_MESSAGES
        | serenity::GatewayIntents::MESSAGE_CONTENT;

    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            commands: vec![conectar(), desconectar(), voz(), decir()],
            event_handler: |ctx, event, framework, data| {
                Box::pin(event_handler(ctx, event, framework, data))
            },
            ..Default::default()
        })
        .setup(|ctx, _ready, framework| {
            Box::pin(async move {
                poise::builtins::register_globally(ctx, &framework.options().commands).await?;
                println!("RusTTS conectado y slash commands registrados.");
                Ok(Data::new())
            })
        })
        .build();

    let client = serenity::ClientBuilder::new(token, intents)
        .framework(framework)
        .register_songbird()
        .await;

    match client {
        Ok(mut c) => {
            if let Err(err) = c.start().await {
                eprintln!("Error en el cliente de Discord: {}", err);
                std::process::exit(1);
            }
        }
        Err(err) => {
            eprintln!("No se pudo crear el cliente de Discord: {}", err);
            std::process::exit(1);
        }
    }
}
