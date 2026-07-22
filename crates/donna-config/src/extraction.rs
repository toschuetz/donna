use serde::{Deserialize, Serialize};
use std::error::Error;
use std::fmt::{Display, Formatter};
use std::fs;
use std::path::{Path, PathBuf};
use directories::BaseDirs;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ExtractionConfig {
    pub todos: TodoExtractionConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TodoExtractionConfig {
    /// Trigger phrases that indicate a todo with their default severity level
    pub triggers: Vec<TodoTrigger>,
    /// Patterns that indicate high severity
    pub high_severity_patterns: Vec<String>,
    /// Patterns that indicate low severity
    pub low_severity_patterns: Vec<String>,
    /// Patterns that indicate a specific due date (pattern, days_offset)
    pub due_date_patterns: Vec<DueDatePattern>,
    /// Query patterns that should NOT create todos (e.g., "what do I need to do?")
    pub query_patterns: Vec<String>,
    /// Query patterns that indicate a todo query with query type
    pub todo_queries: Vec<TodoQueryPattern>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TodoQueryPattern {
    pub pattern: String,
    /// Query type: "open", "completed", "today", "tomorrow", "overdue"
    pub query_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TodoTrigger {
    pub phrase: String,
    /// "high", "middle", or "low"
    pub default_severity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DueDatePattern {
    pub pattern: String,
    /// Number of days offset from today (0 = today, 1 = tomorrow, etc.)
    pub days_offset: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtractionConfigError {
    Io { path: PathBuf, message: String },
    Decode { path: PathBuf, message: String },
}

impl ExtractionConfig {
    pub fn default_path() -> PathBuf {
        if let Some(base_dirs) = BaseDirs::new() {
            return base_dirs
                .config_dir()
                .join("donna")
                .join("extraction_patterns.toml");
        }
        PathBuf::from("extraction_patterns.toml")
    }

    pub fn load_or_default_at(path: impl AsRef<Path>) -> (Self, Option<String>) {
        match Self::load_at(&path) {
            Ok(config) => (config, None),
            Err(error) => (Self::default(), Some(error.to_string())),
        }
    }

    pub fn load_at(path: impl AsRef<Path>) -> Result<Self, ExtractionConfigError> {
        let path = path.as_ref();
        let contents = fs::read_to_string(path).map_err(|error| ExtractionConfigError::Io {
            path: path.to_owned(),
            message: error.to_string(),
        })?;

        toml::from_str(&contents).map_err(|error| ExtractionConfigError::Decode {
            path: path.to_owned(),
            message: error.to_string(),
        })
    }

    pub fn save_to_path(&self, path: impl AsRef<Path>) -> Result<(), ExtractionConfigError> {
        let path = path.as_ref();

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| ExtractionConfigError::Io {
                path: parent.to_owned(),
                message: error.to_string(),
            })?;
        }

        let contents =
            toml::to_string_pretty(self).map_err(|error| ExtractionConfigError::Decode {
                path: path.to_owned(),
                message: format!("config encode error: {error}"),
            })?;

        fs::write(path, contents).map_err(|error| ExtractionConfigError::Io {
            path: path.to_owned(),
            message: error.to_string(),
        })
    }
}

impl Default for ExtractionConfig {
    fn default() -> Self {
        Self {
            todos: TodoExtractionConfig::default(),
        }
    }
}

impl Default for TodoExtractionConfig {
    fn default() -> Self {
        Self {
            triggers: vec![
                TodoTrigger {
                    phrase: "i need to ".to_owned(),
                    default_severity: "middle".to_owned(),
                },
                TodoTrigger {
                    phrase: "i have to ".to_owned(),
                    default_severity: "middle".to_owned(),
                },
                TodoTrigger {
                    phrase: "i must ".to_owned(),
                    default_severity: "high".to_owned(),
                },
                TodoTrigger {
                    phrase: "i should ".to_owned(),
                    default_severity: "low".to_owned(),
                },
                TodoTrigger {
                    phrase: "don't forget to ".to_owned(),
                    default_severity: "middle".to_owned(),
                },
                TodoTrigger {
                    phrase: "remember to ".to_owned(),
                    default_severity: "middle".to_owned(),
                },
                TodoTrigger {
                    phrase: "todo: ".to_owned(),
                    default_severity: "middle".to_owned(),
                },
                TodoTrigger {
                    phrase: "task: ".to_owned(),
                    default_severity: "middle".to_owned(),
                },
                TodoTrigger {
                    phrase: "add todo: ".to_owned(),
                    default_severity: "middle".to_owned(),
                },
                TodoTrigger {
                    phrase: "add task: ".to_owned(),
                    default_severity: "middle".to_owned(),
                },
            ],
            high_severity_patterns: vec![
                "high priority".to_owned(),
                "low priority".to_owned(),
                "urgent".to_owned(),
                "critical".to_owned(),
                "important".to_owned(),
            ],
            low_severity_patterns: vec![
                "low priority".to_owned(),
                "when you get a chance".to_owned(),
                "whenever".to_owned(),
            ],
            due_date_patterns: vec![
                DueDatePattern {
                    pattern: "tomorrow".to_owned(),
                    days_offset: 1,
                },
                DueDatePattern {
                    pattern: "today".to_owned(),
                    days_offset: 0,
                },
                DueDatePattern {
                    pattern: "asap".to_owned(),
                    days_offset: 0,
                },
                DueDatePattern {
                    pattern: "now".to_owned(),
                    days_offset: 0,
                },
                DueDatePattern {
                    pattern: "this week".to_owned(),
                    days_offset: 7,
                },
                DueDatePattern {
                    pattern: "next week".to_owned(),
                    days_offset: 14,
                },
            ],
            query_patterns: vec![
                "what do i need to".to_owned(),
                "what do i have to".to_owned(),
                "what should i".to_owned(),
                "what must i".to_owned(),
            ],
            todo_queries: vec![
                TodoQueryPattern {
                    pattern: "todo for tomorrow".to_owned(),
                    query_type: "tomorrow".to_owned(),
                },
                TodoQueryPattern {
                    pattern: "todo tomorrow".to_owned(),
                    query_type: "tomorrow".to_owned(),
                },
                TodoQueryPattern {
                    pattern: "for tomorrow".to_owned(),
                    query_type: "tomorrow".to_owned(),
                },
                TodoQueryPattern {
                    pattern: "todo for today".to_owned(),
                    query_type: "today".to_owned(),
                },
                TodoQueryPattern {
                    pattern: "todo today".to_owned(),
                    query_type: "today".to_owned(),
                },
                TodoQueryPattern {
                    pattern: "for today".to_owned(),
                    query_type: "today".to_owned(),
                },
                TodoQueryPattern {
                    pattern: "open todo".to_owned(),
                    query_type: "open".to_owned(),
                },
                TodoQueryPattern {
                    pattern: "open task".to_owned(),
                    query_type: "open".to_owned(),
                },
                TodoQueryPattern {
                    pattern: "do i have".to_owned(),
                    query_type: "open".to_owned(),
                },
                TodoQueryPattern {
                    pattern: "what todo".to_owned(),
                    query_type: "open".to_owned(),
                },
                TodoQueryPattern {
                    pattern: "completed todo".to_owned(),
                    query_type: "completed".to_owned(),
                },
                TodoQueryPattern {
                    pattern: "done todo".to_owned(),
                    query_type: "completed".to_owned(),
                },
                TodoQueryPattern {
                    pattern: "overdue".to_owned(),
                    query_type: "overdue".to_owned(),
                },
            ],
        }
    }
}

impl Display for ExtractionConfigError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ExtractionConfigError::Io { path, message } => {
                write!(
                    formatter,
                    "extraction config IO error at {}: {message}",
                    path.display()
                )
            }
            ExtractionConfigError::Decode { path, message } => {
                write!(
                    formatter,
                    "invalid extraction config TOML at {}: {message}",
                    path.display()
                )
            }
        }
    }
}

impl Error for ExtractionConfigError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_extraction_config_has_todo_triggers() {
        let config = ExtractionConfig::default();
        assert!(!config.todos.triggers.is_empty());
        assert!(config
            .todos
            .triggers
            .iter()
            .any(|t| t.phrase == "i need to "));
    }

    #[test]
    fn default_extraction_config_has_severity_patterns() {
        let config = ExtractionConfig::default();
        assert!(!config.todos.high_severity_patterns.is_empty());
        assert!(config
            .todos
            .high_severity_patterns
            .contains(&"urgent".to_owned()));
    }

    #[test]
    fn default_extraction_config_has_due_date_patterns() {
        let config = ExtractionConfig::default();
        assert!(!config.todos.due_date_patterns.is_empty());
        assert!(config
            .todos
            .due_date_patterns
            .iter()
            .any(|p| p.pattern == "tomorrow" && p.days_offset == 1));
    }

    #[test]
    fn loads_extraction_config_from_toml() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("extraction.toml");
        let config = ExtractionConfig::default();
        config.save_to_path(&path).expect("save");

        let loaded = ExtractionConfig::load_at(&path).expect("load");
        assert_eq!(loaded, config);
    }
}
