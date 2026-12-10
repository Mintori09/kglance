#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileCategory {
    Code,
    Docs,
    Data,
    Media,
    Folder,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileIdentity {
    pub language: &'static str,
    pub syntax: &'static str,
    pub category: FileCategory,
    pub kind: &'static str,
}

const SPECIAL_FILES: &[(&str, FileIdentity)] = &[
    (
        "justfile",
        FileIdentity {
            language: "Just",
            syntax: "just",
            category: FileCategory::Code,
            kind: "Justfile Script",
        },
    ),
    (
        "cmakelists.txt",
        FileIdentity {
            language: "CMake",
            syntax: "make",
            category: FileCategory::Code,
            kind: "CMake Config",
        },
    ),
    (
        "dockerfile",
        FileIdentity {
            language: "Dockerfile",
            syntax: "sh",
            category: FileCategory::Code,
            kind: "Docker Config",
        },
    ),
    (
        "containerfile",
        FileIdentity {
            language: "Dockerfile",
            syntax: "sh",
            category: FileCategory::Code,
            kind: "Docker Config",
        },
    ),
    (
        "makefile",
        FileIdentity {
            language: "Makefile",
            syntax: "make",
            category: FileCategory::Code,
            kind: "Makefile Script",
        },
    ),
    (
        "gnumakefile",
        FileIdentity {
            language: "Makefile",
            syntax: "make",
            category: FileCategory::Code,
            kind: "Makefile Script",
        },
    ),
    (
        ".gitignore",
        FileIdentity {
            language: "Git Config",
            syntax: "yaml",
            category: FileCategory::Data,
            kind: "Git Config",
        },
    ),
    (
        ".gitattributes",
        FileIdentity {
            language: "Git Config",
            syntax: "yaml",
            category: FileCategory::Data,
            kind: "Git Config",
        },
    ),
    (
        ".gitmodules",
        FileIdentity {
            language: "Git Config",
            syntax: "yaml",
            category: FileCategory::Data,
            kind: "Git Config",
        },
    ),
    (
        ".gitconfig",
        FileIdentity {
            language: "Git Config",
            syntax: "yaml",
            category: FileCategory::Data,
            kind: "Git Config",
        },
    ),
    (
        ".editorconfig",
        FileIdentity {
            language: "EditorConfig",
            syntax: "yaml",
            category: FileCategory::Data,
            kind: "EditorConfig",
        },
    ),
    (
        ".dockerignore",
        FileIdentity {
            language: "Dockerignore",
            syntax: "yaml",
            category: FileCategory::Data,
            kind: "Docker Config",
        },
    ),
];

const LICENSE_FILE: FileIdentity = FileIdentity {
    language: "Text",
    syntax: "txt",
    category: FileCategory::Docs,
    kind: "License File",
};

const README_FILE: FileIdentity = FileIdentity {
    language: "Markdown",
    syntax: "md",
    category: FileCategory::Docs,
    kind: "Markdown Document",
};

const ENV_FILE: FileIdentity = FileIdentity {
    language: "Config",
    syntax: "sh",
    category: FileCategory::Data,
    kind: "Environment Config",
};

pub fn resolve(name: &str) -> Option<FileIdentity> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let base = base.to_ascii_lowercase();

    if base == "license"
        || base.starts_with("license.")
        || base.starts_with("license-")
        || base == "copying"
    {
        return Some(LICENSE_FILE);
    }
    if base == "readme" || base.starts_with("readme.") {
        return Some(README_FILE);
    }
    if base.starts_with(".env") {
        return Some(ENV_FILE);
    }

    SPECIAL_FILES
        .iter()
        .find(|(file, _)| *file == base)
        .map(|(_, identity)| *identity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_special_filenames_and_paths() {
        assert_eq!(resolve("justfile").unwrap().language, "Just");
        assert_eq!(
            resolve("/home/u/proj/CMakeLists.txt").unwrap().language,
            "CMake"
        );
        assert_eq!(resolve("DOCKERFILE").unwrap().category, FileCategory::Code);
        assert_eq!(resolve("Makefile").unwrap().kind, "Makefile Script");
        assert_eq!(resolve(".gitignore").unwrap().category, FileCategory::Data);
        assert_eq!(resolve(".env.local").unwrap().kind, "Environment Config");
        assert_eq!(resolve("LICENSE").unwrap().category, FileCategory::Docs);
        assert!(resolve("main.rs").is_none());
        assert!(resolve("unknown.xyz").is_none());
    }

    #[test]
    fn resolves_syntax_tokens() {
        assert_eq!(resolve("justfile").unwrap().syntax, "just");
        assert_eq!(resolve("Dockerfile").unwrap().syntax, "sh");
        assert_eq!(resolve(".gitignore").unwrap().syntax, "yaml");
    }
}
