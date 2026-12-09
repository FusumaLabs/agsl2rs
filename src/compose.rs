//! Finding the helper files each AGSL `main` needs, by trying and adding the file that defines what is missing.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;

use crate::emit::{define, emit_funcs};
use crate::error::{Error, Result};
use crate::spec::Spec;
use crate::unit::translate_program;

/// A preference among providers of the same name.
type Pref<'a> = dyn Fn(&str) -> bool + 'a;

/// The AGSL files of the app, read and with their placeholders filled.
pub struct Corpus<'s> {
    root: PathBuf,
    spec: &'s Spec,
    /// Text of every file by path relative to the root.
    pub text: BTreeMap<String, String>,
    /// The files that have a `main`.
    pub mains: Vec<String>,
    defs: HashMap<String, Vec<String>>,
    /// The shared prelude.
    pub prelude: String,
}

fn read_all(root: &Path, spec: &Spec) -> Result<(BTreeMap<String, String>, String)> {
    let line =
        Regex::new(r"(?m)^\{\{[A-Z_]+_AGSL\}\}\s*$").map_err(|e| Error::new(e.to_string()))?;
    let hole = Regex::new(r"\{\{([A-Za-z0-9_.]+)\}\}").map_err(|e| Error::new(e.to_string()))?;
    let mut files = Vec::new();
    for dir in fs::read_dir(root)? {
        let dir = dir?.path();
        let skipped = dir
            .file_name()
            .is_some_and(|n| spec.skip.iter().any(|s| n == s.as_str()));
        if !dir.is_dir() || skipped {
            continue;
        }
        for f in fs::read_dir(&dir)? {
            let f = f?.path();
            if f.extension().is_some_and(|e| e == "agsl") {
                let rel = f
                    .strip_prefix(root)
                    .map_err(|e| Error::new(e.to_string()))?;
                files.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    files.sort();
    let mut text = BTreeMap::new();
    for f in files {
        let mut t = fs::read_to_string(root.join(&f))?;
        for (k, file) in &spec.inline {
            t = t.replace(
                &format!("{{{{{k}}}}}"),
                &fs::read_to_string(root.join(file))?,
            );
        }
        let t = line.replace_all(&t, "").into_owned();
        let mut missing = None;
        let t = hole.replace_all(&t, |c: &regex::Captures<'_>| match spec.values.get(&c[1]) {
            Some(v) => v.clone(),
            None => {
                missing = Some(c[1].to_string());
                String::new()
            }
        });
        if let Some(m) = missing {
            return Err(Error::new(format!(
                "{f}: no value for {{{{{m}}}}}; add it to [values]"
            )));
        }
        text.insert(f, t.into_owned());
    }
    let prelude = fs::read_to_string(root.join("shader/agsl_prelude.agsl"))?;
    Ok((text, prelude))
}

impl<'s> Corpus<'s> {
    /// Read every `*/*.agsl` under `root`.
    ///
    /// # Errors
    /// On a missing directory or a placeholder without a value.
    pub fn load(root: &Path, spec: &'s Spec) -> Result<Self> {
        let (text, prelude) = read_all(root, spec)?;
        let main_re = Regex::new(r"\bmain\s*\(\s*float2").map_err(|e| Error::new(e.to_string()))?;
        let def_re = Regex::new(
            r"(?m)^(?:const\s+)?(?:float|half|int|bool|void|float[234]|half[234]|float[234]x[234])\s+(\w+)\s*(?:\(|=)",
        )
        .map_err(|e| Error::new(e.to_string()))?;
        let mains: Vec<String> = text
            .iter()
            .filter(|(f, t)| main_re.is_match(t) && f.as_str() != "synthwave/synthwave_wave.agsl")
            .map(|(f, _)| f.clone())
            .collect();
        let mut defs: HashMap<String, Vec<String>> = HashMap::new();
        for (f, t) in &text {
            for m in def_re.captures_iter(t) {
                defs.entry(m[1].to_string()).or_default().push(f.clone());
            }
        }
        Ok(Self {
            root: root.to_path_buf(),
            spec,
            text,
            mains,
            defs,
            prelude,
        })
    }

    /// The spec this corpus was read with.
    #[must_use]
    pub const fn spec(&self) -> &'s Spec {
        self.spec
    }

    /// The AGSL root directory.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn provider(&self, name: &str, main: &str) -> Option<String> {
        let cands: Vec<&String> = self
            .defs
            .get(name)?
            .iter()
            .filter(|f| f.as_str() != main && !self.mains.contains(f))
            .collect();
        let dir = main.rsplit_once('/').map_or("", |(d, _)| d);
        let prefs: [Box<Pref<'_>>; 3] = [
            Box::new(|f| f.rsplit_once('/').map_or("", |(d, _)| d) == dir),
            Box::new(|f| f.starts_with("weather")),
            Box::new(|f| f.starts_with("shader")),
        ];
        for pref in &prefs {
            if let Some(c) = cands.iter().find(|f| pref(f)) {
                return Some((*c).clone());
            }
        }
        cands.first().map(|c| (*c).clone())
    }

    /// The text of file `f` with the defines of `main` applied.
    ///
    /// # Errors
    /// If the file is unknown.
    pub fn text_of(&self, f: &str, main: &str) -> Result<String> {
        let mut t = self
            .text
            .get(f)
            .ok_or_else(|| Error::new(format!("no AGSL file {f}")))?
            .clone();
        if let Some(defs) = self.spec.defines.get(main) {
            for (k, v) in defs {
                t = define(&t, k, v)?;
            }
        }
        Ok(t)
    }

    /// The helper files `main` needs, then `main` itself last.
    ///
    /// # Errors
    /// With the translator's message when something is missing that no file provides.
    pub fn compose(&self, main: &str) -> Result<Vec<String>> {
        let miss = Regex::new(r"unknown (?:function|name) (\w+)")
            .map_err(|e| Error::new(e.to_string()))?;
        let mut have = vec![main.to_string()];
        for _ in 0..40 {
            let mut files = vec![("prelude".to_string(), self.prelude.clone())];
            if let Some(x) = self.spec.compose_extra.get(main) {
                files.push(("extra".to_string(), x.clone()));
            }
            for f in &have {
                files.push((f.clone(), self.text_of(f, main)?));
            }
            let tried = translate_program(&files, None)
                .and_then(|(mut unit, items)| emit_funcs(&mut unit, &items, false, None));
            let e = match tried {
                Ok(_) => return Ok(have),
                Err(e) => e,
            };
            let Some(m) = miss.captures(&e.0) else {
                return Err(e);
            };
            match self.provider(&m[1], main) {
                Some(p) if !have.contains(&p) => have.insert(0, p),
                _ => return Err(e),
            }
        }
        Err(Error::new(format!("{main}: too deep")))
    }
}
