/// Resolves a sample file from the directory named by `KGLANCE_TEST_DATA`.
///
/// Some regression tests parse real-world EPUBs that are too large to commit.
/// Set `KGLANCE_TEST_DATA=/path/to/samples` and run with `--run-ignored` to
/// exercise them locally; they are skipped by default.
pub fn test_data_file(name: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("KGLANCE_TEST_DATA").map(|dir| std::path::PathBuf::from(dir).join(name))
}
