//! Keeps `README.md` and `README.zh-CN.md` structurally in sync.
//!
//! The two files are translations of each other. This test cannot judge the
//! translation, but it catches a section, code block, or table row that was
//! added to one file and forgotten in the other.

use std::path::Path;

/// The structural outline of a Markdown document.
#[derive(Debug, PartialEq)]
struct Outline {
    /// Heading levels in document order, e.g. `[1, 2, 2, 3]`.
    heading_levels: Vec<usize>,
    /// Language tag of each fenced code block, in order.
    code_blocks: Vec<String>,
    /// Number of rows in each table, in order.
    table_rows: Vec<usize>,
}

fn outline(markdown: &str) -> Outline {
    let mut heading_levels = Vec::new();
    let mut code_blocks = Vec::new();
    let mut table_rows = Vec::new();
    let mut in_code = false;
    let mut current_table = 0;

    for line in markdown.lines() {
        if let Some(rest) = line.strip_prefix("```") {
            if !in_code {
                code_blocks.push(rest.trim().to_string());
            }
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        if line.starts_with('|') {
            current_table += 1;
            continue;
        }
        if current_table > 0 {
            table_rows.push(current_table);
            current_table = 0;
        }
        let level = line.chars().take_while(|&c| c == '#').count();
        if level > 0 && line[level..].starts_with(' ') {
            heading_levels.push(level);
        }
    }
    if current_table > 0 {
        table_rows.push(current_table);
    }

    Outline {
        heading_levels,
        code_blocks,
        table_rows,
    }
}

fn read(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn readme_translations_have_the_same_structure() {
    let en = outline(&read("README.md"));
    let zh = outline(&read("README.zh-CN.md"));
    assert_eq!(
        en, zh,
        "README.md and README.zh-CN.md have drifted apart; update both together"
    );
}

#[test]
fn outline_detects_drift() {
    let base = "# T\n\n## A\n\n```rust\nx\n```\n\n| a |\n|---|\n| 1 |\n";
    let extra_row = "# T\n\n## A\n\n```rust\nx\n```\n\n| a |\n|---|\n| 1 |\n| 2 |\n";
    let extra_heading = "# T\n\n## A\n\n### B\n\n```rust\nx\n```\n\n| a |\n|---|\n| 1 |\n";
    assert_ne!(outline(base), outline(extra_row));
    assert_ne!(outline(base), outline(extra_heading));
    assert_eq!(outline(base), outline(base));
}
