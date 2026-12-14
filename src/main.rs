mod config;
mod graph;
mod llm;
mod models;

use anyhow::Result;
use futures::stream::{self, StreamExt};
use graph::KnowledgeGraph;
use petgraph::visit::EdgeRef;
use reqwest::Client;

use config::Config;

use crate::llm::{extract_entities_and_relationships, generate_community_report, global_search};

#[tokio::main]
async fn main() -> Result<()> {
    let corpus = vec![
        r#"Transformer models use self-attention to relate all positions in a sequence
        simultaneously. The attention mechanism computes query, key, and value projections,
        then applies scaled dot-product attention. BERT introduced bidirectional
        pre-training, while GPT models use causal (left-to-right) attention masks."#,
        r#"Large language models are typically trained with the next-token prediction
        objective on massive text corpora. GPT-4 and Claude use reinforcement learning
        from human feedback (RLHF) to align model outputs with human preferences.
        Constitutional AI from Anthropic adds a self-critique step before RLHF."#,
        r#"Retrieval-augmented generation (RAG) combines a dense retrieval system with
        a generative language model. A query is encoded into an embedding, the nearest
        chunks are retrieved from a vector store such as FAISS or Pinecone, and the
        context is prepended to the LLM prompt. RAG reduces hallucination and allows
        knowledge to be updated without retraining."#,
        r#"Knowledge graphs represent facts as (subject, predicate, object) triples.
        Neo4j is a popular property graph database. SPARQL is used to query RDF graphs.
        Entity linking maps surface mentions to canonical graph nodes, and relation
        extraction populates the graph from unstructured text."#,
        r#"Quantisation reduces model size by representing weights in lower precision.
        INT8 and INT4 are common targets. GPTQ applies one-shot post-training
        quantisation using approximate second-order information. AWQ activates
        weight quantisation to preserve salient weights. Both methods keep accuracy
        close to the full-precision baseline."#,
        r#"The KV cache stores the key and value tensors from previous attention
        computations so they need not be recomputed at each decoding step. This trades
        memory for compute. For a 70B-parameter model with long contexts, the KV cache
        can exceed the size of the model weights themselves, making it a primary
        bottleneck for batch throughput."#,
        r#"Community detection algorithms partition graph nodes into groups with dense
        internal connections. The Louvain algorithm optimises modularity greedily.
        Leiden improves on Louvain by guaranteeing well-connected communities and
        avoiding poorly connected splits. Both algorithms are widely used for
        social network analysis and knowledge graph clustering."#,
        r#"Vector databases such as Weaviate, Qdrant, and Chroma store dense embeddings
        and support approximate nearest-neighbour search via HNSW or IVF indexing.
        They underpin semantic search, recommendation engines, and RAG pipelines.
        Hybrid search combines dense retrieval with sparse BM25 scoring."#,
    ];

    let config = Config::from_env()?;

    let ollama_url = &config.ollama_url;
    let model = &config.ollama_model;

    let client = Client::new();

    println!("Extracting entities and relationships...\n");

    let mut extractions: Vec<_> = stream::iter(corpus.iter().enumerate())
        .map(|(i, chunk)| {
            let client = &client;
            let ollama_url = ollama_url.to_string();
            let model = model.to_string();

            async move {
                println!("Processing chunk {}...", i + 1);

                let extraction =
                    extract_entities_and_relationships(client, &ollama_url, &model, chunk).await?;

                println!(
                    "  Chunk {}: {} entities, {} relationships",
                    i + 1,
                    extraction.entities.len(),
                    extraction.relationships.len()
                );

                Result::<(usize, _), anyhow::Error>::Ok((i, extraction))
            }
        })
        .buffer_unordered(2)
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .collect::<Result<Vec<_>>>()?;

    extractions.sort_by_key(|(i, _)| *i);

    let extractions: Vec<_> = extractions
        .into_iter()
        .map(|(_, extraction)| extraction)
        .collect();

    let total_entities: usize = extractions.iter().map(|e| e.entities.len()).sum();
    let total_relationships: usize = extractions.iter().map(|e| e.relationships.len()).sum();

    println!();
    println!(
        "Total before merging: {} entities, {} relationships",
        total_entities, total_relationships
    );

    let knowledge_graph = KnowledgeGraph::build(&extractions);

    println!(
        "\nGraph: {} nodes, {} edges",
        knowledge_graph.graph.node_count(),
        knowledge_graph.graph.edge_count()
    );

    println!("\nKnowledge Graph:");

    for node_index in knowledge_graph.graph.node_indices() {
        let node = &knowledge_graph.graph[node_index];

        println!("\n{} [{}]", node.name, node.entity_type);

        println!("  {}", node.description);

        for edge in knowledge_graph.graph.edges(node_index) {
            let target_index = edge.target();
            let target = &knowledge_graph.graph[target_index];
            let relationship = edge.weight();

            println!(
                "  -- {} ({:.2}) --> {}",
                relationship.description, relationship.strength, target.name
            );
        }
    }

    let communities = knowledge_graph.detect_communities();

    let community_groups = knowledge_graph.group_by_community(&communities);

    println!("\nCommunities:");

    for community in &community_groups {
        println!("\nCommunity {}:", community.id);

        for node_index in &community.members {
            let node = &knowledge_graph.graph[*node_index];

            println!("  - {}", node.name);
        }
    }

    println!("\nGenerating community reports...");

    let mut community_reports: Vec<_> = stream::iter(community_groups.iter().enumerate())
        .map(|(i, community)| {
            let client = &client;
            let knowledge_graph = &knowledge_graph;
            let ollama_url = ollama_url.to_string();
            let model = model.to_string();

            let community_id = community.id;

            let content = knowledge_graph.build_community_content(community);

            let members: Vec<String> = community
                .members
                .iter()
                .map(|node_index| knowledge_graph.graph[*node_index].name.clone())
                .collect();

            async move {
                println!("Generating report for Community {}...", community_id);

                let report = generate_community_report(
                    client,
                    &ollama_url,
                    &model,
                    community_id,
                    members,
                    &content,
                )
                .await?;

                Result::<(usize, _), anyhow::Error>::Ok((i, report))
            }
        })
        .buffer_unordered(2)
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .collect::<Result<Vec<_>>>()?;

    community_reports.sort_by_key(|(i, _)| *i);

    let community_reports: Vec<_> = community_reports
        .into_iter()
        .map(|(_, report)| report)
        .collect();

    println!(
        "\nGenerated {} community reports:\n",
        community_reports.len()
    );

    for report in &community_reports {
        println!("[Community {}] {}", report.community_id, report.title);
        println!("  Summary: {}", report.summary);
        println!("  Key themes: {}", report.key_themes.join(", "));
        println!(
            "  Top entities: {}",
            report
                .most_important_entities
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        );
        println!();
    }

    println!("\nRunning Global Search...\n");

    let query = "What are the main techniques for making LLMs more efficient and cost-effective?";

    let answer = global_search(&client, ollama_url, model, query, &community_reports, 0.3).await?;

    println!("\n========== GLOBAL SEARCH ANSWER ==========\n");
    println!("{}", answer);

    Ok(())
}
