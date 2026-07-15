use donna_core::model::{ModelDefinition, ModelRegistry};
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::fmt::{Display, Formatter};
use std::fs;

mod ollama;
mod openai_compatible;

pub use ollama::{OllamaChatRequest, OllamaProvider, WireChatMessage};
pub use openai_compatible::{OpenAiCompatibleProvider, OpenAiWireChatMessage};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderFamily {
    Ollama,
    OpenAiCompatible,
    GithubCopilotCompatible,
    Mock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderCapabilities {
    pub streaming: bool,
    pub requires_secret: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderSelection {
    pub model: ModelDefinition,
    pub family: ProviderFamily,
    pub capabilities: ProviderCapabilities,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AiRole {
    System,
    User,
    Assistant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentTrust {
    Trusted,
    UntrustedExternal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiMessage {
    pub role: AiRole,
    pub content: String,
    pub trust: ContentTrust,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiRequest {
    pub system_prompt: String,
    pub messages: Vec<AiMessage>,
    pub stream: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiResponse {
    pub text: String,
    pub provider: ProviderFamily,
    pub model_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiError {
    NoConfiguredModels,
    UnknownModel(String),
    UnsupportedProvider(String),
    MissingBaseUrl(String),
    MissingSecret(String),
    ProviderUnavailable {
        provider: ProviderFamily,
        detail: String,
    },
}

pub trait AiProvider {
    fn family(&self) -> ProviderFamily;

    fn complete(&self, model: &ModelDefinition, request: &AiRequest)
    -> Result<AiResponse, AiError>;
}

const BUILTIN_ROUTING_PROMPT: &str = include_str!("../../../../assets/prompts/routing.md");

/// The outcome of a routing classification call.
pub enum RouterDecision {
    /// The router answered the request itself.
    AnsweredDirectly(AiResponse),
    /// The router delegated to the model with this selection.
    RouteTo(ProviderSelection),
}

pub struct ProviderCatalog;

impl ProviderCatalog {
    pub fn select_chat_model(
        registry: &ModelRegistry,
        selected_model_id: &str,
    ) -> Result<ProviderSelection, AiError> {
        let model = registry
            .selected_or_first(selected_model_id)
            .ok_or(AiError::NoConfiguredModels)?;
        Self::selection_for_model(model)
    }

    pub fn select_task_model(
        registry: &ModelRegistry,
        default_model_id: &str,
        task_override: Option<&str>,
    ) -> Result<ProviderSelection, AiError> {
        let model = registry
            .task_model(default_model_id, task_override)
            .ok_or(AiError::NoConfiguredModels)?;
        Self::selection_for_model(model)
    }

    /// Runs the routing model against `request` and returns either a direct
    /// answer or the target model to forward the full request to.
    ///
    /// Returns `None` when no routing model is configured, so callers fall
    /// through to their normal model selection.
    pub fn route(
        registry: &ModelRegistry,
        request: &AiRequest,
    ) -> Option<Result<RouterDecision, AiError>> {
        let router = registry.routing_model()?;
        let router_selection = match Self::selection_for_model(router) {
            Ok(s) => s,
            Err(e) => return Some(Err(e)),
        };

        // When no other models are configured the routing model is the only
        // option — skip classification and answer directly with the full
        // request so the user's system prompt and conversation history are used.
        if registry.routable_models().is_empty() {
            let response = match router_selection.family {
                ProviderFamily::Ollama => {
                    ollama::OllamaProvider.complete(&router_selection.model, request)
                }
                _ => return Some(Err(AiError::UnsupportedProvider(
                    "routing model must use the ollama provider".to_owned(),
                ))),
            };
            return Some(response.map(RouterDecision::AnsweredDirectly));
        }

        let routing_prompt = build_routing_prompt(router, registry);
        let routing_request = AiRequest::new(routing_prompt)
            .with_message(
                request
                    .messages
                    .last()
                    .cloned()
                    .unwrap_or_else(|| AiMessage::trusted(AiRole::User, "")),
            );

        let response = match router_selection.family {
            ProviderFamily::Ollama => {
                ollama::OllamaProvider.complete(&router_selection.model, &routing_request)
            }
            _ => return Some(Err(AiError::UnsupportedProvider(
                "routing model must use the ollama provider".to_owned(),
            ))),
        };

        let response = match response {
            Ok(r) => r,
            Err(e) => return Some(Err(e)),
        };

        match parse_router_response(&response.text) {
            RouterResponse::Route(target_id) => match registry.model_by_id(&target_id) {
                Some(target) => match Self::selection_for_model(target) {
                    Ok(selection) => Some(Ok(RouterDecision::RouteTo(selection))),
                    Err(e) => Some(Err(e)),
                },
                // Unknown id means the router hallucinated or echoed a placeholder —
                // fall through to the first routable model.
                None => match registry.routable_models().first().copied() {
                    Some(target) => match Self::selection_for_model(target) {
                        Ok(selection) => Some(Ok(RouterDecision::RouteTo(selection))),
                        Err(e) => Some(Err(e)),
                    },
                    None => Some(Err(AiError::NoConfiguredModels)),
                },
            },
            RouterResponse::Answer(text) => Some(Ok(RouterDecision::AnsweredDirectly(
                AiResponse {
                    text,
                    provider: response.provider,
                    model_id: response.model_id,
                },
            ))),
            RouterResponse::Fallback => {
                // Router produced unusable output — forward to the first
                // routable model so the user gets a real answer.
                match registry.routable_models().first().copied() {
                    Some(target) => match Self::selection_for_model(target) {
                        Ok(selection) => Some(Ok(RouterDecision::RouteTo(selection))),
                        Err(e) => Some(Err(e)),
                    },
                    None => Some(Err(AiError::NoConfiguredModels)),
                }
            }
        }
    }

    fn selection_for_model(model: &ModelDefinition) -> Result<ProviderSelection, AiError> {
        let family = ProviderFamily::parse(&model.provider)?;
        if model.base_url.as_deref().unwrap_or_default().is_empty() {
            return Err(AiError::MissingBaseUrl(model.id.clone()));
        }

        Ok(ProviderSelection {
            model: model.clone(),
            family,
            capabilities: family.capabilities(model.secret_ref.is_some()),
        })
    }
}

enum RouterResponse {
    Route(String),
    Answer(String),
    /// Router output was unparseable or contained a placeholder — fall through
    /// to the first routable model rather than showing garbage to the user.
    Fallback,
}

fn parse_router_response(text: &str) -> RouterResponse {
    #[derive(Deserialize)]
    struct RouterJson {
        route: Option<String>,
        answer: Option<String>,
    }

    let trimmed = text.trim();
    // Strip optional markdown code fences the model may add
    let json_str = trimmed
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    if let Ok(parsed) = serde_json::from_str::<RouterJson>(json_str) {
        if let Some(model_id) = parsed.route.filter(|s| !s.is_empty()) {
            return RouterResponse::Route(model_id);
        }
        if let Some(answer) = parsed.answer.filter(|s| !s.is_empty()) {
            return RouterResponse::Answer(answer);
        }
    }

    // Fallback: router output was unparseable
    RouterResponse::Fallback
}

fn build_routing_prompt(router: &ModelDefinition, registry: &ModelRegistry) -> String {
    let template = router
        .routing_prompt_path
        .as_deref()
        .and_then(|path| fs::read_to_string(path).ok())
        .unwrap_or_else(|| BUILTIN_ROUTING_PROMPT.to_owned());

    let models_list = registry
        .routable_models()
        .iter()
        .map(|m| match &m.description {
            Some(desc) => format!("- {} (id: {}): {}", m.label, m.id, desc),
            None => format!("- {} (id: {})", m.label, m.id),
        })
        .collect::<Vec<_>>()
        .join("\n");

    template.replace("{{models}}", &models_list)
}

impl ProviderFamily {
    pub fn parse(value: &str) -> Result<Self, AiError> {
        match value {
            "ollama" => Ok(Self::Ollama),
            "openai-compatible" => Ok(Self::OpenAiCompatible),
            "github-copilot-compatible" => Ok(Self::GithubCopilotCompatible),
            "mock" => Ok(Self::Mock),
            other => Err(AiError::UnsupportedProvider(other.to_owned())),
        }
    }

    fn capabilities(self, requires_secret: bool) -> ProviderCapabilities {
        ProviderCapabilities {
            streaming: true,
            requires_secret,
        }
    }
}

impl AiMessage {
    pub fn trusted(role: AiRole, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            trust: ContentTrust::Trusted,
        }
    }

    pub fn untrusted_external(role: AiRole, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            trust: ContentTrust::UntrustedExternal,
        }
    }
}

impl AiRequest {
    pub fn new(system_prompt: impl Into<String>) -> Self {
        Self {
            system_prompt: system_prompt.into(),
            messages: Vec::new(),
            stream: true,
        }
    }

    pub fn with_message(mut self, message: AiMessage) -> Self {
        self.messages.push(message);
        self
    }
}

pub struct MockProvider {
    response: String,
}

impl MockProvider {
    pub fn new(response: impl Into<String>) -> Self {
        Self {
            response: response.into(),
        }
    }
}

impl AiProvider for MockProvider {
    fn family(&self) -> ProviderFamily {
        ProviderFamily::Mock
    }

    fn complete(
        &self,
        model: &ModelDefinition,
        _request: &AiRequest,
    ) -> Result<AiResponse, AiError> {
        Ok(AiResponse {
            text: self.response.clone(),
            provider: self.family(),
            model_id: model.id.clone(),
        })
    }
}

impl Display for AiError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            AiError::NoConfiguredModels => write!(formatter, "no AI models are configured"),
            AiError::UnknownModel(model_id) => write!(formatter, "unknown AI model: {model_id}"),
            AiError::UnsupportedProvider(provider) => {
                write!(formatter, "unsupported AI provider: {provider}")
            }
            AiError::MissingBaseUrl(model_id) => {
                write!(formatter, "AI model {model_id} is missing a base URL")
            }
            AiError::MissingSecret(model_id) => {
                write!(formatter, "AI model {model_id} is missing auth material")
            }
            AiError::ProviderUnavailable { provider, detail } => {
                write!(formatter, "{provider:?} provider unavailable: {detail}")
            }
        }
    }
}

impl Error for AiError {}

#[cfg(test)]
mod tests {
    use super::{
        AiMessage, AiProvider, AiRequest, AiRole, ContentTrust, MockProvider, ProviderCatalog,
        ProviderFamily,
    };
    use donna_config::AppConfig;
    use donna_core::model::ModelRegistry;

    #[test]
    fn selects_configured_chat_provider_by_model_id() {
        let config = AppConfig::default();
        let registry = ModelRegistry::from_config(&config);

        let selection =
            ProviderCatalog::select_chat_model(&registry, "openai-compatible").expect("selection");

        assert_eq!(selection.family, ProviderFamily::OpenAiCompatible);
        assert_eq!(selection.model.model, "gpt-4.1-mini");
        assert!(selection.capabilities.requires_secret);
    }

    #[test]
    fn task_model_uses_task_default_not_ui_selection() {
        let mut config = AppConfig::default();
        config.ai.chat.selected_model = "openai-compatible".to_owned();
        config.ai.tasks.default_model = "ollama-local".to_owned();
        let registry = ModelRegistry::from_config(&config);

        let selection =
            ProviderCatalog::select_task_model(&registry, &config.ai.tasks.default_model, None)
                .expect("task model");

        assert_eq!(selection.model.id, "ollama-local");
        assert_eq!(selection.family, ProviderFamily::Ollama);
    }

    #[test]
    fn task_override_selects_configured_task_model() {
        let config = AppConfig::default();
        let registry = ModelRegistry::from_config(&config);

        let selection = ProviderCatalog::select_task_model(
            &registry,
            &config.ai.tasks.default_model,
            Some("github-copilot-compatible"),
        )
        .expect("task override");

        assert_eq!(selection.family, ProviderFamily::GithubCopilotCompatible);
    }

    #[test]
    fn mock_provider_completes_without_persisting_prompt_data() {
        let config = AppConfig::default();
        let registry = ModelRegistry::from_config(&config);
        let model = registry.selected_or_first("ollama-local").expect("model");
        let provider = MockProvider::new("ok");
        let request =
            AiRequest::new("system").with_message(AiMessage::trusted(AiRole::User, "hello"));

        let response = provider.complete(model, &request).expect("response");

        assert_eq!(response.text, "ok");
        assert_eq!(response.model_id, "ollama-local");
        assert_eq!(request.messages[0].trust, ContentTrust::Trusted);
    }
}
