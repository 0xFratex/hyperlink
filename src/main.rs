//! Hyperlink - Wikipedia Scraper for LLM Training Data
//!
//! A tool to fetch random Wikipedia articles and format them for LLM training.

use anyhow::{Context, Result};
use chrono::Utc;
use clap::{Parser, ValueEnum};
use csv::Writer;
use indicatif::{ProgressBar, ProgressStyle};
use reqwest::header::{HeaderMap, HeaderValue};
use scraper::{ElementRef, Html};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Write as IoWrite;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::time::sleep;

// ============================================================================
// CLI Arguments
// ============================================================================

/// Hyperlink - Wikipedia Scraper for LLM Training Data
#[derive(Parser, Debug)]
#[command(name = "hyperlink")]
#[command(author = "Hyperlink Team")]
#[command(version = "1.0.0")]
#[command(about = "Scrapes random Wikipedia articles for LLM training data")]
#[command(long_about = "
Hyperlink fetches random Wikipedia articles and formats them for LLM training.
It extracts clean, well-structured content including title, summary, sections,
and metadata. Output can be formatted as JSON or CSV.

Examples:
  hyperlink -n 100 -o articles.json
  hyperlink -n 50 -f csv -o articles.csv
  hyperlink -n 200 -f json -o data.json --delay 500
")]
struct Args {
    /// Number of random articles to fetch
    #[arg(short, long, default_value = "10")]
    number: usize,

    /// Output format (json or csv)
    #[arg(short, long, default_value = "json")]
    format: OutputFormat,

    /// Output file path
    #[arg(short, long, default_value = "output.json")]
    output: PathBuf,

    /// Delay between requests in milliseconds (to avoid rate limiting)
    #[arg(short, long, default_value = "200")]
    delay: u64,

    /// Maximum concurrent requests
    #[arg(short, long, default_value = "3")]
    concurrent: usize,

    /// Include sections in output
    #[arg(long, default_value = "true")]
    include_sections: bool,

    /// Include links in output
    #[arg(long, default_value = "false")]
    include_links: bool,

    /// Include categories in output
    #[arg(long, default_value = "true")]
    include_categories: bool,

    /// Minimum article length (characters) to include
    #[arg(long, default_value = "500")]
    min_length: usize,

    /// Maximum article length (characters) to include (0 = no limit)
    #[arg(long, default_value = "0")]
    max_length: usize,

    /// Language edition of Wikipedia
    #[arg(short, long, default_value = "en")]
    language: String,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Debug, Clone, ValueEnum)]
enum OutputFormat {
    Json,
    Csv,
}

// ============================================================================
// Data Structures
// ============================================================================

/// Represents a Wikipedia article formatted for LLM training
#[derive(Debug, Clone, Serialize, Deserialize)]
struct WikipediaArticle {
    /// Article title
    title: String,
    /// Article URL
    url: String,
    /// Page ID from Wikipedia
    page_id: u64,
    /// Brief extract/summary
    summary: String,
    /// Full article content as plain text
    content: String,
    /// Structured sections
    #[serde(skip_serializing_if = "Option::is_none")]
    sections: Option<Vec<Section>>,
    /// Internal Wikipedia links
    #[serde(skip_serializing_if = "Option::is_none")]
    links: Option<Vec<String>>,
    /// Article categories
    #[serde(skip_serializing_if = "Option::is_none")]
    categories: Option<Vec<String>>,
    /// Last modified timestamp
    last_modified: Option<String>,
    /// Timestamp when scraped
    scraped_at: String,
    /// Word count
    word_count: usize,
    /// Character count
    char_count: usize,
}

/// Represents a section in a Wikipedia article
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Section {
    /// Section heading
    heading: String,
    /// Section level (1 = h2, 2 = h3, etc.)
    level: u8,
    /// Section content as plain text
    content: String,
}

/// API response for random articles
#[derive(Debug, Deserialize)]
struct RandomResponse {
    query: RandomQuery,
}

#[derive(Debug, Deserialize)]
struct RandomQuery {
    random: Vec<RandomPage>,
}

