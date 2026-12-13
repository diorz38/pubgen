//! `cargo xtask pubgen-lints`: swallowed results in the publication-generation path.
//!
//! The generator may not report success after silently dropping a failure, so this counts the two
//! shapes that hide one: `let _ =` (a discarded `Result`) and `.unwrap_or_default()` (a failure
//! turned into an empty value). Test files are exempt: a test may ignore what it is not asserting.
//!
//! A line may opt out with `// pubgen-lints: allow` followed by the reason, for the one case this
//! cannot tell apart: an `Option` whose default is the value the format wants (an absent English
//! title is not a swallowed error). The marker carries the reason, so the exception stays visible.
//!
//! The budgets are the debt as it stands, not a target: the check fails when a crate grows past its
//! budget, so the number can only go down. Lowering a budget is a one-line edit; raising one needs
//! a reason in the pull request (roadmap M4 W4.1).

use std::path::{Path, PathBuf};

/// One directory tree and how many swallowed results it may hold.
struct Budget {
    root: &'static str,
    let_ignore: usize,
    unwrap_or_default: usize,
}

/// The generation path, as measured on 2026-12-13 (roadmap M4 W4.1 starts from here).
const BUDGETS: &[Budget] = &[
    Budget { root: "crates/ui-egui/src/panels/pubgen", let_ignore: 372, unwrap_or_default: 101 },
    Budget { root: "crates/pubgen-compile/src", let_ignore: 0, unwrap_or_default: 0 },
];

pub fn run(root: &Path) -> Result<(), String> {
    let mut over: Vec<String> = Vec::new();
    let mut totals = (0usize, 0usize);
    let mut checked = 0usize;
    for budget in BUDGETS {
        let dir = root.join(budget.root);
        if !dir.is_dir() {
            over.push(format!("{}: directory is missing", budget.root));
            continue;
        }
        let mut files = Vec::new();
        walk(&dir, &mut files).map_err(|e| format!("{}: {e}", dir.display()))?;
        let (let_ignore, unwrap_or_default) = count(&files);
        checked += files.len();
        totals.0 += let_ignore;
        totals.1 += unwrap_or_default;
        println!(
            "  {:<40} let _ = {let_ignore:>4} (budget {:>4})   unwrap_or_default {unwrap_or_default:>4} (budget {:>4})",
            budget.root, budget.let_ignore, budget.unwrap_or_default
        );
        if let_ignore > budget.let_ignore {
            over.push(format!("{}: {} `let _ =` results, budget {}", budget.root, let_ignore, budget.let_ignore));
        }
        if unwrap_or_default > budget.unwrap_or_default {
            over.push(format!("{}: {} `.unwrap_or_default()` calls, budget {}", budget.root, unwrap_or_default, budget.unwrap_or_default));
        }
    }
    println!("pubgen-lints: {checked} files checked, {} swallowed results", totals.0 + totals.1);
    if over.is_empty() {
        return Ok(());
    }
    Err(format!(
        "swallowed results grew past the budget:\n  {}\nPropagate the failure or turn it into a diagnostic; only add to the budget with a reason.",
        over.join("\n  ")
    ))
}

/// Every `.rs` file under `dir`, except the test files that may ignore what they do not assert.
fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            walk(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") && !is_test_file(&path) {
            files.push(path);
        }
    }
    Ok(())
}

fn is_test_file(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name.to_string_lossy().ends_with("tests.rs"))
}

/// A counted shape on a line carrying this marker is the intended value, not a swallowed failure.
const ALLOW: &str = "// pubgen-lints: allow";

/// (discarded results, failures turned into defaults) across `files`.
fn count(files: &[PathBuf]) -> (usize, usize) {
    let mut let_ignore = 0;
    let mut unwrap_or_default = 0;
    for file in files {
        let Ok(text) = std::fs::read_to_string(file) else { continue };
        for line in text.lines().filter(|line| !line.contains(ALLOW)) {
            let_ignore += line.matches("let _ =").count();
            unwrap_or_default += line.matches(".unwrap_or_default()").count();
        }
    }
    (let_ignore, unwrap_or_default)
}
