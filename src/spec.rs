//! The spec: what each theme's Kotlin fed its AGSL programs, and how each becomes an effect (`themes.toml`).

use indexmap::IndexMap;
use serde::Deserialize;

use crate::error::{Error, Result};

/// What a program is for.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A background: makes the picture.
    Gen,
    /// A foreground: works on the picture below.
    Post,
    /// A helper program other programs bake from; no effect of its own.
    Lib,
}

/// A texture the app bakes once, computed where it is read.
#[derive(Clone, Debug, Deserialize)]
pub struct Bake {
    /// The program that makes it.
    #[serde(rename = "mod")]
    pub module: String,
    /// Its uniforms, as Rust expressions.
    pub set: IndexMap<String, String>,
}

/// A variant of a program: other colours or settings under another name.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Variant {
    /// The effect id.
    pub id: String,
    /// The display name, else the program's.
    pub name: Option<String>,
    /// The description, else the program's.
    pub desc: Option<String>,
    /// Uniforms that differ.
    #[serde(default)]
    pub u: IndexMap<String, String>,
}

/// One AGSL program (a `main`) and the effects made of it.
#[derive(Clone, Debug, Deserialize)]
pub struct Program {
    /// The effect id.
    pub id: String,
    /// The Rust module name, else derived from the file.
    #[serde(rename = "mod")]
    pub module: Option<String>,
    /// Display name.
    #[serde(default)]
    pub name: String,
    /// Background, foreground or helper.
    pub kind: Kind,
    /// The AGSL file with the `main`, relative to the AGSL root.
    pub main: String,
    /// Description.
    #[serde(default)]
    pub desc: String,
    /// Rust statements run before the uniforms are set.
    pub pre: Option<String>,
    /// AGSL added before the file.
    pub extra: Option<String>,
    /// The result already covers the picture: do not blend over what is below.
    #[serde(default)]
    pub opaque: bool,
    /// Uniforms, as Rust expressions over `c: &Ctx`.
    #[serde(default)]
    pub u: IndexMap<String, String>,
    /// Names replaced by literals in this program.
    #[serde(default)]
    pub define: IndexMap<String, String>,
    /// Child shaders computed inline.
    #[serde(default)]
    pub bake: IndexMap<String, Bake>,
    /// Further effects from the same program.
    #[serde(default, rename = "variant")]
    pub variants: Vec<Variant>,
}

/// A theme: a file of programs.
#[derive(Clone, Debug, Deserialize)]
pub struct Theme {
    /// Short id (`th_<id>.rs`).
    pub id: String,
    /// The module's first doc line.
    pub title: String,
    /// The colour the theme's backgrounds sit on, `0xRRGGBB`.
    pub bg: u32,
    /// Its programs.
    #[serde(default)]
    pub program: Vec<Program>,
}

/// The whole spec.
#[derive(Clone, Debug, Deserialize)]
pub struct Spec {
    /// Directories of the AGSL root that are left out (themes that are not translated).
    #[serde(default)]
    pub skip: Vec<String>,
    /// `{{NAME}}` placeholders the Kotlin substitutes into the AGSL.
    #[serde(default)]
    pub values: IndexMap<String, String>,
    /// `{{NAME}}` replaced by the text of a file.
    #[serde(default)]
    pub inline: IndexMap<String, String>,
    /// Text added before a main while looking for the helpers it needs.
    #[serde(default)]
    pub compose_extra: IndexMap<String, String>,
    /// Names replaced by literals, per main file.
    #[serde(default)]
    pub defines: IndexMap<String, IndexMap<String, String>>,
    /// Gallery group per effect id.
    #[serde(default)]
    pub groups: IndexMap<String, String>,
    /// The themes, in order.
    #[serde(default)]
    pub theme: Vec<Theme>,
}

impl Spec {
    /// Read a spec from TOML text.
    ///
    /// # Errors
    /// On a TOML or shape error.
    pub fn parse(text: &str) -> Result<Self> {
        toml::from_str(text).map_err(|e| Error::new(format!("spec: {e}")))
    }

    /// The gallery group of an effect.
    #[must_use]
    pub fn group_of(&self, id: &str, kind: Kind) -> String {
        self.groups.get(id).cloned().unwrap_or_else(|| {
            if kind == Kind::Gen {
                "Landscapes & weather"
            } else {
                "Overlays & particles"
            }
            .to_string()
        })
    }
}
