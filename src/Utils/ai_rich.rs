use super::ai_rich_render::*;
use crate::proto::ai_rich_response_content_items_metadata::{
    ai_rich_response_content_item_metadata::AIRichResponseContentItem,
    AiRichResponseContentItemMetadata, AiRichResponseReelItem,
};
use crate::proto::ai_rich_response_latex_metadata::AiRichResponseLatexExpression;
use crate::proto::ai_rich_response_map_metadata::AiRichResponseMapAnnotation;
use crate::proto::ai_rich_response_table_metadata::AiRichResponseTableRow;
use crate::proto::message::FutureProofMessage;
use crate::proto::{
    AiRichResponseCodeMetadata, AiRichResponseContentItemsMetadata,
    AiRichResponseGridImageMetadata, AiRichResponseImageUrl, AiRichResponseInlineImageMetadata,
    AiRichResponseLatexMetadata, AiRichResponseMapMetadata, AiRichResponseMessage,
    AiRichResponseSubMessage, AiRichResponseTableMetadata, AiRichResponseUnifiedResponse,
    BotMessageSharingInfo, BotMetadata, ContextInfo, DeviceListMetadata, ForwardedAiBotMessageInfo,
    Message, MessageContextInfo,
};
use rand::{rngs::OsRng, RngCore};
use serde_json::{json, Value};

pub const DEFAULT_AI_BOT_JID: &str = "13135550002@s.whatsapp.net";
/// Bot JID used in `forwardedAiBotMessageInfo` (same one real Meta AI forwards carry).
pub const DEFAULT_AI_FORWARDED_BOT_JID: &str = "867051314767696@bot";
const AI_RICH_TYPE_STANDARD: i32 = 1;
const FORWARD_ORIGIN_META_AI: i32 = 4;

