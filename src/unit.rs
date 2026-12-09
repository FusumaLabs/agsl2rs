//! What a program is made of once parsed: functions (with overloads), consts, uniforms, child shaders.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::ast::{Expr, Item, Param, Ty};
use crate::emit::Emit;
use crate::error::Result;
use crate::parse::parse;

const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
    "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "typeof", "unsized", "virtual", "yield", "try",
];

/// A name made safe for Rust: keywords get a trailing `_`.
#[must_use]
pub fn rsname(n: &str) -> String {
    if KEYWORDS.contains(&n) {
        format!("{n}_")
    } else {
        n.to_string()
    }
}

/// One overload of a function.
#[derive(Clone, Debug)]
pub struct Overload {
    /// Return type.
    pub ret: Ty,
    /// Parameters.
    pub params: Vec<Param>,
    /// The Rust name (overloads are told apart by their parameter types).
    pub rust: String,
}

/// A uniform: its type and array length.
pub type UniformInfo = (Ty, Option<Expr>);

/// A const: type, Rust name, and whether it is a function (`name()`) rather than a `const`.
pub type ConstInfo = (Ty, String, bool);

/// What a program may use without defining it: a prelude translated before.
#[derive(Clone, Debug, Default)]
pub struct External {
    /// Functions.
    pub funcs: HashMap<String, Vec<Overload>>,
    /// Uniforms.
    pub uniforms: HashMap<String, UniformInfo>,
}

/// All the functions, consts and uniforms of one program.
#[derive(Debug, Default)]
pub struct Unit {
    /// Functions by name.
    pub funcs: HashMap<String, Vec<Overload>>,
    /// Consts by name (also marks a const in progress, to stop a cycle).
    pub consts: HashMap<String, ConstInfo>,
    /// Uniforms by name.
    pub uniforms: HashMap<String, UniformInfo>,
    /// Child shaders (`uniform shader x`, or `x.eval(..)`).
    pub children: BTreeSet<String>,
    /// Const definitions waiting to be translated: (type, expression, line, file).
    pub const_items: HashMap<String, (Ty, Expr, u32, String)>,
    /// Translated consts, in order.
    pub const_out: Vec<String>,
    /// Uniforms and children that the code reads (children as `child:name`).
    pub used: BTreeSet<String>,
    /// Every function takes no uniforms (the prelude).
    pub all_pure: bool,
    /// Children read from the picture below: their `eval` needs the frame.
    pub frame_children: BTreeSet<String>,
    /// Children baked inline: their `eval` is a method of the uniforms.
    pub baked: BTreeSet<String>,
    /// External functions that take no uniforms.
    pub pure: HashSet<String>,
    /// What the program may use from before.
    pub external: External,
    /// Resolve `if`s on constants (only once the program's own defines are in).
    pub fold: bool,
    /// Notes about code that was emitted in a less direct shape.
    pub warn: Vec<String>,
}

impl Unit {
    /// Overloads of `name` in this program, else in the external prelude.
    #[must_use]
    pub fn overloads(&self, name: &str) -> Vec<Overload> {
        self.funcs
            .get(name)
            .or_else(|| self.external.funcs.get(name))
            .cloned()
            .unwrap_or_default()
    }

    /// Register a signature and return its Rust name. A second overload renames all by their parameter types.
    pub fn add_func(&mut self, name: &str, ret: Ty, params: &[Param]) -> String {
        let lst = self.funcs.entry(name.to_string()).or_default();
        let types: Vec<Ty> = params.iter().map(|p| p.ty).collect();
        for o in lst.iter() {
            if o.params.iter().map(|p| p.ty).collect::<Vec<_>>() == types {
                return o.rust.clone();
            }
        }
        lst.push(Overload {
            ret,
            params: params.to_vec(),
            rust: rsname(name),
        });
        if lst.len() > 1 {
            for o in lst.iter_mut() {
                let tys: Vec<&str> = o.params.iter().map(|p| p.ty.glsl()).collect();
                o.rust = format!("{}_{}", rsname(name), tys.join("_"));
            }
        }
        lst.last().map(|o| o.rust.clone()).unwrap_or_default()
    }

