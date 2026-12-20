use async_openai::types::chat::{ChatCompletionToolChoiceOption, ReasoningEffort};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

use crate::config::{load_static_asset, StaticAsset};
use crate::domain::models::messages::{Message, MessageId};
use crate::domain::models::sampling::SamplingParams;
use crate::domain::models::search_params::SearchParams;
use crate::domain::models::tool::LLMTool;
use crate::domain::models::user::User;
use crate::infra::clients::llm_client::RunRoundParams;
use crate::services::knowledge_service::KnowledgeService;
use crate::services::search_service::SearchService;
use crate::services::tools::knowledge_base::{
    ExtractDocumentTool, SearchAllKbsTool, SearchInKbTool,
};

#[derive(Clone)]
pub struct RoundDefinition {
    pub prompt_template: String,
    pub tool_names: Vec<String>,
    pub max_llm_calls: usize,
    pub reasoning_effort: Option<ReasoningEffort>,
    pub sampling: SamplingParams,
    pub extra_body: Option<Value>,
    pub tool_choice: Option<ChatCompletionToolChoiceOption>,
    pub enable_thinking: bool,
    pub preserve_thinking: bool,
    /// Intermediate rounds are hidden from non-admin users; only the final
    /// answer round is shown. Admins still see every round.
    pub hidden: bool,
}

impl RoundDefinition {
    /// Build the LLM round params for this round: own behavior fields + run context.
    pub fn to_run_params(
        &self,
        system_prompt: String,
        history: Vec<Message>,
        tools: Vec<Box<dyn LLMTool>>,
        scenario_sampling: SamplingParams,
        round_index: usize,
        assistant_message_id: MessageId,
    ) -> RunRoundParams {
        RunRoundParams {
            system_prompt,
            history,
            tools,
            max_llm_calls: self.max_llm_calls,
            reasoning_effort: self.reasoning_effort.clone(),
            sampling: scenario_sampling.merge(&self.sampling),
            extra_body: self.extra_body.clone(),
            tool_choice: self.tool_choice.clone(),
            preserve_thinking: self.enable_thinking && self.preserve_thinking,
            hidden: self.hidden,
            message_id_override: (round_index == 0).then_some(assistant_message_id),
        }
    }
}

#[derive(Clone)]
pub struct ScenarioDefinition {
    pub name: &'static str,
    pub sampling_preset: Option<&'static str>,
    pub rounds: Vec<RoundDefinition>,
}

mod deep_research;
mod simple;

pub use deep_research::deep_research;
pub use simple::simple;

#[derive(Clone, Copy)]
pub struct ScenarioInfo {
    pub id: &'static str,
    pub icon: &'static str,
}

const SCENARIOS: &[ScenarioInfo] = &[
    ScenarioInfo {
        id: "simple",
        icon: "sparkles",
    },
    ScenarioInfo {
        id: "deep_research",
        icon: "compass",
    },
];

const ICON_EXTENSIONS: &[&str] = &["png", "svg", "webp", "jpg", "jpeg"];

pub fn list_scenarios() -> &'static [ScenarioInfo] {
    SCENARIOS
}

pub fn load_scenario_icons(dir: Option<&Path>) -> HashMap<String, StaticAsset> {
    let Some(dir) = dir else {
        return HashMap::new();
    };

    SCENARIOS
        .iter()
        .filter_map(|s| {
            let path = ICON_EXTENSIONS
                .iter()
                .map(|ext| dir.join(format!("{}.{}", s.id, ext)))
                .find(|path| path.try_exists().unwrap_or(false))?;
            load_static_asset(&path).map(|asset| (s.id.to_string(), asset))
        })
        .collect()
}

pub fn scenario_by_name(name: &str) -> Option<ScenarioDefinition> {
    match name {
        "simple" => Some(simple()),
        "deep_research" => Some(deep_research()),
        _ => None,
    }
}

pub fn create_tools(
    names: &[String],
    search_service: &SearchService,
    knowledge_service: &KnowledgeService,
    params: SearchParams,
    user: &User,
) -> Vec<Box<dyn LLMTool>> {
    names
        .iter()
        .filter_map(|name| create_tool(name, search_service, knowledge_service, params, user))
        .collect()
}

/// The full known tool set, shared by every round of every scenario.
///
/// The `tools` array is rendered into the prompt's system block, so keeping it
/// constant across rounds and scenarios lets the provider's prefix cache survive
/// round boundaries. Per-round tool access is controlled via `tool_choice` (not
/// rendered, no cache impact).
pub fn all_tools() -> Vec<String> {
    TOOL_PROJECTOR_NAMES
        .iter()
        .map(|name| name.to_string())
        .collect()
}

