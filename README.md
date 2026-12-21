# GraphRAG

A Rust implementation of Graph Retrieval-Augmented Generation (GraphRAG) using local LLM inference with Ollama.

GraphRAG combines knowledge graph construction, community detection, and hierarchical summarisation to answer questions using relationships and information extracted from a text corpus.

## Features

- **Entity Extraction:** Extracts entities, types, descriptions, and relationships from text using an LLM.
- **Knowledge Graph Construction:** Builds an undirected knowledge graph and merges duplicate entities and relationships.
- **Weighted Relationships:** Maintains relationship descriptions and aggregated edge strengths.
- **Community Detection:** Uses the weighted Louvain algorithm to identify communities within the knowledge graph.
- **Community Summarisation:** Generates structured summaries of detected communities.
- **Global Search:** Uses a map-reduce approach to identify relevant community information and synthesise a final answer.
- **Asynchronous Processing:** Processes entity extraction and community report generation concurrently with a configurable-in-code limit.

## Architecture

```text
Text Corpus
    |
    v
Entity & Relationship Extraction
    |
    v
Knowledge Graph Construction
    |
    v
Weighted Louvain Community Detection
    |
    v
Community Report Generation
    |
    v
Global Search
    |
    +----> Map: Evaluate community reports
    |
    +----> Reduce: Synthesize relevant information
    |
    v
Final Answer
```

## Tech Stack

| Technology | Purpose |
|---|---|
| Rust | Core implementation |
| Tokio | Asynchronous runtime |
| Reqwest | HTTP communication |
| Ollama | Local LLM inference |
| Petgraph | Graph data structures |
| Graphops | Weighted Louvain community detection |
| Serde | Serialization and deserialization |
| Futures | Asynchronous stream processing |
| Anyhow | Error handling |
| Dotenvy | Environment configuration |

## Project Structure

```text
Project-graphRAG/
├── src/
│   ├── main.rs
│   ├── config.rs
│   ├── graph.rs
│   ├── llm.rs
│   └── models.rs
├── .env.example
├── .gitignore
├── Cargo.toml
└── README.md
```

## Prerequisites

- Rust (stable toolchain)
- Cargo
- Ollama

## Installation

**1. Clone the repository**

```bash
git clone <repository-url>
cd Project-graphRAG
```

**2. Download the model**

```bash
ollama pull qwen3:4b-instruct
```

**3. Configure environment variables**

Create a `.env` file in the project root:

```env
OLLAMA_URL=http://localhost:11434
OLLAMA_MODEL=qwen3:4b-instruct
```

You can use `.env.example` as a template.

**4. Start Ollama**

Ensure the Ollama service is running and the selected model is available.

**5. Run**

```bash
cargo run
```

## Concurrency

The pipeline uses asynchronous stream processing to execute independent LLM requests concurrently.

- Entity extraction: maximum of 2 concurrent requests.
- Community report generation: maximum of 2 concurrent requests.

The implementation uses `buffer_unordered` to limit in-flight requests. Original indices are retained to restore input order before subsequent processing.

## Configuration

| Variable | Description | Default example |
|---|---|---|
| `OLLAMA_URL` | Ollama API base URL | `http://localhost:11434` |
| `OLLAMA_MODEL` | Model used for inference | `qwen3:4b-instruct` |

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE) for details.