//! The manga engine: source definitions, the six questions a reader asks of a source, and the
//! means to test a definition against recorded pages.

pub mod book;
pub mod check;
pub mod crypt;
pub mod date;
pub mod def;
pub mod downloads;
pub mod eval;
pub mod fetch;
pub mod http;
pub mod link;
pub mod local;
pub mod model;
pub mod picks;
pub mod repo;
pub mod share;
pub mod source;
pub mod store;
pub mod template;
pub mod theme;
pub mod voice;
pub mod woof;
mod woof_text;

pub use def::SourceDef;
pub use source::Source;
