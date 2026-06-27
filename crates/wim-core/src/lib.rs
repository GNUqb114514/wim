pub mod candidate;
pub mod component;
pub mod config;
pub mod context;
pub mod dict;
pub mod engine;
pub mod key;
pub mod pipeline;
pub mod schema;
pub mod session;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("配置错误: {0}")]
    Config(String),
    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),
    #[error("TOML 解析错误: {0}")]
    TomlParse(#[from] toml::de::Error),
    #[error("未知 schema: {0}")]
    UnknownSchema(String),
    #[error("词典错误: {0}")]
    Dict(String),
}
