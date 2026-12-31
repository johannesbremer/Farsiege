use fluent_static_codegen::MessageBundleBuilder;
use fluent_syntax::{
    ast::{Entry, PatternElement, Resource},
    parser, serializer,
};
use std::{collections::BTreeSet, env, fs, path::PathBuf};

include!("src/languages.rs");

fn read(lang: &str) -> Resource<String> {
    let path = format!("locales/{lang}/game.ftl");
    let source = fs::read_to_string(&path).unwrap();
    parser::parse(source).unwrap_or_else(|(_, errors)| panic!("{path}: {errors:?}"))
}

fn main() {
    println!("cargo:rerun-if-changed=locales");
    println!("cargo:rerun-if-changed=src/languages.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let english = read("en");
    let mut bundle = MessageBundleBuilder::new("Messages");
    bundle.set_default_language("en").unwrap();
    let mut missing = Vec::new();
    for (lang, _) in LANGUAGES {
        let mut resource = read(lang);
        let mut keys = BTreeSet::new();
        for entry in &resource.body {
            if let Entry::Message(m) = entry {
                assert!(keys.insert(m.id.name.clone()), "{lang}: duplicate {}", m.id.name);
            }
        }
        // Keep local builds playable while a translation is in progress. CI
        // checks the original coverage, before English fallback is applied.
        for entry in &english.body {
            if let Entry::Message(m) = entry
                && !keys.contains(&m.id.name)
            {
                missing.push(format!("{lang}/{}", m.id.name));
                resource.body.push(entry.clone());
            }
        }
        let path = out.join(format!("{lang}.ftl"));
        fs::write(&path, serializer::serialize(&resource)).unwrap();
        bundle.add_resource(lang, path).unwrap();
    }
    bundle.build().unwrap().write_to_file(out.join("messages.rs")).unwrap();

    // Fluent generates owned strings. Cache plain labels once per language change,
    // so the HUD doesn't format every unselected hint and recipe on every frame.
    let mut code =
        format!("#[cfg(test)] const MISSING:&[&str]=&{missing:?};\n#[allow(dead_code)] impl Texts {{\n");
    let mut labels = Vec::new();
    for entry in english.body {
        if let Entry::Message(m) = entry
            && m.value
                .is_some_and(|p| p.elements.iter().all(|e| matches!(e, PatternElement::TextElement { .. })))
        {
            let key = m.id.name.replace('-', "_");
            let index = labels.len();
            code.push_str(&format!("pub fn {key}(&self)->&str {{ &self.labels[{index}] }}\n"));
            labels.push(key);
        }
    }
    code.push_str("fn cache(m:&Messages)->Vec<fluent_static::Message>{vec![");
    for key in labels {
        code.push_str(&format!("m.{key}(),"));
    }
    code.push_str("]} }");
    fs::write(out.join("labels.rs"), code).unwrap();
}