#[derive(Debug, Deserialize)]
struct RandomPage {
    id: u64,
    title: String,
}

/// API response for article content
#[derive(Debug, Deserialize)]
struct ContentResponse {
    query: ContentQuery,
}

#[derive(Debug, Deserialize)]
struct ContentQuery {
    pages: std::collections::HashMap<String, ContentPage>,
}

#[derive(Debug, Deserialize)]
struct ContentPage {
    pageid: u64,
    title: String,
    fullurl: String,
    #[serde(default)]
    extract: Option<String>,
    #[serde(default)]
    categories: Option<Vec<Category>>,
    #[serde(default)]
    links: Option<Vec<Link>>,
    revisions: Option<Vec<Revision>>,
}

#[derive(Debug, Deserialize)]
struct Category {
    title: String,
}

#[derive(Debug, Deserialize)]
struct Link {
    title: String,
}

#[derive(Debug, Deserialize)]
struct Revision {
    timestamp: String,
}

// ============================================================================
// Wikipedia Client
// ============================================================================

/// Client for interacting with Wikipedia API
struct WikipediaClient {
    client: reqwest::Client,
    base_url: String,
    delay: Duration,
    semaphore: Arc<Semaphore>,
}

impl WikipediaClient {
    fn new(language: &str, delay_ms: u64, concurrent: usize) -> Self {
        let mut headers = HeaderMap::new();
        headers.insert("Accept", HeaderValue::from_static("application/json, text/plain, */*"));
        headers.insert("Accept-Language", HeaderValue::from_static("en-US,en;q=0.9"));
        headers.insert("Connection", HeaderValue::from_static("keep-alive"));
        
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
            .default_headers(headers)
            .timeout(Duration::from_secs(30))
            .build()
            .expect("Failed to create HTTP client");

        Self {
            client,
            base_url: format!("https://{}.wikipedia.org/w/api.php", language),
            delay: Duration::from_millis(delay_ms),
            semaphore: Arc::new(Semaphore::new(concurrent)),
        }
    }

    /// Fetch random article IDs
    async fn get_random_articles(&self, count: usize) -> Result<Vec<RandomPage>> {
        let mut all_pages = Vec::new();
        let batch_size = 20; // API limit per request

        while all_pages.len() < count {
            let fetch_count = std::cmp::min(batch_size, count - all_pages.len());

            let url = format!(
                "{}?action=query&list=random&rnnamespace=0&rnlimit={}&format=json",
                self.base_url, fetch_count
            );

            let response = self
                .client
                .get(&url)
                .send()
                .await
                .context("Failed to fetch random articles")?;

            // Check for rate limiting
            if response.status() == 403 {
                anyhow::bail!("Rate limited by Wikipedia. Please increase --delay parameter or wait before retrying.");
            }

            let data: RandomResponse = response
                .json()
                .await
                .context("Failed to parse random articles response")?;

            all_pages.extend(data.query.random);
            sleep(self.delay).await;
        }

        Ok(all_pages.into_iter().take(count).collect())
    }

    /// Fetch article content by page ID
    async fn get_article_content(&self, page_id: u64) -> Result<Option<ContentPage>> {
        let _permit = self.semaphore.acquire().await?;

        let url = format!(
            "{}?action=query&prop=extracts|categories|links|revisions&pageids={}&exintro=false&explaintext=true&cllimit=500&pllimit=500&rvprop=timestamp&rvlimit=1&format=json",
            self.base_url, page_id
        );

        let response = self
            .client
            .get(&url)
            .send()
            .await
            .context("Failed to fetch article content")?;

        let data: ContentResponse = response
            .json()
            .await
            .context("Failed to parse article content response")?;

        // Find the page in the response
        let page = data
            .query
            .pages
            .into_values()
            .next()
            .context("No page found in response")?;

        sleep(self.delay).await;
        Ok(Some(page))
    }

