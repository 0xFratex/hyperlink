# 🔗 Hyperlink

<div align="center">

**A Wikipedia Scraper for LLM Training Data**

[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![GitHub Stars](https://img.shields.io/github/stars/0xFratex/hyperlink.svg)](https://github.com/0xFratex/hyperlink/stargazers)

*Fetch random Wikipedia articles and format them perfectly for LLM training*

</div>

---

## ✨ Features

- 🎲 **Random Article Fetching** - Uses Wikipedia's random API to fetch random articles
- 🤖 **LLM-Optimized Output** - Clean text extraction perfect for training language models
- 📄 **Multiple Output Formats** - JSON and CSV output support
- 📑 **Section Extraction** - Optionally extracts structured sections with headings
- 🏷️ **Metadata Extraction** - Includes categories, links, word counts, and timestamps
- ⏱️ **Rate Limiting Protection** - Built-in delays and concurrent request limits
- 🌍 **Multi-Language Support** - Works with any Wikipedia language edition
- 📏 **Length Filtering** - Filter articles by min/max character count

---

## 📦 Installation

### Prerequisites
- Rust 1.70 or later
- Cargo

### Build from Source

```bash
git clone https://github.com/0xFratex/hyperlink.git
cd hyperlink
cargo build --release
```

The binary will be available at `./target/release/hyperlink`.

---

## 🚀 Usage

### Basic Usage

```bash
# Fetch 10 random articles (default) and save as JSON
hyperlink -o articles.json

# Fetch 50 articles and save as CSV
hyperlink -n 50 -f csv -o articles.csv

# Fetch 100 articles with verbose output
hyperlink -n 100 -o data.json -v
```

### Command Line Options

| Option | Short | Default | Description |
|--------|-------|---------|-------------|
| `--number` | `-n` | 10 | Number of random articles to fetch |
| `--format` | `-f` | json | Output format (json or csv) |
| `--output` | `-o` | output.json | Output file path |
| `--delay` | `-d` | 200 | Delay between requests in milliseconds |
| `--concurrent` | `-c` | 3 | Maximum concurrent requests |
| `--include-sections` | | true | Include structured sections in output |
| `--include-links` | | false | Include internal Wikipedia links |
| `--include-categories` | | true | Include article categories |
| `--min-length` | | 500 | Minimum article length (characters) |
| `--max-length` | | 0 | Maximum article length (0 = no limit) |
| `--language` | `-l` | en | Wikipedia language edition |
| `--verbose` | `-v` | false | Enable verbose output |

---

## 📋 Examples

```bash
# Fetch 200 articles from German Wikipedia
hyperlink -n 200 -l de -o german_articles.json

# Fetch articles with custom rate limiting
hyperlink -n 100 --delay 500 --concurrent 2 -o articles.json

# Include links and categories
hyperlink -n 50 --include-links --include-categories -o full_articles.json

# Filter by article length
hyperlink -n 100 --min-length 1000 --max-length 10000 -o medium_articles.json

# Fetch from Spanish Wikipedia with verbose output
hyperlink -n 25 -l es -v -o spanish_articles.json
```

---

## 📄 Output Format

### JSON Output

```json
[
  {
    "title": "Quantum Computing",
    "url": "https://en.wikipedia.org/wiki/Quantum_computing",
    "page_id": 25453,
    "summary": "Quantum computing is a type of computation that harnesses quantum mechanical phenomena...",
    "content": "Full article content as plain text...",
    "sections": [
      {
        "heading": "History",
        "level": 1,
        "content": "The field of quantum computing began in the 1980s..."
      },
      {
        "heading": "Basic principles",
        "level": 1,
        "content": "Quantum computers operate on principles..."
      }
    ],
    "categories": ["Quantum computing", "Computer science", "Emerging technologies"],
    "last_modified": "2024-01-15T10:30:00Z",
    "scraped_at": "2024-01-20T15:45:00Z",
    "word_count": 1500,
    "char_count": 8500
  }
]
```

### CSV Output

| Field | Description |
|-------|-------------|
| title | Article title |
| url | Full Wikipedia URL |
| page_id | Wikipedia page ID |
| summary | Article summary |
| content | Full article text |
| categories | Semicolon-separated categories |
| last_modified | Last modification timestamp |
| scraped_at | Scrape timestamp |
| word_count | Word count |
| char_count | Character count |

---

## 🤖 LLM Training Features

### Clean Text Extraction
- ✅ Removes HTML markup and formatting
- ✅ Normalizes whitespace
- ✅ Extracts meaningful content only

### Structured Data
- ✅ Title and URL for reference
- ✅ Summary for quick preview
- ✅ Full content for complete context
- ✅ Sections for hierarchical understanding
- ✅ Categories for topic classification

### Metadata
- ✅ Word and character counts for filtering
- ✅ Timestamps for version tracking
- ✅ Links for graph construction

---

## ⚠️ Rate Limiting

Wikipedia may rate-limit requests from certain IP addresses. If you encounter rate limiting:

1. **Increase the delay**: `--delay 500`
2. **Reduce concurrent requests**: `--concurrent 1`
3. **Wait before retrying**

Example with rate limiting protection:
```bash
hyperlink -n 100 --delay 1000 --concurrent 1 -o articles.json
```

---

## 🔧 API Reference

Hyperlink uses the Wikipedia MediaWiki API:

| Endpoint | Purpose |
|----------|---------|
| `action=query&list=random` | Get random article IDs |
| `action=query&prop=extracts\|categories\|links\|revisions` | Fetch article content |
| `action=parse` | Parse HTML for section extraction |

---

## 🏗️ Project Structure

```
hyperlink/
├── Cargo.toml          # Project dependencies
├── README.md           # This file
├── src/
│   └── main.rs         # Main source code
└── target/release/
    └── hyperlink       # Compiled binary
```

---

## 🤝 Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

1. Fork the repository
2. Create your feature branch (`git checkout -b feature/AmazingFeature`)
3. Commit your changes (`git commit -m 'Add some AmazingFeature'`)
4. Push to the branch (`git push origin feature/AmazingFeature`)
5. Open a Pull Request

---

## 📝 License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

---

## 🙏 Acknowledgments

- [Wikipedia](https://www.wikipedia.org/) for providing the MediaWiki API
- The Rust community for excellent crates:
  - [clap](https://github.com/clap-rs/clap) - CLI argument parsing
  - [reqwest](https://github.com/seanmonstar/reqwest) - HTTP client
  - [tokio](https://github.com/tokio-rs/tokio) - Async runtime
  - [scraper](https://github.com/causal-agent/scraper) - HTML parsing
  - [serde](https://github.com/serde-rs/serde) - Serialization
  - [indicatif](https://github.com/console-rs/indicatif) - Progress bars

---

<div align="center">

**Made with ❤️ by [0xFratex](https://github.com/0xFratex)**

[⬆ Back to Top](#-hyperlink)

</div>