fn random_bytes_32() -> Vec<u8> {
    let mut bytes = vec![0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

fn random_uuid_v4() -> String {
    let mut b = [0u8; 16];
    OsRng.fill_bytes(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

/// Pin shown on an AI rich map.
#[derive(Debug, Clone, Default)]
pub struct AiRichMapPin {
    pub latitude: f64,
    pub longitude: f64,
    pub title: String,
    pub body: String,
}

/// Reel / video card for [`AiRichBuilder::add_reels`].
#[derive(Debug, Clone, Default)]
pub struct AiRichReel {
    pub title: String,
    pub profile_icon_url: String,
    pub thumbnail_url: String,
    pub video_url: String,
}

#[derive(Debug, Clone)]
struct AutoSub {
    /// true when the submessage is only the plain-text fallback of an HTML
    /// section (dropped when the user supplied explicit fallback text).
    html_fallback: bool,
    sub: AiRichResponseSubMessage,
}

#[derive(Debug, Clone)]
pub struct AiRichBuilder {
    title: Option<String>,
    footer: Option<String>,
    disclaimer: String,
    bot_jid: String,
    persona_id: Option<String>,
    response_id: Option<String>,
    sections: Vec<Value>,
    embedded_screens: Vec<Value>,
    submessages: Vec<AiRichResponseSubMessage>,
    auto_subs: Vec<AutoSub>,
    wrap_bot_forwarded: bool,
    unified_primitives: bool,
    forwarded_context: bool,
    forwarded_bot_jid: String,
}

impl Default for AiRichBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl AiRichBuilder {
    pub fn new() -> Self {
        Self {
            title: None,
            footer: None,
            disclaimer: String::new(),
            bot_jid: DEFAULT_AI_BOT_JID.to_string(),
            persona_id: None,
            response_id: None,
            sections: Vec::with_capacity(2),
            embedded_screens: Vec::new(),
            submessages: Vec::new(),
            auto_subs: Vec::new(),
            wrap_bot_forwarded: true,
            unified_primitives: true,
            forwarded_context: false,
            forwarded_bot_jid: DEFAULT_AI_FORWARDED_BOT_JID.to_string(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn footer(mut self, footer: impl Into<String>) -> Self {
        self.footer = Some(footer.into());
        self
    }

    pub fn disclaimer(mut self, disclaimer: impl Into<String>) -> Self {
        self.disclaimer = disclaimer.into();
        self
    }

    pub fn bot_jid(mut self, bot_jid: impl Into<String>) -> Self {
        self.bot_jid = bot_jid.into();
        self
    }

    pub fn persona_id(mut self, persona_id: impl Into<String>) -> Self {
        self.persona_id = Some(persona_id.into());
        self
    }

    pub fn response_id(mut self, response_id: impl Into<String>) -> Self {
        self.response_id = Some(response_id.into());
        self
    }

    pub fn wrap_bot_forwarded(mut self, wrap: bool) -> Self {
        self.wrap_bot_forwarded = wrap;
        self
    }

    /// Emit the GenAI-specific primitives (code / table) in `unified_response`
    /// in addition to the submessages. Default: true.
    pub fn unified_primitives(mut self, enabled: bool) -> Self {
        self.unified_primitives = enabled;
        self
    }

    /// Opt-in: attach the Meta-AI-forward `ContextInfo` (`forwardedAiBotMessageInfo`,
    /// `forwardOrigin = META_AI`, forwarding score 1). Clients may then label the
    /// card as forwarded from Meta AI, so it is off by default to avoid
    /// attributing your bot's content to Meta. Default: false.
    pub fn forwarded_context(mut self, enabled: bool) -> Self {
        self.forwarded_context = enabled;
        self
    }

    pub fn forwarded_bot_jid(mut self, jid: impl Into<String>) -> Self {
        self.forwarded_bot_jid = jid.into();
        self
    }

    /// Explicit plain-text submessage. When at least one is given, the
    /// automatic text fallback of HTML sections is not generated.
    pub fn add_fallback_text(mut self, text: impl Into<String>) -> Self {
        self.submessages.push(text_sub(text.into()));
        self
    }

    fn push_block(
        mut self,
        section: Option<Value>,
        sub: AiRichResponseSubMessage,
        html_fallback: bool,
    ) -> Self {
        if let Some(sec) = section {
            self.sections.push(sec);
        }
        self.auto_subs.push(AutoSub { html_fallback, sub });
        self
    }

    /// Markdown text block (unified markdown primitive + TEXT submessage).
    pub fn add_text(self, text: impl Into<String>) -> Self {
        self.add_markdown_section(text)
    }

    pub fn add_markdown_section(self, text: impl Into<String>) -> Self {
        let text = text.into();
        let sec = markdown_section(&text);
        self.push_block(Some(sec), text_sub(text), false)
    }

    /// Code block with simple keyword/string/number/comment highlighting.
    pub fn add_code(self, language: impl Into<String>, code: impl Into<String>) -> Self {
        let language = language.into();
        let code = code.into();
        let tokens = tokenize_code(&language, &code);
        let sec = if self.unified_primitives {
            Some(unified_section(json!({
                "__typename": "GenAICodeUXPrimitive",
                "language": language,
                "code_blocks": tokens.iter().map(|(t, c)| json!({
                    "content": c,
                    "type": highlight_type_name(*t),
                })).collect::<Vec<_>>()
            })))
        } else {
            Some(markdown_section(&format!("```{}\n{}\n```", language, code)))
        };
        let sub = AiRichResponseSubMessage {
            message_type: Some(AI_RICH_SUB_CODE),
            code_metadata: Some(AiRichResponseCodeMetadata {
                code_language: Some(language),
                code_blocks: highlight_code_blocks_from(tokens),
            }),
            ..Default::default()
        };
        self.push_block(sec, sub, false)
    }

    /// Table. `headers` may be empty (no heading row).
    pub fn add_table(
        self,
        title: Option<String>,
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    ) -> Self {
        let mut all: Vec<(bool, Vec<String>)> = Vec::with_capacity(rows.len() + 1);
        if !headers.is_empty() {
            all.push((true, headers));
        }
        all.extend(rows.into_iter().map(|r| (false, r)));
        let sec = if self.unified_primitives {
            Some(unified_section(json!({
                "__typename": "GenATableUXPrimitive",
                "rows": all.iter().map(|(h, c)| json!({"is_header": h, "cells": c})).collect::<Vec<_>>()
            })))
        } else {
            let plain: Vec<Vec<String>> = all.iter().map(|r| r.1.clone()).collect();
            Some(markdown_section(&render_table_text(
                &plain,
                all.first().is_some_and(|r| r.0),
            )))
        };
        let sub = AiRichResponseSubMessage {
            message_type: Some(AI_RICH_SUB_TABLE),
            table_metadata: Some(AiRichResponseTableMetadata {
                title,
                rows: all
                    .into_iter()
                    .map(|(h, items)| AiRichResponseTableRow {
                        items,
                        is_heading: Some(h),
                    })
                    .collect(),
            }),
            ..Default::default()
        };
        self.push_block(sec, sub, false)
    }

    /// Inline image (centered). `url` is used for both preview and high-res.
    pub fn add_inline_image(self, url: impl Into<String>, text: impl Into<String>) -> Self {
        self.add_inline_image_with_link(url, text, None::<String>)
    }

    pub fn add_inline_image_with_link(
        self,
        url: impl Into<String>,
        text: impl Into<String>,
        tap_link_url: Option<impl Into<String>>,
    ) -> Self {
        let url = url.into();
        let text = text.into();
        let sec = markdown_section(format!("{}\n{}", text, url).trim());
        let sub = AiRichResponseSubMessage {
            message_type: Some(AI_RICH_SUB_INLINE_IMAGE),
            image_metadata: Some(AiRichResponseInlineImageMetadata {
                image_url: Some(image_url(&url)),
                image_text: Some(text),
                alignment: Some(2),
                tap_link_url: tap_link_url.map(Into::into),
            }),
            ..Default::default()
        };
        self.push_block(Some(sec), sub, false)
    }

    /// Grid of images.
    pub fn add_grid_image(self, urls: Vec<String>) -> Self {
        let sec = markdown_section(&urls.join("\n"));
        let sub = AiRichResponseSubMessage {
            message_type: Some(AI_RICH_SUB_GRID_IMAGE),
            grid_image_metadata: Some(AiRichResponseGridImageMetadata {
                grid_image_url: urls.first().map(|u| image_url(u)),
                image_urls: urls.iter().map(|u| image_url(u)).collect(),
            }),
            ..Default::default()
        };
        self.push_block(Some(sec), sub, false)
    }

    /// LaTeX block: `text` is the readable text, `expressions` the LaTeX sources.
    pub fn add_latex(self, text: impl Into<String>, expressions: Vec<String>) -> Self {
        let text = text.into();
        let shown = if text.is_empty() {
            expressions.join("\n")
        } else {
            text.clone()
        };
        let sec = markdown_section(&shown);
        let sub = AiRichResponseSubMessage {
            message_type: Some(AI_RICH_SUB_LATEX),
            latex_metadata: Some(AiRichResponseLatexMetadata {
                text: Some(text),
                expressions: expressions
                    .into_iter()
                    .map(|e| AiRichResponseLatexExpression {
                        latex_expression: Some(e),
                        ..Default::default()
                    })
                    .collect(),
            }),
            ..Default::default()
        };
        self.push_block(Some(sec), sub, false)
    }

    /// Map centered at (`lat`, `lon`) with numbered pins.
    pub fn add_map(self, lat: f64, lon: f64, pins: Vec<AiRichMapPin>) -> Self {
        let sub = AiRichResponseSubMessage {
            message_type: Some(AI_RICH_SUB_MAP),
            map_metadata: Some(AiRichResponseMapMetadata {
                center_latitude: Some(lat),
                center_longitude: Some(lon),
                latitude_delta: Some(0.05),
                longitude_delta: Some(0.05),
                annotations: pins
                    .into_iter()
                    .enumerate()
                    .map(|(i, p)| AiRichResponseMapAnnotation {
                        annotation_number: Some(i as u32 + 1),
                        latitude: Some(p.latitude),
                        longitude: Some(p.longitude),
                        title: Some(p.title),
                        body: Some(p.body),
                    })
                    .collect(),
                show_info_list: Some(true),
            }),
            ..Default::default()
        };
        let sec = render_submessage_text(&sub).map(|t| markdown_section(&t));
        self.push_block(sec, sub, false)
    }

    /// Reels / videos; `carousel = true` renders them as a horizontal carousel.
    pub fn add_reels(self, reels: Vec<AiRichReel>, carousel: bool) -> Self {
        let sub = AiRichResponseSubMessage {
            message_type: Some(AI_RICH_SUB_CONTENT_ITEMS),
            content_items_metadata: Some(AiRichResponseContentItemsMetadata {
                items_metadata: reels
                    .into_iter()
                    .map(|r| AiRichResponseContentItemMetadata {
                        a_i_rich_response_content_item: Some(AIRichResponseContentItem::ReelItem(
                            AiRichResponseReelItem {
                                title: Some(r.title),
                                profile_icon_url: Some(r.profile_icon_url),
                                thumbnail_url: Some(r.thumbnail_url),
                                video_url: Some(r.video_url),
                            },
                        )),
                    })
                    .collect(),
                content_type: Some(i32::from(carousel)),
            }),
            ..Default::default()
        };
        let sec = render_submessage_text(&sub).map(|t| markdown_section(&t));
        self.push_block(sec, sub, false)
    }

    pub fn add_raw_section(mut self, section: Value) -> Self {
        self.sections.push(section);
        self
    }

    pub fn add_html_section(
        self,
        html: impl Into<String>,
        trusted_sources: Vec<String>,
    ) -> Self {
        let html = html.into();
        let fallback = text_sub(html_to_plain_text(&html));
        let sec = json!({
            "__typename": "GenAIUnifiedResponseSection",
            "view_model": {
                "__typename": "GenAISingleLayoutViewModel",
                "primitive": {
                    "__typename": "FOAHtmlPrimitiveDemoDONOTUSE",
                    "trusted_sources": trusted_sources,
                    "payload": html
                }
            }
        });
        self.push_block(Some(sec), fallback, true)
    }

    pub fn add_native_html_section(
        self,
        html: impl Into<String>,
        url: impl Into<String>,
        trusted_sources: Vec<String>,
    ) -> Self {
        let html = html.into();
        let fallback = text_sub(html_to_plain_text(&html));
        let sec = json!({
            "__typename": "GenAIUnifiedResponseSection",
            "view_model": {
                "__typename": "GenAISingleLayoutViewModel",
                "primitive": {
                    "__typename": "GenAIaeacdsnwHtmlPrimitive",
                    "payload": html,
                    "url": url.into(),
                    "trusted_sources": trusted_sources
                }
            }
        });
        self.push_block(Some(sec), fallback, true)
    }

    pub fn add_progress_section(
        mut self,
        title: impl Into<String>,
        in_progress: bool,
    ) -> Self {
        self.sections.push(json!({
            "__typename": "GenAIUnifiedResponseSection",
            "view_model": {
                "__typename": "GenAISingleLayoutViewModel",
                "primitive": {
                    "__typename": "GenAIBotProgressStatusPrimitive",
                    "title": title.into(),
                    "is_in_progress": in_progress
                }
            }
        }));
        self
    }

    pub fn add_embedded_screen_html(
        mut self,
        screen_title: impl Into<String>,
        tab_header: impl Into<String>,
        html: impl Into<String>,
        url: impl Into<String>,
        trusted_sources: Vec<String>,
    ) -> Self {
        self.embedded_screens.push(json!({
            "title": screen_title.into(),
            "content": [{
                "__typename": "FOAIDNixelButtonSheets",
                "tabs": [{
                    "id": "tab_0",
                    "tab_header": tab_header.into(),
                    "sections": [{
                        "__typename": "GenAIUnifiedResponseSection",
                        "view_model": {
                            "__typename": "GenAISingleLayoutViewModel",
                            "primitive": {
                                "__typename": "GenAIaeacdsnwHtmlPrimitive",
                                "payload": html.into(),
                                "url": url.into(),
                                "trusted_sources": trusted_sources
                            }
                        }
                    }],
                    "step_entries": []
                }]
            }]
        }));
        self
    }

    fn resolved_response_id(&self) -> String {
        self.response_id.clone().unwrap_or_else(random_uuid_v4)
    }

    pub fn build_payload_value(&self) -> Value {
        let id = self.resolved_response_id();
        self.build_payload_value_with_id(&id)
    }

    pub fn build_payload_value_with_id(&self, response_id: &str) -> Value {
        let mut root = serde_json::Map::with_capacity(6);
        root.insert(
            "__typename".to_string(),
            Value::String("GenAIUnifiedResponse".to_string()),
        );
        root.insert(
            "response_id".to_string(),
            Value::String(response_id.to_string()),
        );
        if let Some(ref t) = self.title {
            root.insert("title".to_string(), Value::String(t.clone()));
        }
        if let Some(ref f) = self.footer {
            root.insert("footer".to_string(), Value::String(f.clone()));
        }
        root.insert("sections".to_string(), Value::Array(self.sections.clone()));
        if !self.embedded_screens.is_empty() {
            root.insert(
                "embedded_screens".to_string(),
                Value::Array(self.embedded_screens.clone()),
            );
        }
        Value::Object(root)
    }

    /// Submessages sent with the message: explicit fallback text first, then
    /// one submessage per block (HTML text fallbacks only when no explicit
    /// fallback text was given).
    pub fn build_submessages(&self) -> Vec<AiRichResponseSubMessage> {
        let explicit = !self.submessages.is_empty();
        let mut subs = self.submessages.clone();
        subs.extend(
            self.auto_subs
                .iter()
                .filter(|a| !(explicit && a.html_fallback))
                .map(|a| a.sub.clone()),
        );
        subs.retain(|s| s.message_type != Some(AI_RICH_SUB_TEXT) || s.message_text.as_deref().is_some_and(|t| !t.is_empty()));
        subs
    }

    /// Plain-text rendering (title, body, footer) for clients that cannot
    /// render rich messages.
    pub fn to_plain_text(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(t) = self.title.as_deref().filter(|t| !t.is_empty()) {
            parts.push(format!("*{}*", t));
        }
        let mut body = render_submessages_text(&self.build_submessages());
        if body.is_empty() {
            body = render_unified_response_text(
                &serde_json::to_vec(&self.build_payload_value_with_id("")).unwrap_or_default(),
            )
            .unwrap_or_default();
        }
        if !body.is_empty() {
            parts.push(body);
        }
        if let Some(f) = self.footer.as_deref().filter(|f| !f.is_empty()) {
            parts.push(format!("_{}_", f));
        }
        parts.join("\n\n")
    }

    fn build_context_info(&self) -> Option<Box<ContextInfo>> {
        if !self.forwarded_context || self.forwarded_bot_jid.is_empty() {
            return None;
        }
        Some(Box::new(ContextInfo {
            forwarding_score: Some(1),
            is_forwarded: Some(true),
            forwarded_ai_bot_message_info: Some(ForwardedAiBotMessageInfo {
                bot_jid: Some(self.forwarded_bot_jid.clone()),
                ..Default::default()
            }),
            forward_origin: Some(FORWARD_ORIGIN_META_AI),
            bot_message_sharing_info: Some(BotMessageSharingInfo {
                bot_entry_point_origin: Some(1),
                forward_score: Some(1),
            }),
            ..Default::default()
        }))
    }

    pub fn build_message(&self) -> Message {
        let response_id = self.resolved_response_id();
        let payload_bytes =
            serde_json::to_vec(&self.build_payload_value_with_id(&response_id)).unwrap_or_default();
        let rich = AiRichResponseMessage {
            message_type: Some(AI_RICH_TYPE_STANDARD),
            submessages: self.build_submessages(),
            unified_response: Some(AiRichResponseUnifiedResponse {
                data: Some(payload_bytes),
            }),
            // Clients read quoted/mentions/expiration from this inner ContextInfo;
            // generate_wa_message fills them in through the bot_forwarded wrapper.
            context_info: self.build_context_info(),
        };

        let bot_metadata = BotMetadata {
            invoker_jid: (!self.bot_jid.is_empty()).then(|| self.bot_jid.clone()),
            persona_id: self.persona_id.clone(),
            message_disclaimer_text: (!self.disclaimer.is_empty()).then(|| self.disclaimer.clone()),
            bot_response_id: Some(response_id),
            ..Default::default()
        };

        let mci = MessageContextInfo {
            device_list_metadata: Some(DeviceListMetadata::default()),
            device_list_metadata_version: Some(2),
            message_secret: Some(random_bytes_32()),
            bot_message_secret: Some(random_bytes_32()),
            bot_metadata: Some(bot_metadata),
            ..Default::default()
        };

        if self.wrap_bot_forwarded {
            Message {
                message_context_info: Some(mci),
                bot_forwarded_message: Some(
                    FutureProofMessage {
                        message: Some(Box::new(Message {
                            rich_response_message: Some(Box::new(rich)),
                            ..Default::default()
                        })),
                    }
                    .into(),
                ),
                ..Default::default()
            }
        } else {
            Message {
                message_context_info: Some(mci),
                rich_response_message: Some(Box::new(rich)),
                ..Default::default()
            }
        }
    }
}

fn text_sub(text: String) -> AiRichResponseSubMessage {
    AiRichResponseSubMessage {
        message_type: Some(AI_RICH_SUB_TEXT),
        message_text: Some(text),
        ..Default::default()
    }
}

fn unified_section(primitive: Value) -> Value {
    json!({
        "__typename": "GenAIUnifiedResponseSection",
        "view_model": {
            "__typename": "GenAISingleLayoutViewModel",
            "primitive": primitive
        }
    })
}

fn markdown_section(text: &str) -> Value {
    unified_section(json!({
        "__typename": "GenAIMarkdownTextUXPrimitive",
        "text": text
    }))
}

fn image_url(url: &str) -> AiRichResponseImageUrl {
    AiRichResponseImageUrl {
        image_preview_url: Some(url.to_string()),
        image_high_res_url: Some(url.to_string()),
        source_url: Some(url.to_string()),
    }
}

fn highlight_code_blocks_from(
    tokens: Vec<(i32, String)>,
) -> Vec<crate::proto::ai_rich_response_code_metadata::AiRichResponseCodeBlock> {
    tokens
        .into_iter()
        .map(
            |(t, c)| crate::proto::ai_rich_response_code_metadata::AiRichResponseCodeBlock {
                highlight_type: Some(t),
                code_content: Some(c),
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ai_rich_builder_unified_message() {
        let msg = AiRichBuilder::new()
            .title("AURA AI")
            .footer("Rust Engine")
            .disclaimer("Aura Reed Rust")
            .add_html_section("<div>Hola</div>", vec![])
            .add_native_html_section("<div>Native</div>", "https://example.com", vec![])
            .build_message();

        let mci = msg.message_context_info.as_ref().unwrap();
        assert_eq!(mci.device_list_metadata_version, Some(2));
        assert!(mci.message_secret.as_ref().is_some_and(|s| s.len() == 32));
        assert!(mci.bot_message_secret.as_ref().is_some_and(|s| s.len() == 32));
        let bm = mci.bot_metadata.as_ref().unwrap();
        assert_eq!(bm.invoker_jid.as_deref(), Some(DEFAULT_AI_BOT_JID));
        assert_eq!(bm.message_disclaimer_text.as_deref(), Some("Aura Reed Rust"));
        assert!(bm.bot_response_id.as_ref().is_some_and(|id| !id.is_empty()));

        let forwarded = msg.bot_forwarded_message.as_ref().unwrap();
        let inner = forwarded.message.as_deref().unwrap();
        let rich = inner.rich_response_message.as_deref().unwrap();
        let raw_json = rich
            .unified_response
            .as_ref()
            .and_then(|u| u.data.as_deref())
            .unwrap();
        let parsed: Value = serde_json::from_slice(raw_json).unwrap();
        assert_eq!(parsed["__typename"], "GenAIUnifiedResponse");
        assert_eq!(parsed["title"], "AURA AI");
        assert_eq!(parsed["sections"].as_array().unwrap().len(), 2);
        // submessages mirror the HTML content
        assert_eq!(rich.message_type, Some(1));
        assert_eq!(rich.submessages.len(), 2);
        assert_eq!(rich.submessages[0].message_text.as_deref(), Some("Hola"));
        // Meta-AI forwarded context is opt-in.
        assert!(rich.context_info.is_none());

        let opted = AiRichBuilder::new()
            .add_text("x")
            .forwarded_context(true)
            .build_message();
        let opted_rich = opted
            .bot_forwarded_message
            .as_ref()
            .and_then(|f| f.message.as_deref())
            .and_then(|m| m.rich_response_message.as_deref())
            .unwrap();
        assert_eq!(
            opted_rich.context_info.as_ref().unwrap().is_forwarded,
            Some(true)
        );
    }

    fn full_builder() -> AiRichBuilder {
        AiRichBuilder::new()
            .title("T")
            .footer("F")
            .add_text("**hola**")
            .add_code("rust", "fn main() { let x = 1; }")
            .add_table(
                Some("Metricas".into()),
                vec!["A".into(), "B".into()],
                vec![vec!["1".into(), "2".into()]],
            )
            .add_inline_image("https://e.com/a.png", "alt")
            .add_grid_image(vec!["https://e.com/1.png".into(), "https://e.com/2.png".into()])
            .add_latex("E=mc2", vec!["E = mc^2".into()])
            .add_map(
                1.0,
                2.0,
                vec![AiRichMapPin {
                    latitude: 1.0,
                    longitude: 2.0,
                    title: "Pin".into(),
                    body: "b".into(),
                }],
            )
            .add_reels(
                vec![AiRichReel {
                    title: "R".into(),
                    video_url: "https://e.com/v.mp4".into(),
                    ..Default::default()
                }],
                true,
            )
    }

    #[test]
    fn builder_generates_all_submessage_kinds_and_unified() {
        let msg = full_builder().build_message();
        let rich = msg
            .bot_forwarded_message
            .as_ref()
            .unwrap()
            .message
            .as_deref()
            .unwrap()
            .rich_response_message
            .as_deref()
            .unwrap();
        let kinds: Vec<i32> = rich.submessages.iter().filter_map(|s| s.message_type).collect();
        assert_eq!(kinds, vec![2, 5, 4, 3, 1, 8, 7, 9]);
        let table = rich.submessages[2].table_metadata.as_ref().unwrap();
        assert_eq!(table.rows[0].is_heading, Some(true));
        assert_eq!(table.rows[1].is_heading, Some(false));
        let json: Value =
            serde_json::from_slice(rich.unified_response.as_ref().unwrap().data.as_deref().unwrap())
                .unwrap();
        let prims: Vec<&str> = json["sections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["view_model"]["primitive"]["__typename"].as_str().unwrap())
            .collect();
        assert_eq!(prims[1], "GenAICodeUXPrimitive");
        assert_eq!(prims[2], "GenATableUXPrimitive");
    }

    #[test]
    fn explicit_fallback_replaces_html_text_fallback() {
        let msg = AiRichBuilder::new()
            .add_fallback_text("plain")
            .add_html_section("<p>x</p>", vec![])
            .build_message();
        let rich = msg
            .bot_forwarded_message
            .unwrap()
            .message
            .unwrap()
            .rich_response_message
            .unwrap();
        assert_eq!(rich.submessages.len(), 1);
        assert_eq!(rich.submessages[0].message_text.as_deref(), Some("plain"));
    }

    #[test]
    fn plain_text_rendering() {
        let t = full_builder().to_plain_text();
        assert!(t.starts_with("*T*"));
        assert!(t.contains("```rust\nfn main() { let x = 1; }\n```"));
        assert!(t.contains("| A   | B   |"));
        assert!(t.contains("[image] alt https://e.com/a.png"));
        assert!(t.ends_with("_F_"));
    }

    #[test]
    fn extract_rich_text_roundtrip_with_wrapper() {
        use prost::Message as _;
        let msg = full_builder().build_message();
        let bytes = msg.encode_to_vec();
        let decoded = Message::decode(bytes.as_slice()).unwrap();
        let text = extract_rich_text(&decoded).unwrap();
        assert!(text.contains("**hola**"));
        assert!(text.contains("```rust"));
        assert!(text.contains("| 1   | 2   |"));
        assert!(text.contains("[map]"));
        assert!(text.contains("[reel] R https://e.com/v.mp4"));

        // direct (unwrapped) and unified-only fallback
        let direct = AiRichBuilder::new()
            .wrap_bot_forwarded(false)
            .add_raw_section(markdown_section("solo unified"))
            .build_message();
        assert_eq!(extract_rich_text(&direct).as_deref(), Some("solo unified"));
        let html_unified = AiRichBuilder::new()
            .add_html_section("<h1>Hi</h1><p>a&amp;b</p>", vec![])
            .build_message();
        let mut stripped = html_unified.clone();
        if let Some(w) = stripped.bot_forwarded_message.as_mut() {
            if let Some(m) = w.message.as_mut() {
                m.rich_response_message.as_mut().unwrap().submessages.clear();
            }
        }
        assert_eq!(extract_rich_text(&stripped).as_deref(), Some("Hi\n\na&b"));
    }
}
