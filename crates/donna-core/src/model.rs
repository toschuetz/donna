use donna_config::{AppConfig, ModelConfig};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDefinition {
    pub id: String,
    pub label: String,
    pub provider: String,
    pub model: String,
    pub base_url: Option<String>,
    pub secret_ref: Option<String>,
    pub description: Option<String>,
    pub routing_model: bool,
    pub routing_prompt_path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct ModelRegistry {
    models: Vec<ModelDefinition>,
}

impl ModelRegistry {
    pub fn from_config(config: &AppConfig) -> Self {
        let models = if config.ai.models.is_empty() {
            AppConfig::default().ai.models
        } else {
            config.ai.models.clone()
        };

        Self {
            models: models.into_iter().map(ModelDefinition::from).collect(),
        }
    }

    /// Returns a registry that keeps all routing models plus any non-routing
    /// model for which `is_available` returns `true`. Use this to exclude
    /// models whose secrets are not present before routing.
    pub fn with_available_models(&self, is_available: impl Fn(&ModelDefinition) -> bool) -> Self {
        Self {
            models: self
                .models
                .iter()
                .filter(|model| model.routing_model || is_available(model))
                .cloned()
                .collect(),
        }
    }

    pub fn models(&self) -> &[ModelDefinition] {
        &self.models
    }

    pub fn selected_or_first(&self, selected_id: &str) -> Option<&ModelDefinition> {
        self.models
            .iter()
            .find(|model| model.id == selected_id)
            .or_else(|| self.models.first())
    }

    pub fn model_by_id(&self, model_id: &str) -> Option<&ModelDefinition> {
        self.models.iter().find(|model| model.id == model_id)
    }

    /// Returns the single routing model, if one is configured.
    pub fn routing_model(&self) -> Option<&ModelDefinition> {
        self.models.iter().find(|model| model.routing_model)
    }

    /// Returns all non-routing models with their descriptions, for injection
    /// into the routing prompt.
    pub fn routable_models(&self) -> Vec<&ModelDefinition> {
        self.models
            .iter()
            .filter(|model| !model.routing_model)
            .collect()
    }

    pub fn task_model(
        &self,
        default_model_id: &str,
        task_override: Option<&str>,
    ) -> Option<&ModelDefinition> {
        let requested = task_override
            .filter(|model_id| !model_id.trim().is_empty())
            .unwrap_or(default_model_id);

        self.model_by_id(requested)
            .or_else(|| self.model_by_id(default_model_id))
            .or_else(|| self.models.first())
    }

    pub fn selected_label(&self, selected_id: &str) -> &str {
        self.selected_or_first(selected_id)
            .map(|model| model.label.as_str())
            .unwrap_or("No model")
    }

    pub fn normalized_selected_id(&self, selected_id: &str) -> Option<String> {
        self.selected_or_first(selected_id)
            .map(|model| model.id.clone())
    }

    pub fn next_after(&self, selected_id: &str) -> Option<&ModelDefinition> {
        if self.models.is_empty() {
            return None;
        }

        let current = self
            .models
            .iter()
            .position(|model| model.id == selected_id)
            .unwrap_or(0);
        let next = (current + 1) % self.models.len();
        self.models.get(next)
    }
}

impl From<ModelConfig> for ModelDefinition {
    fn from(config: ModelConfig) -> Self {
        Self {
            id: config.id,
            label: config.label,
            provider: config.provider,
            model: config.model,
            base_url: config.base_url,
            secret_ref: config.secret_ref,
            description: config.description,
            routing_model: config.routing_model,
            routing_prompt_path: config.routing_prompt_path,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ModelRegistry;
    use donna_config::AppConfig;

    #[test]
    fn falls_back_to_first_model_when_selected_id_is_missing() {
        let config = AppConfig::default();
        let registry = ModelRegistry::from_config(&config);

        let selected = registry
            .selected_or_first("missing")
            .expect("default model exists");

        assert_eq!(selected.id, "ollama-local");
    }

    #[test]
    fn cycles_models_from_selected_model() {
        let config = AppConfig::default();
        let registry = ModelRegistry::from_config(&config);

        let next = registry
            .next_after("ollama-local")
            .expect("next model exists");

        assert_eq!(next.id, "openai-compatible");
    }

    #[test]
    fn empty_config_models_are_replaced_by_defaults() {
        let mut config = AppConfig::default();
        config.ai.models.clear();

        let registry = ModelRegistry::from_config(&config);

        assert_eq!(registry.models().len(), 3);
    }

    #[test]
    fn task_model_uses_task_configuration_not_selected_chat_model() {
        let mut config = AppConfig::default();
        config.ai.chat.selected_model = "openai-compatible".to_owned();
        config.ai.tasks.default_model = "ollama-local".to_owned();
        let registry = ModelRegistry::from_config(&config);

        let model = registry
            .task_model(&config.ai.tasks.default_model, None)
            .expect("task model");

        assert_eq!(model.id, "ollama-local");
    }

    #[test]
    fn task_model_override_falls_back_to_default_when_missing() {
        let config = AppConfig::default();
        let registry = ModelRegistry::from_config(&config);

        let model = registry
            .task_model(&config.ai.tasks.default_model, Some("missing"))
            .expect("fallback task model");

        assert_eq!(model.id, "ollama-local");
    }

    #[test]
    fn with_available_models_keeps_routing_model_and_filters_routable() {
        let config = AppConfig::default();
        let registry = ModelRegistry::from_config(&config);

        // Simulate: only ollama-local is available (openai/copilot have no secret)
        let filtered = registry.with_available_models(|model| model.id == "ollama-local");

        let ids: Vec<&str> = filtered.models().iter().map(|m| m.id.as_str()).collect();
        assert!(ids.contains(&"ollama-local"));
        assert!(!ids.contains(&"openai-compatible"));
        assert!(!ids.contains(&"github-copilot-compatible"));
    }
}
