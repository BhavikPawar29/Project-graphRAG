use anyhow::{Context, Ok, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::models::{ComunityReport, Extraction};

const OLLAMA_URL: &str = "http://localhost:11434/api/chat";

const EXTRACTION_PROMPT: &str = r#"
You are an information-extraction assistant.

Given a text passage, extract all named entities and the relationships between them.

Return ONLY valid JSON with this exact structure:

{
  "entities": [
    {
      "name": "...",
      "type": "...",
      "description": "..."
    }
  ],
  "relationships": [
    {
      "source": "...",
      "target": "...",
      "description": "...",
      "strength": 0.0
    }
  ]
}

Rules:
- "type" should be one of:
  MODEL, TECHNIQUE, CONCEPT, TOOL, ALGORITHM, METRIC
- "strength" is a float from 0 to 1 indicating how strongly
  the entities are related
- Entity names should be canonical
- Only include relationships explicitly supported by the text
"#;

const REPORT_PROMPT: &str = r#"
You are summarising a community of related AI/ML concepts from a knowledge graph.

Given the list of entities (with descriptions) and their relationships, write a concise community report.

Return ONLY valid JSON:
{
  "title": "...",
  "summary": "...",
  "key_themes": ["...", "..."],
  "most_important_entities": ["...", "..."]
}
"#;

#[derive(Debug, Serialize)]
struct OllamaRequest {
    model: String,
    messages: Vec<Message>,
    stream: bool,
    format: String,
    options: OllamaOptions,
}

#[derive(Debug, Serialize)]
struct Message {
    role: String,
    content: String,
}

#[derive(Debug, Serialize)]
struct OllamaOptions {
    temperature: f32,
}

#[derive(Debug, Deserialize)]
struct OllamaResponse {
    message: OllamaMessage,
}

#[derive(Debug, Deserialize)]
struct OllamaMessage {
    content: String,
}

#[derive(Debug, Deserialize)]
struct CommunityReportContent {
    title: String,
    summary: String,
    key_themes: Vec<String>,
    most_important_entities: Vec<String>,
}

pub async fn extract_entities_and_relationships(
    client: &Client,
    model: &str,
    chunk: &str,
) -> Result<Extraction> {
    let request = OllamaRequest {
        model: model.to_string(),
        messages: vec![
            Message {
                role: "system".to_string(),
                content: EXTRACTION_PROMPT.to_string(),
            },
            Message {
                role: "user".to_string(),
                content: format!("Text:\n{}", chunk),
            },
        ],

        stream: false,

        format: "json".to_string(),

        options: OllamaOptions { temperature: 0.0 },
    };

    let response = client
        .post(OLLAMA_URL)
        .json(&request)
        .send()
        .await
        .context("Failed to contact Ollama")?;

    let response = response
        .error_for_status()
        .context("Ollama returned an error")?;

    let ollama_response: OllamaResponse = response
        .json()
        .await
        .context("Failed to parse Ollama reponse")?;

    let extraction: Extraction = serde_json::from_str(&ollama_response.message.content)
        .context("LLM returned invalied extraction JSON")?;

    Ok(extraction)
}

pub async fn generate_community_report(
    client: &Client,
    model: &str,
    community_id: usize,
    members: Vec<String>,
    content: &str,
) -> Result<ComunityReport> {
    let request = OllamaRequest {
        model: model.to_string(),
        messages: vec![
            Message {
                role: "system".to_string(),
                content: REPORT_PROMPT.to_string(),
            },
            Message {
                role: "user".to_string(),
                content: content.to_string(),
            },
        ],

        stream: false,
        format: "json".to_string(),
        options: OllamaOptions { temperature: (0.0) },
    };

    let response = client
        .post(OLLAMA_URL)
        .json(&request)
        .send()
        .await?
        .error_for_status()?
        .json::<OllamaResponse>()
        .await?;

    let report_content: CommunityReportContent = serde_json::from_str(&response.message.content)?;

    // println!(
    //     "\n--- RAW COMMUNITY REPORT ---\n{}\n",
    //     response.message.content
    // );

    // let report_content: CommunityReportContent = serde_json::from_str(&response.message.content)?;

    Ok(ComunityReport {
        title: report_content.title,
        summary: report_content.summary,
        key_themes: report_content.key_themes,
        most_important_entities: report_content.most_important_entities,
        community_id,
        members,
    })
}
