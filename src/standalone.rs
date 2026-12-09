//! Translate AGSL files that stand alone (no spec, no corpus): one Rust module with a uniforms struct.

use crate::ast::Ty;
use crate::emit::emit_funcs;
use crate::error::Result;
use crate::unit::{rsname, translate_program};

/// Translate the `files` (`(name, text)`, concatenated into one program) to a `pub mod` named `module`.
///
/// The module has a `U` struct with the uniforms the code reads (zeroed by `U::new()`), the consts and the functions;
/// `main` becomes `main_(uni_: &U, fc: Vec2) -> Vec4`. Child shaders (`uniform shader x`) are not supported here.
///
/// # Errors
/// On a syntax error, an unknown name or function, or a type mismatch, naming the file and line.
pub fn translate(files: &[(String, String)], module: &str) -> Result<String> {
    let (mut unit, items) = translate_program(files, None)?;
    let funcs = emit_funcs(&mut unit, &items, false, None)?;
    let mut out = vec![
        format!("pub mod {module} {{"),
        "    use pixshade_math::glsl::*;".to_string(),
        "    use pixshade_math::{Vec2, Vec3, vec2, vec3};".to_string(),
        String::new(),
        "    /// The uniforms the shader reads.".to_string(),
        "    pub struct U {".to_string(),
    ];
    let used: Vec<&String> = unit
        .used
        .iter()
        .filter(|n| !n.starts_with("child:"))
        .collect();
    let mut inits = Vec::new();
    for name in used {
        let (ty, n) = &unit.uniforms[name];
        let len = match n {
            Some(crate::ast::Expr::Int(v)) => Some(v.clone()),
            _ => None,
        };
        let rt = len.as_ref().map_or_else(
            || ty.rust().to_string(),
            |l| format!("[{}; {l}]", ty.rust()),
        );
        out.push(format!("        pub {}: {rt},", rsname(name)));
        let z = match ty {
            Ty::Float => "0.0",
            Ty::Int => "0",
            Ty::Bool => "false",
            Ty::Vec2 => "Vec2::splat(0.0)",
            Ty::Vec3 => "Vec3::splat(0.0)",
            Ty::Vec4 => "Vec4::splat(0.0)",
            _ => "Default::default()",
        };
        inits.push(match &len {
            Some(l) => format!("            {}: [{z}; {l}],", rsname(name)),
            None => format!("            {}: {z},", rsname(name)),
        });
    }
    out.push("    }".into());
    out.push(String::new());
    out.push("    impl U {".into());
    out.push("        /// All uniforms zero.".into());
    out.push("        pub fn new() -> Self {\n            Self {".to_string());
    out.extend(
        inits
            .iter()
            .map(|l| l.replacen("            ", "                ", 1)),
    );
    out.push("            }\n        }\n    }".into());
    for c in &unit.const_out {
        out.push(format!("    {}", c.replace('\n', "\n    ")));
    }
    for f in &funcs {
        out.push(format!("    {}", f.replace('\n', "\n    ")));
    }
    out.push("}".into());
    Ok(out.join("\n") + "\n")
}
