//! Which files of a repository are tests, by their names.

pub(crate) fn test_file(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or_default();
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    if !matches!(
        extension,
        "js" | "jsx"
            | "ts"
            | "tsx"
            | "mts"
            | "mjs"
            | "py"
            | "rb"
            | "go"
            | "rs"
            | "php"
            | "java"
            | "cs"
            | "kt"
            | "swift"
            | "exs"
            | "scala"
    ) {
        return false;
    }
    file.split('/')
        .any(|dir| matches!(dir, "test" | "tests" | "spec" | "specs" | "__tests__"))
        || stem.starts_with("test_")
        || [".test", ".spec", "_test", "_spec", "Test", "Tests", "Spec"]
            .iter()
            .any(|end| stem.ends_with(end))
}