    /// Fetch full HTML content for section extraction
    async fn get_article_html(&self, page_id: u64) -> Result<Option<String>> {
        let _permit = self.semaphore.acquire().await?;

        let url = format!(
            "{}?action=parse&pageid={}&prop=text&format=json",
            self.base_url, page_id
        );

        #[derive(Deserialize)]
        struct ParseResponse {
            parse: ParseData,
        }

        #[derive(Deserialize)]
        struct ParseData {
            text: ParseText,
        }

        #[derive(Deserialize)]
        struct ParseText {
            #[serde(rename = "*")]
            content: String,
        }

        let response = self
            .client
            .get(&url)
            .send()
            .await
            .context("Failed to fetch article HTML")?;

        // Try to parse as JSON, but handle errors gracefully
        match response.json::<ParseResponse>().await {
            Ok(data) => {
                sleep(self.delay).await;
                Ok(Some(data.parse.text.content))
            }
            Err(_) => {
                sleep(self.delay).await;
                Ok(None)
            }
        }
    }
}

// ============================================================================
// Content Processing
// ============================================================================

/// Process raw article content into structured format
struct ContentProcessor {
    include_sections: bool,
    include_links: bool,
    include_categories: bool,
    min_length: usize,
    max_length: usize,
}

impl ContentProcessor {
    fn new(
        include_sections: bool,
        include_links: bool,
        include_categories: bool,
        min_length: usize,
        max_length: usize,
    ) -> Self {
        Self {
            include_sections,
            include_links,
            include_categories,
            min_length,
            max_length,
        }
    }

    /// Process a Wikipedia page into our article format
    fn process(&self, page: ContentPage, html_content: Option<String>) -> Option<WikipediaArticle> {
        let extract = page.extract?;

        // Clean and validate content
        let content = clean_content(&extract);

        // Check length constraints
        if content.len() < self.min_length {
            return None;
        }

        if self.max_length > 0 && content.len() > self.max_length {
            return None;
        }

        // Extract summary (first paragraph or first 500 chars)
        let summary = extract_summary(&content);

        // Extract sections from HTML if available
        let sections = if self.include_sections {
            html_content.as_ref().map(|html| extract_sections(html))
        } else {
            None
        };

        // Extract links
        let links = if self.include_links {
            page.links.map(|links| links.into_iter().map(|l| l.title).collect())
        } else {
            None
        };

        // Extract categories
        let categories = if self.include_categories {
            page.categories.map(|cats| {
                cats.into_iter()
                    .map(|c| {
                        // Remove "Category:" prefix
                        c.title.strip_prefix("Category:").unwrap_or(&c.title).to_string()
                    })
                    .collect()
            })
        } else {
            None
        };

        // Get last modified timestamp
        let last_modified = page
            .revisions
            .and_then(|revs| revs.into_iter().next())
            .map(|rev| rev.timestamp);

        // Calculate word count
        let word_count = content.split_whitespace().count();
        let char_count = content.len();

        Some(WikipediaArticle {
            title: page.title,
            url: page.fullurl,
            page_id: page.pageid,
            summary,
            content,
            sections,
            links,
            categories,
            last_modified,
            scraped_at: Utc::now().to_rfc3339(),
            word_count,
            char_count,
        })
    }
}

