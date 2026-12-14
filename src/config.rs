use anyhow::{Context, Ok, Result};

use std::env;

#[derive(Debug)]
pub struct Config {
    pub ollama_url: String,
    pub ollama_model: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenvy::dotenv().ok();

        let ollama_url = env::var("OLLAMA_URL")
            .context("OLLAMA_URL is not set")?;

        let ollama_model = env::var("OLLAMA_MODEL")
            .context("OLLAMA_MODEL is not set")?;

        Ok(Self { 
            ollama_url, 
            ollama_model 
        })
    }
}