    /// Translate a const the first time it is needed.
    ///
    /// # Errors
    /// If its expression cannot be typed.
    pub fn make_const(&mut self, name: &str) -> Result<()> {
        let Some((ty, expr, line, fname)) = self.const_items.get(name).cloned() else {
            return Ok(());
        };
        self.consts
            .insert(name.to_string(), (ty, rsname(name), true));
        let mut em = Emit::new(self, &fname);
        let (c, t) = em.ex(&expr)?;
        let c = em.to(&c, t, ty, line)?;
        let const_ok = matches!(ty, Ty::Float | Ty::Int | Ty::Bool) && is_const_expr(&expr);
        let rs = rsname(name);
        self.consts
            .insert(name.to_string(), (ty, rs.clone(), !const_ok));
        if const_ok {
            self.const_out
                .push(format!("pub const {rs}: {} = {c};", ty.rust()));
        } else {
            self.const_out.push(format!(
                "#[inline]\npub fn {rs}() -> {} {{\n    {c}\n}}",
                ty.rust()
            ));
        }
        Ok(())
    }
}

/// A constant scalar expression: literals, operators, other names.
#[must_use]
pub fn is_const_expr(e: &Expr) -> bool {
    match e {
        Expr::Float(_) | Expr::Int(_) | Expr::Bool(_) | Expr::Var(..) => true,
        Expr::Paren(a) | Expr::Un(_, a) => is_const_expr(a),
        Expr::Bin(_, a, b, _) => is_const_expr(a) && is_const_expr(b),
        _ => false,
    }
}

/// A parsed program: its items, each with the file it came from.
pub type Items = Vec<(String, Item)>;

/// Parse the files of one program (concatenated), register signatures and translate the consts.
///
/// `files` are `(name, text)`. Returns the unit and the items.
///
/// # Errors
/// On a syntax error or an untypable const.
pub fn translate_program(
    files: &[(String, String)],
    external: Option<&External>,
) -> Result<(Unit, Items)> {
    let mut unit = Unit::default();
    if let Some(ext) = external {
        unit.pure = ext.funcs.keys().cloned().collect();
        for (k, v) in &ext.uniforms {
            unit.uniforms.insert(k.clone(), v.clone());
        }
        unit.external = ext.clone();
    }
    for (_, text) in files {
        for child in eval_receivers(text) {
            unit.children.insert(child);
        }
    }
    let mut items: Items = Vec::new();
    for (name, text) in files {
        for it in parse(text, name)? {
            items.push((name.clone(), it));
        }
    }
    for (_, it) in &items {
        match it {
            Item::Uniform(ty, name, n) => {
                unit.uniforms.insert(name.clone(), (*ty, n.clone()));
            }
            Item::Child(name) => {
                unit.children.insert(name.clone());
            }
            _ => {}
        }
    }
    for (_, it) in &items {
        if let Item::Func(f) = it {
            unit.add_func(&f.name, f.ret, &f.params);
        }
    }
    let mut order = Vec::new();
    for (file, it) in &items {
        if let Item::Const(ty, name, e, line) = it {
            unit.const_items
                .insert(name.clone(), (*ty, e.clone(), *line, file.clone()));
            order.push(name.clone());
        }
    }
    for name in order {
        if !unit.consts.contains_key(&name) {
            unit.make_const(&name)?;
        }
    }
    Ok((unit, items))
}

/// The names `x` in `x.eval(`.
fn eval_receivers(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = text[from..].find(".eval(") {
        let at = from + p;
        let mut s = at;
        while s > 0 && (b[s - 1].is_ascii_alphanumeric() || b[s - 1] == b'_') {
            s -= 1;
        }
        if s < at {
            out.push(text[s..at].to_string());
        }
        from = at + 1;
    }
    out
}
