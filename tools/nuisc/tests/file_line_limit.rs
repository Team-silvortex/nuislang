#[path = "support/fixture.rs"]
mod fixture;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const DEFAULT_MAX_LINES: usize = 800;
const TEST_MAX_LINES: usize = 1000;
const MARKDOWN_MAX_LINES: usize = 2000;

fn exception_budgets() -> BTreeMap<&'static str, usize> {
    BTreeMap::from([
        (
            "examples/projects/domains/net_session_recipe_demo/main.ns",
            1106,
        ),
        ("stdlib/std/cli_build_pipeline_recipe.ns", 1029),
        ("stdlib/std/cli_compile_workflow_recipe.ns", 1659),
        ("stdlib/std/cli_project_build_report_recipe.ns", 1032),
        ("stdlib/std/cli_workflow_automation_recipe.ns", 930),
        ("stdlib/std/net_session_recipe.ns", 1267),
    ])
}

fn should_check(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("rs" | "ns" | "toml" | "md")
    )
}

fn visit_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|err| {
        panic!("failed to read directory {}: {err}", dir.display());
    });
    for entry in entries {
        let entry = entry.unwrap_or_else(|err| panic!("failed to read directory entry: {err}"));
        let path = entry.path();
        // Do not follow symlinks out of the checkout or into directory cycles.
        let kind = entry
            .file_type()
            .unwrap_or_else(|err| panic!("failed to identify {}: {err}", path.display()));
        if kind.is_dir() {
            if !matches!(
                entry.file_name().to_str(),
                Some(".git" | ".nuis" | "target")
            ) {
                visit_files(&path, files);
            }
        } else if kind.is_file() && should_check(&path) {
            files.push(path);
        }
    }
}

#[test]
fn scanner_visits_source_but_not_generated_trees_or_symlinks() {
    let root = fixture::temp_dir("line_budget");
    let project = root.join("tools/compiler");
    for directory in ["src", "target/debug", ".nuis/cache", ".git"] {
        let dir = project.join(directory);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("module.rs"), "").unwrap();
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(project.join("src"), project.join("alias")).unwrap();
        std::os::unix::fs::symlink(project.join("src/module.rs"), project.join("link.rs")).unwrap();
    }
    let mut files = Vec::new();
    visit_files(&root, &mut files);
    assert_eq!(files, [project.join("src/module.rs")]);
}

#[test]
fn historical_line_exceptions_are_still_needed_and_tight() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (relative, budget) in exception_budgets() {
        let path = root.join(relative);
        let lines = line_count(&path);
        assert!(
            lines > default_limit_for(Path::new(relative)),
            "{relative}: remove the obsolete exception after shrinking below the default limit"
        );
        assert_eq!(
            lines, budget,
            "{relative}: lower the exception budget when the file shrinks"
        );
    }
}

fn line_count(path: &Path) -> usize {
    let content = fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    content.lines().count()
}

fn default_limit_for(path: &Path) -> usize {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("md") => MARKDOWN_MAX_LINES,
        Some("rs") if is_test_source(path) => TEST_MAX_LINES,
        _ => DEFAULT_MAX_LINES,
    }
}

fn is_test_source(path: &Path) -> bool {
    if path.components().any(|part| {
        part.as_os_str()
            .to_str()
            .is_some_and(|name| name == "tests" || name.ends_with("_tests"))
    }) {
        return true;
    }
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .is_some_and(|stem| {
            stem == "tests" || stem.starts_with("tests_") || stem.ends_with("_tests")
        })
}

#[test]
fn repository_text_files_respect_line_budget() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("failed to canonicalize repo root");
    let exception_budgets = exception_budgets();
    let mut files = Vec::new();
    visit_files(&repo_root, &mut files);
    files.sort();

    let mut violations = Vec::new();
    for path in files {
        let rel = path
            .strip_prefix(&repo_root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let lines = line_count(&path);
        let default_limit = default_limit_for(&path);
        let limit = exception_budgets
            .get(rel.as_str())
            .copied()
            .unwrap_or(default_limit);
        if lines > limit {
            let reason = if exception_budgets.contains_key(rel.as_str()) {
                format!("{rel}: {lines} lines exceeds exception budget {limit}")
            } else {
                format!("{rel}: {lines} lines exceeds default limit {default_limit}")
            };
            violations.push(reason);
        }
    }

    assert!(
        violations.is_empty(),
        "file line budget violations:\n{}",
        violations.join("\n")
    );
}