/// One instance per known tool name, used to project stored tool outputs for the LLM.
pub fn create_tool_projectors(
    search_service: &SearchService,
    knowledge_service: &KnowledgeService,
    params: SearchParams,
    user: &User,
) -> HashMap<String, Box<dyn LLMTool>> {
    TOOL_PROJECTOR_NAMES
        .iter()
        .filter_map(|name| {
            create_tool(name, search_service, knowledge_service, params, user)
                .map(|tool| (name.to_string(), tool))
        })
        .collect()
}

const TOOL_PROJECTOR_NAMES: &[&str] = &["search_in_all_kbs", "search_in_kb", "extract_document"];

fn create_tool(
    name: &str,
    search_service: &SearchService,
    knowledge_service: &KnowledgeService,
    params: SearchParams,
    user: &User,
) -> Option<Box<dyn LLMTool>> {
    let login = user.login();
    match name {
        "search_in_all_kbs" => Some(Box::new(SearchAllKbsTool::new(
            search_service.clone(),
            knowledge_service.clone(),
            params,
            login,
        ))),
        "search_in_kb" => Some(Box::new(SearchInKbTool::new(
            search_service.clone(),
            knowledge_service.clone(),
            params,
            login,
        ))),
        "extract_document" => Some(Box::new(ExtractDocumentTool::new(
            knowledge_service.clone(),
            login,
        ))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadpool_diesel::postgres::{Manager, Pool};
    use deadpool_diesel::Runtime;
    use secrecy::SecretString;

    use crate::domain::models::sampling::preset_by_name;

    use crate::config::{EmbeddingConfig, RerankConfig};
    use crate::domain::models::user::UserId;
    use crate::infra::clients::embedding_client::EmbeddingClient;
    use crate::infra::clients::qdrant_client::QdrantClient;
    use crate::infra::clients::rerank_client::RerankClient;
    use crate::services::chunking_service::ChunkingService;

    use std::sync::atomic::{AtomicU32, Ordering};

    static ICONS_COUNTER: AtomicU32 = AtomicU32::new(0);

    fn tempfile_icons_dir() -> std::path::PathBuf {
        let id = ICONS_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("chiroo-scenario-icons-{}-{id}", std::process::id()))
    }

    #[test]
    fn load_scenario_icons_finds_icon_by_convention() {
        let dir = tempfile_icons_dir();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("simple.png"), b"png-bytes").unwrap();

        let icons = load_scenario_icons(Some(&dir));

        let asset = icons.get("simple").expect("icon must be loaded");
        assert_eq!(asset.content_type, "image/png");
        assert!(!icons.contains_key("deep_research"));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_scenario_icons_prefers_extension_order() {
        let dir = tempfile_icons_dir();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("simple.svg"), b"svg-bytes").unwrap();
        std::fs::write(dir.join("simple.png"), b"png-bytes").unwrap();

        let icons = load_scenario_icons(Some(&dir));

        assert_eq!(icons["simple"].content_type, "image/png");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_scenario_icons_ignores_unrelated_files() {
        let dir = tempfile_icons_dir();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("foo.png"), b"foo").unwrap();

        let icons = load_scenario_icons(Some(&dir));

        assert!(icons.is_empty());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_scenario_icons_missing_dir_is_empty() {
        let icons = load_scenario_icons(Some(std::path::Path::new(
            "/nonexistent/chiroo-scenario-icons",
        )));

        assert!(icons.is_empty());
    }

    #[test]
    fn load_scenario_icons_none_dir_is_empty() {
        assert!(load_scenario_icons(None).is_empty());
    }

    #[test]
    fn simple_scenario_has_three_rounds() {
        let scenario = simple();
        assert_eq!(scenario.name, "simple");
        assert_eq!(scenario.rounds.len(), 3);
    }

    #[test]
    fn simple_round_1_forces_search_tool() {
        let scenario = simple();
        let r1 = &scenario.rounds[0];
        assert_eq!(r1.prompt_template, "simple/search.md");
        // All rounds share the same tool set to keep the provider prefix
        // cache warm across round boundaries; access is limited via tool_choice.
        assert!(r1.tool_names.contains(&"search_in_all_kbs".into()));
        assert_eq!(r1.reasoning_effort, Some(ReasoningEffort::None));
        assert_eq!(r1.max_llm_calls, 1);
        assert!(r1.sampling.is_empty());
        assert!(!r1.enable_thinking);
        assert!(!r1.preserve_thinking);
        assert!(r1.hidden);
        assert_eq!(
            r1.tool_choice,
            Some(
                async_openai::types::chat::ChatCompletionToolChoiceOption::Function(
                    async_openai::types::chat::ChatCompletionNamedToolChoice {
                        function: async_openai::types::chat::FunctionName {
                            name: "search_in_all_kbs".to_string(),
                        }
                    }
                )
            )
        );
    }

    #[test]
    fn simple_round_2_forces_extract_tool() {
        let scenario = simple();
        let r2 = &scenario.rounds[1];
        assert_eq!(r2.prompt_template, "simple/extract.md");
        assert!(r2.tool_names.contains(&"extract_document".into()));
        assert_eq!(r2.reasoning_effort, Some(ReasoningEffort::None));
        assert_eq!(r2.max_llm_calls, 1);
        assert!(r2.hidden);
        assert_eq!(
            r2.tool_choice,
            Some(
                async_openai::types::chat::ChatCompletionToolChoiceOption::Function(
                    async_openai::types::chat::ChatCompletionNamedToolChoice {
                        function: async_openai::types::chat::FunctionName {
                            name: "extract_document".to_string(),
                        }
                    }
                )
            )
        );
    }

    #[test]
    fn simple_round_3_is_answer_no_tool_calls() {
        let scenario = simple();
        let r3 = &scenario.rounds[2];
        assert_eq!(r3.prompt_template, "simple/answer.md");
        // Tools stay listed (for prefix-cache stability) but `none` forbids calls.
        assert!(!r3.tool_names.is_empty());
        assert_eq!(r3.reasoning_effort, Some(ReasoningEffort::None));
        assert!(!r3.hidden);
        assert_eq!(
            r3.tool_choice,
            Some(
                async_openai::types::chat::ChatCompletionToolChoiceOption::Mode(
                    async_openai::types::chat::ToolChoiceOptions::None
                )
            )
        );
    }

    #[test]
    fn simple_all_rounds_share_the_same_tool_set() {
        let scenario = simple();
        let all = all_tools();
        for round in &scenario.rounds {
            assert_eq!(round.tool_names, all);
        }
    }

    #[test]
    fn deep_research_scenario_has_three_rounds() {
        let scenario = deep_research();
        assert_eq!(scenario.name, "deep_research");
        assert_eq!(scenario.rounds.len(), 3);
    }

    #[test]
    fn deep_research_round_1_forces_search_tool() {
        let scenario = deep_research();
        let r1 = &scenario.rounds[0];
        assert_eq!(r1.prompt_template, "deep_research/search.md");
        // All rounds share the same tool set to keep the provider prefix
        // cache warm across round boundaries; access is limited via tool_choice.
        assert_eq!(
            r1.tool_names,
            vec![
                "search_in_all_kbs".to_string(),
                "search_in_kb".to_string(),
                "extract_document".to_string(),
            ]
        );
        assert!(r1.reasoning_effort.is_some());
        assert_eq!(r1.max_llm_calls, 1);
        assert!(r1.enable_thinking);
        assert!(r1.preserve_thinking);
        assert!(r1.hidden);
        assert_eq!(
            r1.tool_choice,
            Some(
                async_openai::types::chat::ChatCompletionToolChoiceOption::Function(
                    async_openai::types::chat::ChatCompletionNamedToolChoice {
                        function: async_openai::types::chat::FunctionName {
                            name: "search_in_all_kbs".to_string(),
                        }
                    }
                )
            )
        );
    }

    #[test]
    fn deep_research_all_rounds_share_the_same_tool_set() {
        let scenario = deep_research();
        let all = vec![
            "search_in_all_kbs".to_string(),
            "search_in_kb".to_string(),
            "extract_document".to_string(),
        ];
        for round in &scenario.rounds {
            assert_eq!(round.tool_names, all);
        }
    }

    #[test]
    fn deep_research_round_2_has_both_tools() {
        let scenario = deep_research();
        let r2 = &scenario.rounds[1];
        assert_eq!(r2.prompt_template, "deep_research/explore.md");
        assert!(r2.tool_names.contains(&"search_in_all_kbs".into()));
        assert!(r2.tool_names.contains(&"search_in_kb".into()));
        assert!(r2.tool_names.contains(&"extract_document".into()));
        assert!(r2.tool_choice.is_some());
        assert!(r2.enable_thinking);
        assert!(r2.preserve_thinking);
        assert!(r2.hidden);
    }

    #[test]
    fn deep_research_round_3_is_answer_no_tool_calls() {
        let scenario = deep_research();
        let r3 = &scenario.rounds[2];
        assert_eq!(r3.prompt_template, "deep_research/answer.md");
        // Tools stay listed (for prefix-cache stability) but `none` forbids calls.
        assert!(!r3.tool_names.is_empty());
        assert!(!r3.hidden);
        assert_eq!(
            r3.tool_choice,
            Some(
                async_openai::types::chat::ChatCompletionToolChoiceOption::Mode(
                    async_openai::types::chat::ToolChoiceOptions::None
                )
            )
        );
    }

    #[test]
    fn scenarios_reference_defined_sampling_presets() {
        for scenario in [simple(), deep_research()] {
            let Some(name) = scenario.sampling_preset else {
                panic!(
                    "scenario '{}' must reference a sampling preset",
                    scenario.name
                );
            };
            assert!(
                preset_by_name(name).is_some(),
                "scenario '{}' must reference a defined preset, found '{}'",
                scenario.name,
                name
            );
        }
    }

    #[test]
    fn scenario_rounds_inherit_scenario_sampling_by_default() {
        let simple = simple();
        assert!(simple.rounds.iter().all(|r| r.sampling.is_empty()));
        let deep = deep_research();
        assert!(deep.rounds.iter().all(|r| r.sampling.is_empty()));
    }

    #[test]
    fn scenario_by_name_resolves_known_ids() {
        assert_eq!(scenario_by_name("simple").unwrap().name, "simple");
        assert_eq!(
            scenario_by_name("deep_research").unwrap().name,
            "deep_research"
        );
    }

    #[test]
    fn scenario_by_name_unknown_returns_none() {
        assert!(scenario_by_name("Qwen3.6-27B").is_none());
        assert!(scenario_by_name("deep-research-v1").is_none());
        assert!(scenario_by_name("").is_none());
    }

    #[test]
    fn list_scenarios_returns_metadata() {
        let scenarios = list_scenarios();
        assert_eq!(scenarios.len(), 2);
        let simple = scenarios
            .iter()
            .find(|s| s.id == "simple")
            .expect("simple scenario must be listed");
        assert_eq!(simple.id, "simple");
        assert_eq!(simple.icon, "sparkles");
    }

    fn make_user() -> User {
        User {
            id: UserId(uuid::Uuid::new_v4()),
            sso_id: "sso".into(),
            sso_provider: "oidc".into(),
            name: None,
            username: "test".into(),
            email: None,
            avatar_url: None,
            admin: false,
            locked: false,
            created_at: chrono::NaiveDateTime::MIN,
            last_login_at: None,
        }
    }

    #[test]
    fn create_tools_returns_correct_instances() {
        let search = make_search_service();
        let knowledge = make_knowledge_service();
        let user = make_user();
        let tools = create_tools(
            &[
                "search_in_all_kbs".into(),
                "search_in_kb".into(),
                "extract_document".into(),
            ],
            &search,
            &knowledge,
            test_search_params(),
            &user,
        );
        assert_eq!(tools.len(), 3);
    }

    #[test]
    fn create_tools_skips_unknown() {
        let search = make_search_service();
        let knowledge = make_knowledge_service();
        let user = make_user();
        let tools = create_tools(
            &["search_in_kb".into(), "nonexistent".into()],
            &search,
            &knowledge,
            test_search_params(),
            &user,
        );
        assert_eq!(tools.len(), 1);
    }

    #[test]
    fn create_tools_empty() {
        let search = make_search_service();
        let knowledge = make_knowledge_service();
        let user = make_user();
        let tools = create_tools(&[], &search, &knowledge, test_search_params(), &user);
        assert!(tools.is_empty());
    }

    fn make_pool() -> Pool {
        let manager = Manager::new(
            "postgres://chiroo:1234@127.0.0.1/chiroo_tests".to_string(),
            Runtime::Tokio1,
        );
        Pool::builder(manager)
            .build()
            .expect("failed to build pool")
    }

    fn make_embedding_client() -> EmbeddingClient {
        EmbeddingClient::new(&EmbeddingConfig {
            base_url: "http://localhost:11434/v1".into(),
            api_key: SecretString::new("not-needed".to_string().into_boxed_str()),
            model: "EMBEDDINGS".into(),
            dimensions: 1024,
        })
    }

    fn make_qdrant_client() -> QdrantClient {
        QdrantClient::new(
            "http://127.0.0.1:6334",
            None,
            "test".to_string(),
            std::time::Duration::from_secs(30),
        )
        .expect("failed to create Qdrant client")
    }

    fn make_knowledge_service() -> KnowledgeService {
        KnowledgeService::new(
            make_pool(),
            ChunkingService::new(128, 512),
            make_qdrant_client(),
            make_embedding_client(),
            1024,
        )
    }

    fn make_search_service() -> SearchService {
        SearchService::new(
            make_embedding_client(),
            make_qdrant_client(),
            RerankClient::new(&RerankConfig {
                base_url: "http://localhost:11434/v1".into(),
                api_key: SecretString::new("".to_string().into_boxed_str()),
                model: "RERANKER".into(),
            })
            .expect("failed to create Rerank client"),
        )
    }

    fn test_search_params() -> SearchParams {
        SearchParams::try_new(10, 30, 7, 0.5, true).expect("valid test params")
    }
}
