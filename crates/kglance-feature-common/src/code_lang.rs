pub fn detect_code_language(code: &str) -> Option<&'static str> {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return None;
    }

    // TypeScript / JavaScript
    let has_ts_types = trimmed.contains(": Promise<")
        || trimmed.contains(": Result<")
        || trimmed.contains("): Promise")
        || trimmed.contains("): Result")
        || trimmed.contains("interface ")
        || (trimmed.contains("type ")
            && (trimmed.contains(" = {")
                || trimmed.contains(" = string")
                || trimmed.contains(" = number")))
        || (trimmed.contains("class ")
            && (trimmed.contains("implements ")
                || trimmed.contains("private ")
                || trimmed.contains("public ")
                || trimmed.contains("protected ")))
        || trimmed.contains("as const")
        || trimmed.contains(": string")
        || trimmed.contains(": number")
        || trimmed.contains(": boolean")
        || trimmed.contains(": any")
        || trimmed.contains("<T>");

    if has_ts_types {
        return Some("ts");
    }

    let has_js_keywords = trimmed.contains("const ")
        || trimmed.contains("let ")
        || trimmed.contains("var ")
        || trimmed.contains("function ")
        || trimmed.contains("async ")
        || trimmed.contains("await ")
        || trimmed.contains("console.log")
        || trimmed.contains("=> {")
        || (trimmed.contains("import ")
            && (trimmed.contains("from '") || trimmed.contains("from \"")));

    if has_js_keywords {
        return Some("js");
    }

    // Rust
    let has_rust = trimmed.contains("fn ")
        || trimmed.contains("let mut ")
        || trimmed.contains("pub fn ")
        || trimmed.contains("pub struct ")
        || trimmed.contains("impl ")
        || trimmed.contains("println!")
        || trimmed.contains("eprintln!")
        || trimmed.contains("use std::")
        || trimmed.contains("#[derive(")
        || (trimmed.contains("match ") && trimmed.contains(" => "));

    if has_rust {
        return Some("rs");
    }

    // Python
    let has_python = trimmed.contains("def ")
        || trimmed.contains("elif ")
        || (trimmed.contains("import ") && !trimmed.contains("from '"))
        || (trimmed.contains("from ") && trimmed.contains(" import "))
        || trimmed.contains("self.")
        || (trimmed.contains("class ") && trimmed.contains(":"));

    if has_python {
        return Some("py");
    }

    // C / C++
    let has_cpp = trimmed.contains("#include <")
        || trimmed.contains("#include \"")
        || trimmed.contains("std::")
        || trimmed.contains("cout <<")
        || trimmed.contains("int main(");

    if has_cpp {
        return Some("cpp");
    }

    // Go
    let has_go = trimmed.contains("package ")
        || trimmed.contains("func ")
        || trimmed.contains("fmt.Println")
        || trimmed.contains("fmt.Printf");

    if has_go {
        return Some("go");
    }

    // HTML / XML
    if trimmed.starts_with("<!DOCTYPE html")
        || trimmed.starts_with("<html")
        || trimmed.starts_with("<?xml")
    {
        return Some("html");
    }

    // SQL
    let upper = trimmed.to_uppercase();
    if upper.starts_with("SELECT ")
        || upper.starts_with("INSERT INTO ")
        || upper.starts_with("CREATE TABLE ")
        || upper.starts_with("UPDATE ")
    {
        return Some("sql");
    }

    None
}
