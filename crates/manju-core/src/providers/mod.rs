pub mod http;
pub mod ollama;
pub mod openai_compatible;
pub mod registry;
pub mod schema;
pub mod traits;
pub mod types;

pub use registry::build_provider;
pub use schema::extract_and_validate_json;
pub use traits::{AiProvider, EmbeddingProvider};
pub use types::*;
