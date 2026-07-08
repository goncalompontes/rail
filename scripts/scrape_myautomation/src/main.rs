//! Scrape GitHub for real-world `myAutomation.h` EXRAIL files.
//!
//! Searches GitHub code for files named `myAutomation.h`, downloads
//! up to 50 unique examples, deduplicates by SHA-256, categorizes
//! them by size / SEQUENCE count / complexity, and saves them to
//! `scripts/myautomation_pool/`.
//!
//! Usage:
//!   GITHUB_TOKEN=ghp_... cargo run --release
//!
//! Without a token the script works but is subject to stricter
//! GitHub rate limits (60 requests/hour for unauthenticated use).

use std::collections::HashMap;
use std::path::PathBuf;

use reqwest::header::{ACCEPT, AUTHORIZATION, USER_AGENT};
use serde::Deserialize;
use serde::Serialize;
use sha2::{Digest, Sha256};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Where downloaded files land (relative to cwd).
const POOL_DIR: &str = "scripts/myautomation_pool";

/// Hard cap on unique files to download.
const MAX_RESULTS: usize = 50;

/// Results per GitHub API page.
const PER_PAGE: u8 = 50;

// ---------------------------------------------------------------------------
// Serde types for the GitHub Code Search API response
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(rename = "total_count")]
    total_count: u64,
    items: Vec<SearchItem>,
}

#[derive(Debug, Deserialize)]
struct SearchItem {
    #[allow(dead_code)]
    name: String,
    path: String,
    #[serde(rename = "html_url")]
    html_url: String,
    repository: RepoInfo,
}

#[derive(Debug, Deserialize)]
struct RepoInfo {
    #[serde(rename = "full_name")]
    full_name: String,
    #[serde(rename = "default_branch")]
    default_branch: Option<String>,
}

// ---------------------------------------------------------------------------
// Our own types
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
struct FileEntry {
    sha256: String,
    source_url: String,
    source_repo: String,
    source_path: String,
    size_bytes: usize,
    size_category: String,
    sequence_count: usize,
    complexity: String,
    saved_path: String,
}

#[derive(Debug, Default, Serialize)]
struct Summary {
    total_fetched: usize,
    unique_files: usize,
    duplicates_skipped: usize,
    small: usize,
    medium: usize,
    large: usize,
    basic: usize,
    intermediate: usize,
    advanced: usize,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Compute the SHA-256 digest of a byte slice.
fn sha256_digest(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

/// Count `SEQUENCE(` occurrences (case-insensitive).
fn count_sequences(body: &str) -> usize {
    body.to_lowercase().matches("sequence(").count()
}

/// Classify complexity by examining the EXRAIL content.
///
/// - basic:         only turnout directives (THROW, CLOSE)
/// - intermediate:  movement directives (FWD, REV, AT, WAIT, STOP)
/// - advanced:      function definitions (void ...()), variables, etc.
fn classify_complexity(body: &str) -> &'static str {
    let lower = body.to_lowercase();

    let has_functions = lower.contains("void ") || lower.contains("int ")
        || lower.contains("string ") || lower.contains("bool ");

    let has_movement = lower.contains("fwd(") || lower.contains("rev(")
        || lower.contains("at(") || lower.contains("wait(")
        || lower.contains("stop(");

    if has_functions {
        "advanced"
    } else if has_movement {
        "intermediate"
    } else {
        "basic"
    }
}

/// Categorise by file size.
fn size_category(bytes: usize) -> &'static str {
    if bytes < 5 * 1024 {
        "small"
    } else if bytes <= 50 * 1024 {
        "medium"
    } else {
        "large"
    }
}

