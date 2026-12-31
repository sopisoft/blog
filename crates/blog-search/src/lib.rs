pub mod batch;
pub mod gemini;
pub mod hybrid;
pub mod vec1;

pub use batch::{content_hash, poll_pending_batches, sync_embeddings};
pub use gemini::{BatchMode, GeminiEmbedder};
pub use hybrid::fuse_rrf;
pub use vec1::{DEFAULT_MAX_DISTANCE, initialize_schema, knn_search, register_vec1};