/// Clean content by removing unwanted characters and normalizing whitespace
fn clean_content(content: &str) -> String {
    content
        .lines()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Extract a summary from the content
fn extract_summary(content: &str) -> String {
    // Get the first paragraph or first 500 characters
    let first_para = content
        .split("\n\n")
        .next()
        .unwrap_or(content);

    if first_para.len() > 500 {
        // Try to cut at a sentence boundary
        let mut end = 500;
        for (i, c) in first_para.char_indices().take(500) {
            if c == '.' || c == '!' || c == '?' {
                end = i + 1;
            }
        }
        format!("{}...", &first_para[..end])
    } else {
        first_para.to_string()
    }
}

/// Extract sections from HTML content
fn extract_sections(html: &str) -> Vec<Section> {
    let document = Html::parse_document(html);
    let mut sections = Vec::new();

    // Sections to skip (references, external links, etc.)
    let skip_headings = vec!["See also", "References", "External links", "Notes", "Further reading", "Bibliography"];

    let mut current_section: Option<Section> = None;

    // Get the root element and iterate
    let root = document.root_element();

    // We need to traverse the document in order
    for node_ref in root.descendants() {
        // Try to wrap the node as an ElementRef
        let element_ref = match ElementRef::wrap(node_ref) {
            Some(e) => e,
            None => continue,
        };

        let tag_name = element_ref.value().name();

        // Check if it's a heading
        if tag_name.starts_with('h') && tag_name.len() == 2 {
            let first_char = tag_name.chars().nth(1);
            if let Some(level_char) = first_char {
                if level_char >= '2' && level_char <= '6' {
                    // Save the previous section
                    if let Some(section) = current_section.take() {
                        if !section.content.trim().is_empty() {
                            sections.push(section);
                        }
                    }

                    let heading_text: String = element_ref.text().collect();
                    let heading_text = heading_text.trim().to_string();

                    // Skip certain sections
                    if skip_headings.iter().any(|h| heading_text.contains(h)) {
                        continue;
                    }

                    let level = (level_char as u8) - b'1'; // h2 = 1, h3 = 2, etc.

                    current_section = Some(Section {
                        heading: heading_text,
                        level,
                        content: String::new(),
                    });
                    continue;
                }
            }
        }

        // Check if it's content (p, ul, ol, etc.)
        if tag_name == "p" || tag_name == "ul" || tag_name == "ol" || tag_name == "pre" {
            let text: String = element_ref.text().collect();
            let text = text.trim();

            if !text.is_empty() {
                if let Some(ref mut section) = current_section {
                    if !section.content.is_empty() {
                        section.content.push('\n');
                    }
                    section.content.push_str(text);
                }
            }
        }
    }

    // Don't forget the last section
    if let Some(section) = current_section {
        if !section.content.trim().is_empty() {
            sections.push(section);
        }
    }

    sections
}

// ============================================================================
// Output Handlers
// ============================================================================

/// Write articles to JSON file
fn write_json(articles: &[WikipediaArticle], output_path: &PathBuf, verbose: bool) -> Result<()> {
    let json = serde_json::to_string_pretty(articles)
        .context("Failed to serialize articles to JSON")?;

    let mut file = File::create(output_path)
        .context("Failed to create output file")?;

    file.write_all(json.as_bytes())
        .context("Failed to write JSON to file")?;

    if verbose {
        println!("✓ Written {} articles to {}", articles.len(), output_path.display());
    }

    Ok(())
}

/// Write articles to CSV file
fn write_csv(articles: &[WikipediaArticle], output_path: &PathBuf, verbose: bool) -> Result<()> {
    let mut writer = Writer::from_path(output_path)
        .context("Failed to create CSV writer")?;

    // Flatten the structure for CSV
    #[derive(Serialize)]
    struct CsvRow {
        title: String,
        url: String,
        page_id: u64,
        summary: String,
        content: String,
        categories: String,
        last_modified: Option<String>,
        scraped_at: String,
        word_count: usize,
        char_count: usize,
    }

    for article in articles {
        let row = CsvRow {
            title: article.title.clone(),
            url: article.url.clone(),
            page_id: article.page_id,
            summary: article.summary.clone(),
            content: article.content.clone(),
            categories: article.categories.as_ref()
                .map(|c| c.join("; "))
                .unwrap_or_default(),
            last_modified: article.last_modified.clone(),
            scraped_at: article.scraped_at.clone(),
            word_count: article.word_count,
            char_count: article.char_count,
        };

        writer.serialize(row)
            .context("Failed to serialize CSV row")?;
    }

    writer.flush()
        .context("Failed to flush CSV file")?;

    if verbose {
        println!("✓ Written {} articles to {}", articles.len(), output_path.display());
    }

    Ok(())
}

// ============================================================================
// Main Application
// ============================================================================

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    // Print banner
    println!();
    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║                      HYPERLINK v1.0.0                        ║");
    println!("║          Wikipedia Scraper for LLM Training Data             ║");
    println!("╚══════════════════════════════════════════════════════════════╝");
    println!();

    // Validate output format matches file extension
    let extension = args.output.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("txt");

    let format = match extension {
        "json" => OutputFormat::Json,
        "csv" => OutputFormat::Csv,
        _ => args.format.clone(),
    };

    println!("Configuration:");
    println!("  • Articles to fetch: {}", args.number);
    println!("  • Output format: {:?}", format);
    println!("  • Output file: {}", args.output.display());
    println!("  • Language: {}.wikipedia.org", args.language);
    println!("  • Request delay: {}ms", args.delay);
    println!("  • Concurrent requests: {}", args.concurrent);
    println!("  • Min length: {} chars", args.min_length);
    if args.max_length > 0 {
        println!("  • Max length: {} chars", args.max_length);
    }
    println!();

    // Initialize client and processor
    let client = WikipediaClient::new(&args.language, args.delay, args.concurrent);
    let processor = ContentProcessor::new(
        args.include_sections,
        args.include_links,
        args.include_categories,
        args.min_length,
        args.max_length,
    );

    // Create progress bar
    let pb = ProgressBar::new(args.number as u64);
    pb.set_style(ProgressStyle::default_bar()
        .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta}) {msg}")
        .expect("Invalid progress template")
        .progress_chars("=>-"));

    // Fetch random article IDs
    pb.set_message("Fetching random article IDs...");
    let random_pages = client.get_random_articles(args.number).await?;
    pb.set_message(format!("Got {} random articles", random_pages.len()));

    // Fetch content for each article
    let mut articles = Vec::new();
    let mut failed = 0;
    let mut skipped = 0;

    for (idx, page) in random_pages.iter().enumerate() {
        pb.set_message(format!("Fetching: {}", page.title));

        // Fetch article content
        match client.get_article_content(page.id).await {
            Ok(Some(content_page)) => {
                // Fetch HTML for section extraction if needed
                let html = if args.include_sections {
                    client.get_article_html(page.id).await.ok().flatten()
                } else {
                    None
                };

                // Process the article
                match processor.process(content_page, html) {
                    Some(article) => {
                        if args.verbose {
                            pb.suspend(|| {
                                println!("  ✓ {} ({} words)", article.title, article.word_count);
                            });
                        }
                        articles.push(article);
                    }
                    None => {
                        skipped += 1;
                        if args.verbose {
                            pb.suspend(|| {
                                println!("  ⊘ Skipped: {} (too short/long)", page.title);
                            });
                        }
                    }
                }
            }
            Ok(None) => {
                failed += 1;
                if args.verbose {
                    pb.suspend(|| {
                        println!("  ✗ No content: {}", page.title);
                    });
                }
            }
            Err(e) => {
                failed += 1;
                if args.verbose {
                    pb.suspend(|| {
                        println!("  ✗ Error fetching {}: {}", page.title, e);
                    });
                }
            }
        }

        pb.set_position((idx + 1) as u64);
    }

    pb.finish_with_message("Done!");

    // Print summary
    println!();
    println!("════════════════════════════════════════════════════════════════");
    println!("Summary:");
    println!("  • Successfully fetched: {} articles", articles.len());
    println!("  • Skipped (length filter): {}", skipped);
    println!("  • Failed: {}", failed);

    // Calculate total words
    let total_words: usize = articles.iter().map(|a| a.word_count).sum();
    let total_chars: usize = articles.iter().map(|a| a.char_count).sum();
    println!("  • Total words: {}", total_words);
    println!("  • Total characters: {}", total_chars);
    println!("════════════════════════════════════════════════════════════════");
    println!();

    // Write output
    if articles.is_empty() {
        println!("⚠ No articles were successfully processed. Nothing to write.");
        return Ok(());
    }

    println!("Writing output to {}...", args.output.display());

    match format {
        OutputFormat::Json => write_json(&articles, &args.output, args.verbose)?,
        OutputFormat::Csv => write_csv(&articles, &args.output, args.verbose)?,
    }

    println!();
    println!("✨ Done! {} articles saved to {}", articles.len(), args.output.display());

    Ok(())
}
