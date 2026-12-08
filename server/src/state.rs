use crate::config::{Config, StaticAsset};
use crate::infra::clients::embedding_client::EmbeddingClient;
use crate::infra::clients::qdrant_client::QdrantClient;
use crate::infra::clients::rerank_client::RerankClient;
use crate::services::ai_service::AiService;
use crate::services::auth_service::AuthService;
use crate::services::banner_service::BannerService;
use crate::services::chat_service::ChatService;
use crate::services::chunking_service::ChunkingService;
use crate::services::knowledge_service::KnowledgeService;
use crate::services::scenario_service::ScenarioService;
use crate::services::search_service::SearchService;
use crate::services::statistics_service::StatisticsService;
use crate::services::suggestion_service::SuggestionService;
use crate::services::user_service::UserService;
use crate::services::vote_service::VoteService;

#[derive(Clone)]
pub struct AppState {
    pub config: &'static Config,
    pub banner_service: BannerService,
    pub chat_service: ChatService,
    pub scenario_service: ScenarioService,
    pub vote_service: VoteService,
    pub ai_service: AiService,
    pub auth_service: AuthService,
    pub user_service: UserService,
    pub knowledge_service: KnowledgeService,
    pub search_service: SearchService,
    pub suggestion_service: SuggestionService,
    pub statistics_service: StatisticsService,
    pub qdrant_client: QdrantClient,
    pub embedding_client: EmbeddingClient,
    pub rerank_client: RerankClient,
    pub chunking_service: ChunkingService,
    pub localizations: std::collections::HashMap<String, serde_json::Value>,
    pub scenario_icons: std::collections::HashMap<String, StaticAsset>,
}
