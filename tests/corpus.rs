//! The real app: every AGSL main translates. Skipped when the app's AGSL directory is not on this machine.

use std::path::PathBuf;

use agsl2rs::compose::Corpus;
use agsl2rs::spec::Spec;

fn agsl_root() -> Option<PathBuf> {
    let p = std::env::var_os("AGSL_ROOT").map(PathBuf::from).or_else(|| {
        let home = std::env::var_os("HOME")?;
        Some(PathBuf::from(home).join(
            "Projects/paf-themes/core/ui-components/porsche-design-system/global/src/main/resources/agsl",
        ))
    })?;
    p.is_dir().then_some(p)
}

#[test]
fn every_main_of_the_app_translates() {
    let Some(root) = agsl_root() else {
        eprintln!("no AGSL directory here, skipped");
        return;
    };
    let spec = Spec::parse(include_str!("../themes.toml")).expect("spec");
    let corpus = Corpus::load(&root, &spec).expect("corpus");
    let bad: Vec<String> = corpus
        .mains
        .iter()
        .filter_map(|m| corpus.compose(m).err().map(|e| format!("{m}: {e}")))
        .collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn every_program_of_the_spec_names_a_file_that_exists() {
    let Some(root) = agsl_root() else { return };
    let spec = Spec::parse(include_str!("../themes.toml")).expect("spec");
    let corpus = Corpus::load(&root, &spec).expect("corpus");
    for theme in &spec.theme {
        for p in &theme.program {
            assert!(
                corpus.text.contains_key(&p.main),
                "{}: no file {}",
                p.id,
                p.main
            );
        }
    }
}
