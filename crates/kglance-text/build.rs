use std::env;
use std::fs::{self, File};
use std::path::Path;
use syntect::dumps::dump_to_writer;
use syntect::parsing::SyntaxSet;
use syntect::parsing::syntax_definition::SyntaxDefinition;

fn main() {
    let syntax_files = [
        (
            "../../data/syntaxes/TypeScript.sublime-syntax",
            "TypeScript",
        ),
        ("../../data/syntaxes/TOML.sublime-syntax", "TOML"),
        ("../../data/syntaxes/Just.sublime-syntax", "Just"),
        ("../../data/syntaxes/Slint.sublime-syntax", "Slint"),
    ];

    println!("cargo:rerun-if-changed=build.rs");
    for (path, _) in &syntax_files {
        println!("cargo:rerun-if-changed={path}");
    }

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set");
    let dest_path = Path::new(&out_dir).join("syntax_set.pack");

    let mut builder = SyntaxSet::load_defaults_newlines().into_builder();

    for (path, name) in &syntax_files {
        let yaml =
            fs::read_to_string(path).unwrap_or_else(|e| panic!("failed to read {path}: {e}"));
        let syntax = SyntaxDefinition::load_from_str(&yaml, true, Some(name))
            .unwrap_or_else(|e| panic!("failed to parse {name} syntax from {path}: {e}"));
        builder.add(syntax);
    }

    let syntax_set = builder.build();
    let mut out_file = File::create(&dest_path).expect("failed to create syntax_set.pack");
    dump_to_writer(&syntax_set, &mut out_file).expect("failed to dump syntax set");
}