/// Extract owner and repo name from `full_name` (format: `owner/repo`).
fn parse_repo(full_name: &str) -> Option<(&str, &str)> {
    let mut parts = full_name.splitn(2, '/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    Some((owner, repo))
}

// ---------------------------------------------------------------------------
// GitHub API interaction
// ---------------------------------------------------------------------------

/// Build an authenticated `reqwest::Client`.
fn build_client(token: Option<&str>) -> reqwest::Client {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(USER_AGENT, "scrape-myautomation/0.1".parse().unwrap());
    headers.insert(ACCEPT, "application/vnd.github.v3+json".parse().unwrap());
    if let Some(t) = token {
        let bearer = format!("Bearer {t}");
        headers.insert(AUTHORIZATION, bearer.parse().unwrap());
    }
    reqwest::Client::builder()
        .default_headers(headers)
        .build()
        .expect("reqwest::Client::build")
}

/// Search GitHub code for `myAutomation.h`.
async fn search_code(
    client: &reqwest::Client,
) -> Result<Vec<SearchItem>, Box<dyn std::error::Error>> {
    let query = "filename:myAutomation.h";
    let url = format!(
        "https://api.github.com/search/code?q={}&per_page={}",
        urlencoding(query),
        PER_PAGE,
    );

    let resp: SearchResponse = client
        .get(&url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    println!(
        "Found {} total result(s), fetching up to {} unique files...",
        resp.total_count, MAX_RESULTS,
    );

    Ok(resp.items)
}

/// Percent-encode a query string for a URL path.
fn urlencoding(s: &str) -> String {
    // Simple manual encoding for the characters we care about.
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b'-' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            b':' => out.push_str("%3A"),
            b'/' => out.push_str("%2F"),
            b'\\' => out.push_str("%5C"),
            b'(' => out.push_str("%28"),
            b')' => out.push_str("%29"),
            _ => {
                for byte in std::ascii::escape_default(b) {
                    out.push(byte as char);
                }
            }
        }
    }
    out
}

