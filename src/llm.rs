use std::vec;

use anyhow::{Context, Ok, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::models::{ComunityReport, Extraction, MapResult, RelevantPoints};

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

const MAP_PROMPT: &str = r#"
You are analysing a community report to help answer a user query.

If this report is relevant to the query, extract the key points that address it.

Return ONLY valid JSON:
{
    "relevant": true,
    "key_points": ["...", "..."],
    "relevance_score": 0.0
}

If not relevant:
{"relevant": false, "key_points": [], "relevance_score": 0.0}
"#;

const REDUCE_PROMPT: &str = r#"
You are synthesising partial answers from multiple community reports
to answer a user's question comprehensively.

Produce a well-structured, thorough answer in natural language.
Use paragraphs and bullet points where appropriate.
Avoid repetition.
Cite the community titles where relevant.

Do NOT return JSON.
Do NOT use a JSON object or array.
"#;

#[derive(Debug, Serialize)]
struct OllamaRequest {
    model: String,
    messages: Vec<Message>,
    stream: bool,
    format: Option<String>,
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
    ollama_url: &str,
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

        format: Some("json".to_string()),

        options: OllamaOptions { temperature: 0.0 },
    };

    let response = client
        .post(format!("{}/api/chat", ollama_url))
        .json(&request)
        .send()
        .await
        .context("Failed to contact Ollama during entity extraction")?
        .error_for_status()
        .context("Ollama returned an error during entity extraction")?;

    let ollama_response: OllamaResponse = response
        .json()
        .await
        .context("Failed to parse Ollama response during entity extraction")?;

    let extraction: Extraction = serde_json::from_str(&ollama_response.message.content)
        .context("LLM returned invalied extraction JSON")?;

    Ok(extraction)
}

pub async fn generate_community_report(
    client: &Client,
    ollama_url: &str,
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
        format: Some("json".to_string()),
        options: OllamaOptions { temperature: (0.0) },
    };

    let response = client
        .post(format!("{}/api/chat", ollama_url))
        .json(&request)
        .send()
        .await
        .context("Failed to contact Ollama during community report generation")?
        .error_for_status()
        .context("Ollama returned an error during community report generation")?
        .json::<OllamaResponse>()
        .await
        .context("Failed to parse Ollama response during community report generation")?;

    let report_content: CommunityReportContent = serde_json::from_str(&response.message.content)
        .context("LLM returned invalid community report JSON")?;

    Ok(ComunityReport {
        title: report_content.title,
        summary: report_content.summary,
        key_themes: report_content.key_themes,
        most_important_entities: report_content.most_important_entities,
        community_id,
        members,
    })
}

pub async fn map_community_report(
    client: &Client,
    ollama_url: &str,
    model: &str,
    query: &str,
    report: &ComunityReport,
) -> Result<MapResult> {
    let report_text = format!(
        "Title: {}\n\
         Summary: {}\n\
         Key themes: {}\n\
         Important entities: {}",
        report.title,
        report.summary,
        report.key_themes.join(", "),
        report.most_important_entities.join(", "),
    );

    let request = OllamaRequest {
        model: model.to_string(),
        messages: vec![
            Message {
                role: "system".to_string(),
                content: MAP_PROMPT.to_string(),
            },
            Message {
                role: "user".to_string(),
                content: format!("Query: {}\n\nReport:\n{}", query, report_text),
            },
        ],

        stream: false,
        format: Some("json".to_string()),
        options: OllamaOptions { temperature: 0.0 },
    };

    let response = client
        .post(format!("{}/api/chat", ollama_url))
        .json(&request)
        .send()
        .await
        .context("Failed to contact Ollama during map stage")?
        .error_for_status()
        .context("Ollama returned an error during map stage")?
        .json::<OllamaResponse>()
        .await
        .context("Failed to parse Ollama response during map stage")?;

    let result: MapResult = serde_json::from_str(&response.message.content)
        .context("LLM returned invalid map result JSON")?;

    Ok(result)
}

pub async fn map_all_communities(
    client: &Client,
    ollama_url: &str,
    model: &str,
    query: &str,
    reports: &[ComunityReport],
    relevancethreshold: f32,
) -> Result<Vec<RelevantPoints>> {
    let mut relevant_points = Vec::new();

    println!("Processing {} communities...\n", reports.len());

    for report in reports {
        let result = map_community_report(client, ollama_url, model, query, report).await?;

        let is_relevant = result.relevant && result.relevance_score > relevancethreshold;

        let status = if is_relevant { "RELEVANT" } else { "SKIPPED" };

        println!(
            "[{}] {} (score={:.2})",
            status, report.title, result.relevance_score
        );

        if is_relevant {
            relevant_points.push(RelevantPoints {
                community: report.title.clone(),
                points: result.key_points,
                score: result.relevance_score,
            });
        }
    }

    Ok(relevant_points)
}

pub async fn reduce_answer(
    client: &Client,
    ollama_url: &str,
    model: &str,
    query: &str,
    mut relevant_points: Vec<RelevantPoints>,
) -> Result<String> {
    if relevant_points.is_empty() {
        return Ok("No relevant communities found for this query.".to_string());
    }

    relevant_points.sort_by(|a, b| b.score.total_cmp(&a.score));

    let context = relevant_points
        .iter()
        .map(|item| {
            format!(
                "From '{}': \n '{}'",
                item.community,
                item.points
                    .iter()
                    .map(|point| format!("- {}", point))
                    .collect::<Vec<String>>()
                    .join("\n")
            )
        })
        .collect::<Vec<String>>()
        .join("\n\n");

    let request = OllamaRequest {
        model: model.to_string(),
        messages: vec![
            Message {
                role: "system".to_string(),
                content: REDUCE_PROMPT.to_string(),
            },
            Message {
                role: "user".to_string(),
                content: format!("Query: {}\n\nPartial answers:\n{}", query, context),
            },
        ],

        stream: false,
        format: None,
        options: OllamaOptions { temperature: 0.3 },
    };

    let response = client
        .post(format!("{}/api/chat", ollama_url))
        .json(&request)
        .send()
        .await
        .context("Failed to contact Ollama during reduce stage")?
        .error_for_status()
        .context("Ollama returned an error during reduce stage")?
        .json::<OllamaResponse>()
        .await
        .context("Failed to parse Ollama response during reduce stage")?;

    Ok(response.message.content)
}

pub async fn global_search(
    client: &Client,
    ollama_url: &str,
    model: &str,
    query: &str,
    reports: &[ComunityReport],
    relevancethreshold: f32,
) -> Result<String> {
    println!("Global Search '{}'", query);

    let relevant_points = map_all_communities(
        client,
        ollama_url,
        model,
        query,
        reports,
        relevancethreshold,
    )
    .await
    .context("Global search failed during the map stage")?;

    println!("\nFound {} relevant communities.", relevant_points.len());

    let answer = reduce_answer(client, ollama_url, model, query, relevant_points)
        .await
        .context("Global search failed during the reduce stage")?;

    Ok(answer)
}
