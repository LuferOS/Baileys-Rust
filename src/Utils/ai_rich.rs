use crate::proto::message::FutureProofMessage;
use crate::proto::{
    AiRichResponseMessage, AiRichResponseSubMessage, AiRichResponseUnifiedResponse, BotMetadata,
    DeviceListMetadata, Message, MessageContextInfo,
};
use rand::{rngs::OsRng, RngCore};
use serde_json::{json, Value};

pub const DEFAULT_AI_BOT_JID: &str = "13135550002@s.whatsapp.net";
const AI_RICH_SUB_TEXT: i32 = 2;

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
    wrap_bot_forwarded: bool,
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
            wrap_bot_forwarded: true,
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

    pub fn add_fallback_text(mut self, text: impl Into<String>) -> Self {
        self.submessages.push(AiRichResponseSubMessage {
            message_type: Some(AI_RICH_SUB_TEXT),
            message_text: Some(text.into()),
            ..Default::default()
        });
        self
    }

    pub fn add_markdown_section(mut self, text: impl Into<String>) -> Self {
        self.sections.push(json!({
            "__typename": "GenAIUnifiedResponseSection",
            "view_model": {
                "__typename": "GenAISingleLayoutViewModel",
                "primitive": {
                    "__typename": "GenAIMarkdownTextUXPrimitive",
                    "text": text.into()
                }
            }
        }));
        self
    }

    pub fn add_raw_section(mut self, section: Value) -> Self {
        self.sections.push(section);
        self
    }

    pub fn add_html_section(
        mut self,
        html: impl Into<String>,
        trusted_sources: Vec<String>,
    ) -> Self {
        self.sections.push(json!({
            "__typename": "GenAIUnifiedResponseSection",
            "view_model": {
                "__typename": "GenAISingleLayoutViewModel",
                "primitive": {
                    "__typename": "FOAHtmlPrimitiveDemoDONOTUSE",
                    "trusted_sources": trusted_sources,
                    "payload": html.into()
                }
            }
        }));
        self
    }

    pub fn add_native_html_section(
        mut self,
        html: impl Into<String>,
        url: impl Into<String>,
        trusted_sources: Vec<String>,
    ) -> Self {
        self.sections.push(json!({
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
        }));
        self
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

    pub fn build_message(&self) -> Message {
        let response_id = self.resolved_response_id();
        let payload_bytes =
            serde_json::to_vec(&self.build_payload_value_with_id(&response_id)).unwrap_or_default();
        let rich = AiRichResponseMessage {
            message_type: Some(1),
            submessages: self.submessages.clone(),
            unified_response: Some(AiRichResponseUnifiedResponse {
                data: Some(payload_bytes),
            }),
            ..Default::default()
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
    }
}