/// Fetch the raw content of a file from GitHub's raw content CDN.
///
/// Tries `main` first, then `master`, then the repo's advertised default
/// branch. Returns `None` if none of the branches work.
async fn fetch_raw(
    client: &reqwest::Client,
    owner: &str,
    repo: &str,
    path: &str,
    default_branch: Option<&str>,
) -> Result<Option<Vec<u8>>, Box<dyn std::error::Error>> {
    // Collect branches to try, most likely first.
    let mut branches: Vec<&str> = Vec::new();
    // Always try main first.
    branches.push("main");
    // Then master if different.
    if default_branch.map_or(true, |b| b != "main") {
        branches.push("master");
    }
    // Then the explicit default branch (may be custom like "develop").
    if let Some(b) = default_branch {
        if b != "main" && b != "master" {
            branches.push(b);
        }
    }
    // Remove duplicates while preserving order.
    branches.dedup();

    for branch in &branches {
        let raw_url = format!(
            "https://raw.githubusercontent.com/{owner}/{repo}/{branch}/{path}"
        );
        let resp = client.get(&raw_url).send().await?;
        if resp.status().is_success() {
            let bytes = resp.bytes().await?.to_vec();
            return Ok(Some(bytes));
        }
    }

    Ok(None)
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // ---- 1. Setup ---------------------------------------------------------
    let token = std::env::var("GITHUB_TOKEN").ok();
    if token.is_none() {
        eprintln!(
            "warning: GITHUB_TOKEN not set — unauthenticated rate limits \
             apply (60 req/hr). Set GITHUB_TOKEN for higher limits."
        );
    }
    let client = build_client(token.as_deref());

    // ---- 2. Output directory ----------------------------------------------
    let pool_dir = PathBuf::from(POOL_DIR);
    std::fs::create_dir_all(&pool_dir)
        .map_err(|e| format!("could not create `{}`: {e}", pool_dir.display()))?;

    let manifest_path = pool_dir.join("manifest.json");

    // ---- 3. Search --------------------------------------------------------
    let items = search_code(&client).await?;

    if items.is_empty() {
        eprintln!("No results found. Exiting.");
        return Ok(());
    }

    // ---- 4. Download, dedup, categorise -----------------------------------
    let mut seen_hashes: HashMap<String, bool> = HashMap::new();
    let mut entries: Vec<FileEntry> = Vec::new();
    let mut summary = Summary::default();

    for item in &items {
        if entries.len() >= MAX_RESULTS {
            break;
        }

        let full_name = &item.repository.full_name;
        let (owner, repo) = match parse_repo(full_name) {
            Some(p) => p,
            None => continue,
        };

        println!(
            "  [{}/{}] {}  ({})",
            entries.len() + 1,
            items.len(),
            item.path,
            full_name,
        );

        let raw_bytes = match fetch_raw(
            &client,
            owner,
            repo,
            &item.path,
            item.repository.default_branch.as_deref(),
        )
        .await
        {
            Ok(Some(b)) => b,
            Ok(None) => {
                eprintln!("    error: could not fetch (tried main, master, default branch)");
                continue;
            }
            Err(e) => {
                eprintln!("    error fetching: {e}");
                continue;
            }
        };

        summary.total_fetched += 1;

        // Deduplicate by SHA-256.
        let hash = sha256_digest(&raw_bytes);
        if seen_hashes.contains_key(&hash) {
            summary.duplicates_skipped += 1;
            continue;
        }
        seen_hashes.insert(hash.clone(), true);

        let body = String::from_utf8_lossy(&raw_bytes);
        let size_bytes = raw_bytes.len();
        let seq_count = count_sequences(&body);
        let complexity = classify_complexity(&body);
        let size_cat = size_category(size_bytes);

        // Save file.
        let filename = format!("{}.h", &hash[..16]);
        let save_path = pool_dir.join(&filename);
        std::fs::write(&save_path, &raw_bytes)?;

        // Accumulate stats.
        match size_cat {
            "small" => summary.small += 1,
            "medium" => summary.medium += 1,
            _ => summary.large += 1,
        }
        match complexity {
            "basic" => summary.basic += 1,
            "intermediate" => summary.intermediate += 1,
            _ => summary.advanced += 1,
        }

        entries.push(FileEntry {
            sha256: hash,
            source_url: item.html_url.clone(),
            source_repo: full_name.clone(),
            source_path: item.path.clone(),
            size_bytes,
            size_category: size_cat.to_string(),
            sequence_count: seq_count,
            complexity: complexity.to_string(),
            saved_path: filename,
        });
    }

    summary.unique_files = entries.len();

    // ---- 5. Write manifest ------------------------------------------------
    let manifest = serde_json::to_string_pretty(&entries)?;
    std::fs::write(&manifest_path, &manifest)?;

    // ---- 6. Summary -------------------------------------------------------
    println!();
    println!("═══════════════════════════════════════════");
    println!("  Scrape complete");
    println!("═══════════════════════════════════════════");
    println!("  Total results from search     {:<6}", items.len());
    println!("  Successfully fetched          {:<6}", summary.total_fetched);
    println!("  Duplicates skipped            {:<6}", summary.duplicates_skipped);
    println!("  Unique files saved            {:<6}", summary.unique_files);
    println!();
    println!("  By size:");
    println!("    small    (< 5 KB)           {:<6}", summary.small);
    println!("    medium   (5 – 50 KB)        {:<6}", summary.medium);
    println!("    large    (> 50 KB)          {:<6}", summary.large);
    println!();
    println!("  By complexity:");
    println!("    basic     (THROW/CLOSE)      {:<6}", summary.basic);
    println!("    intermed. (+ movement)       {:<6}", summary.intermediate);
    println!("    advanced  (+ functions)      {:<6}", summary.advanced);
    println!();
    println!("  Files → {}/", pool_dir.display());
    println!("  Manifest → {}", manifest_path.display());
    println!("═══════════════════════════════════════════");

    Ok(())
}
