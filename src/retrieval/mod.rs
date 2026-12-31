pub mod base;
pub mod hybrid;
pub mod local_corpus;
pub mod openrag_client;
pub mod router;

pub use base::{format_context, Passage, PassageMeta, Retriever};
pub use local_corpus::LocalCorpusRetriever;
pub use router::KnowledgeBase;
