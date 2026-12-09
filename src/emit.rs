//! Typing and Rust emission of expressions and statements.

use std::collections::HashMap;

use regex::Regex;

use crate::ast::{Expr, ForLoop, Item, Mode, Param, Stmt, Ty};
use crate::error::{Error, Result};
use crate::unit::{Items, Unit, rsname};

const FIELD: &[u8; 4] = b"xyzw";
const UNARY: &[&str] = &[
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "exp",
    "exp2",
    "log",
    "log2",
    "sqrt",
    "inversesqrt",
    "abs",
    "sign",
    "floor",
    "ceil",
    "fract",
    "radians",
    "degrees",
    "round",
    "trunc",
];

fn comp(ch: char) -> Option<usize> {
    Some(match ch {
        'x' | 'r' | 's' => 0,
        'y' | 'g' | 't' => 1,
        'z' | 'b' | 'p' => 2,
        'w' | 'a' | 'q' => 3,
        _ => return None,
    })
}

fn field(i: usize) -> char {
    FIELD[i] as char
}

/// A float literal in Rust spelling.
fn fnum(v: &str) -> String {
    let mut v = v.to_string();
    if !v.contains('.') && !v.to_lowercase().contains('e') {
        v.push_str(".0");
    }
    if v.starts_with('.') {
        v.insert(0, '0');
    }
    if v.ends_with('.') {
        v.push('0');
    }
    v
}

fn splat(ty: Ty) -> &'static str {
    match ty {
        Ty::Vec2 => "Vec2::splat",
        Ty::Vec3 => "Vec3::splat",
        Ty::Vec4 => "Vec4::splat",
        _ => "(|x| x)",
    }
}

fn zero(ty: Ty) -> Result<&'static str> {
    Ok(match ty {
        Ty::Float => "0.0",
        Ty::Int => "0",
        Ty::Bool => "false",
        Ty::Vec2 => "Vec2::splat(0.0)",
        Ty::Vec3 => "Vec3::splat(0.0)",
        Ty::Vec4 => "Vec4::splat(0.0)",
        _ => return Err(Error::new(format!("zero of {}", ty.glsl()))),
    })
}

/// A typed piece of Rust: code and its type.
pub type Typed = (String, Ty);

/// A local: its type, whether it is a `&mut` parameter, and the array length code if it is an array.
type Local = (Ty, bool, Option<String>);

#[derive(Default)]
struct Scope {
    stack: Vec<HashMap<String, Local>>,
}

impl Scope {
    fn get(&self, name: &str) -> Option<&Local> {
        self.stack.iter().rev().find_map(|s| s.get(name))
    }

    fn put(&mut self, name: &str, ty: Ty, by_ref: bool, arr: Option<String>) {
        if let Some(top) = self.stack.last_mut() {
            top.insert(name.to_string(), (ty, by_ref, arr));
        }
    }
}

/// How to write to an lvalue.
enum Write {
    /// `code = rhs;`
    Plain(String),
    /// A swizzle of several components of `base`.
    Swizzle(String, Vec<usize>),
}

/// Emits one function body.
pub struct Emit<'a> {
    unit: &'a mut Unit,
    fname: String,
    sc: Scope,
    ret: Ty,
    tmp: u32,
}

impl<'a> Emit<'a> {
    /// An emitter for code in file `fname`.
    pub fn new(unit: &'a mut Unit, fname: &str) -> Self {
        Self {
            unit,
            fname: fname.to_string(),
            sc: Scope {
                stack: vec![HashMap::new()],
            },
            ret: Ty::Void,
            tmp: 0,
        }
    }

    fn fresh(&mut self, base: &str) -> String {
        self.tmp += 1;
        format!("{base}{}", self.tmp)
    }

    fn err<T>(&self, line: u32, msg: &str) -> Result<T> {
        Err(Error::new(format!("{}:{line}: {msg}", self.fname)))
    }

    /// Convert `code` of type `have` to `want`, the way GLSL does implicitly.
    ///
    /// # Errors
    /// If there is no such conversion.
    pub fn to(&self, code: &str, have: Ty, want: Ty, line: u32) -> Result<String> {
        if have == want {
            return Ok(code.to_string());
        }
        Ok(match (have, want) {
            (Ty::Int, Ty::Float) => format!("({code} as f32)"),
            (Ty::Float, Ty::Int) => format!("({code} as i32)"),
            (Ty::Bool, Ty::Float) => format!("(if {code} {{ 1.0 }} else {{ 0.0 }})"),
            (Ty::Float, w) if w.is_vec() => format!("{}({code})", splat(w)),
            (Ty::Int, w) if w.is_vec() => format!("{}({code} as f32)", splat(w)),
            _ => {
                return self.err(
                    line,
                    &format!("cannot convert {} to {}", have.glsl(), want.glsl()),
                );
            }
        })
    }

    fn to_float(&self, t: &Typed) -> Result<String> {
        self.to(&t.0, t.1, Ty::Float, 0)
    }

    /// The common type of two operands (scalars splat to the vector).
    fn common(&self, a: &Typed, b: &Typed, line: u32) -> Result<(String, String, Ty)> {
        let ((ca, ta), (cb, tb)) = (a, b);
        if ta == tb {
            return Ok((ca.clone(), cb.clone(), *ta));
        }
        if *ta == Ty::Bool || *tb == Ty::Bool {
            return self.err(line, "bool mix");
        }
        let (sa, sb) = (ta.size(), tb.size());
        if sa > 0 && sb > 0 {
            if sa == 1 && sb == 1 {
                return Ok((
                    self.to(ca, *ta, Ty::Float, 0)?,
                    self.to(cb, *tb, Ty::Float, 0)?,
                    Ty::Float,
                ));
            }
            if sa == 1 {
                return Ok((self.to(ca, *ta, *tb, 0)?, cb.clone(), *tb));
            }
            if sb == 1 {
                return Ok((ca.clone(), self.to(cb, *tb, *ta, 0)?, *ta));
            }
        }
        self.err(
            line,
            &format!("mismatched types {} and {}", ta.glsl(), tb.glsl()),
        )
    }

    /// Type an expression and emit it.
    ///
    /// # Errors
    /// On an unknown name or function, or a type mismatch.
    pub fn ex(&mut self, e: &Expr) -> Result<Typed> {
        match e {
            Expr::Float(v) => Ok((fnum(v), Ty::Float)),
            Expr::Int(v) => Ok((v.clone(), Ty::Int)),
            Expr::Bool(v) => Ok((v.to_string(), Ty::Bool)),
            Expr::Paren(a) => {
                let (c, t) = self.ex(a)?;
                Ok((format!("({c})"), t))
            }
            Expr::Var(name, line) => self.var(name, *line),
            Expr::Un(op, a) => {
                let (c, t) = self.ex(a)?;
                Ok(match op.as_str() {
                    "!" => (format!("(!{c})"), Ty::Bool),
                    "+" => (c, t),
                    _ => (format!("(-{c})"), t),
                })
            }
            Expr::Bin(op, a, b, line) => self.bin(op, a, b, *line),
            Expr::Tern(c, a, b, line) => {
                let (c, _) = self.ex(c)?;
                let (a, b) = (self.ex(a)?, self.ex(b)?);
                let (ca, cb, ty) = self.common(&a, &b, *line)?;
                Ok((format!("(if {c} {{ {ca} }} else {{ {cb} }})"), ty))
            }
            Expr::Dot(base, sw, line) => self.dot(base, sw, *line),
            Expr::Idx(base, i, line) => self.index(base, i, *line),
            Expr::Call(name, args, line) => self.call(name, args, *line),
            Expr::Method(recv, method, args, line) => {
                if let Expr::Var(r, _) = &**recv
                    && self.unit.children.contains(r)
                    && method == "eval"
                {
                    let (c, _) = self.ex(&args[0])?;
                    self.unit.used.insert(format!("child:{r}"));
                    if self.unit.baked.contains(r) {
                        return Ok((format!("uni_.eval_{}({c})", rsname(r)), Ty::Vec4));
                    }
                    return Ok((format!("eval_{}(src_, uni_, {c})", rsname(r)), Ty::Vec4));
                }
                self.err(*line, &format!("method {method}"))
            }
        }
    }

    fn index(&mut self, base: &Expr, i: &Expr, line: u32) -> Result<Typed> {
        let (b, bt) = self.ex(base)?;
        let (i, _) = self.ex(i)?;
        if let Expr::Var(name, _) = base {
            if let Some((ty, _, Some(_))) = self.sc.get(name) {
                return Ok((format!("{b}[{i} as usize]"), *ty));
            }
            if let Some((ty, Some(_))) = self.unit.uniforms.get(name) {
                return Ok((format!("{b}[{i} as usize]"), *ty));
            }
        }
        if bt.is_vec() {
            return Ok((
                format!(
                    "{{ let t = {b}; match {i} {{ 0 => t.x, 1 => t.y, 2 => t.z, _ => t.w }} }}"
                ),
                Ty::Float,
            ));
        }
        self.err(line, "unsupported index")
    }

    fn var(&mut self, name: &str, line: u32) -> Result<Typed> {
        if let Some((ty, by_ref, _)) = self.sc.get(name) {
            let code = if *by_ref {
                format!("(*{})", rsname(name))
            } else {
                rsname(name)
            };
            return Ok((code, *ty));
        }
        if !self.unit.consts.contains_key(name) && self.unit.const_items.contains_key(name) {
            self.unit.make_const(name)?;
        }
        if let Some((ty, rust, is_fn)) = self.unit.consts.get(name) {
            return Ok((
                if *is_fn {
                    format!("{rust}()")
                } else {
                    rust.clone()
                },
                *ty,
            ));
        }
        if let Some((ty, _)) = self.unit.uniforms.get(name) {
            let ty = *ty;
            self.unit.used.insert(name.to_string());
            return Ok((format!("uni_.{}", rsname(name)), ty));
        }
        self.err(line, &format!("unknown name {name}"))
    }

    fn bin(&mut self, op: &str, a: &Expr, b: &Expr, line: u32) -> Result<Typed> {
        let (a, b) = (self.ex(a)?, self.ex(b)?);
        if op == "&&" || op == "||" {
            return Ok((format!("({} {op} {})", a.0, b.0), Ty::Bool));
        }
        if ["==", "!=", "<", ">", "<=", ">="].contains(&op) {
            if a.1 == Ty::Bool && b.1 == Ty::Bool {
                return Ok((format!("({} {op} {})", a.0, b.0), Ty::Bool));
            }
            let (ca, cb, _) = self.common(&a, &b, line)?;
            return Ok((format!("({ca} {op} {cb})"), Ty::Bool));
        }
        let (ta, tb) = (a.1, b.1);
        if ta.is_mat() || tb.is_mat() {
            let ty = if ta == Ty::Vec2 || tb == Ty::Vec2 {
                Ty::Vec2
            } else if ta == Ty::Vec3 || tb == Ty::Vec3 {
                Ty::Vec3
            } else {
                ta
            };
            return Ok((format!("({} {op} {})", a.0, b.0), ty));
        }
        self.arith_plain(op, &a, &b, line)
    }

    /// The arithmetic shared by expressions and compound assignment (without the matrix case).
    fn arith_plain(&self, op: &str, a: &Typed, b: &Typed, line: u32) -> Result<Typed> {
        let (ta, tb) = (a.1, b.1);
        if ta == tb {
            return Ok((format!("({} {op} {})", a.0, b.0), ta));
        }
        if (ta == Ty::Int && tb == Ty::Float) || (ta == Ty::Float && tb == Ty::Int) {
            return Ok((
                format!("({} {op} {})", self.to_float(a)?, self.to_float(b)?),
                Ty::Float,
            ));
        }
        let (sa, sb) = (ta.size(), tb.size());
        if sa > 1 && sb == 1 {
            return Ok((format!("({} {op} {})", a.0, self.to_float(b)?), ta));
        }
        if sb > 1 && sa == 1 {
            return Ok((format!("({} {op} {})", self.to_float(a)?, b.0), tb));
        }
        if ta.is_mat() || tb.is_mat() {
            return Ok((
                format!("({} {op} {})", a.0, b.0),
                if tb == Ty::Float { ta } else { tb },
            ));
        }
        self.err(
            line,
            &format!("cannot {op} {} and {}", ta.glsl(), tb.glsl()),
        )
    }

    fn simple_base(code: &str) -> bool {
        let id = |s: &str| {
            s.as_bytes()
                .first()
                .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.')
        };
        id(code)
            || (code.starts_with("(*")
                && code.ends_with(')')
                && code[2..code.len() - 1]
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_')
                && code.len() > 3)
    }

    fn dot(&mut self, base: &Expr, sw: &str, line: u32) -> Result<Typed> {
        let (b, bt) = self.ex(base)?;
        if !bt.is_vec() {
            if bt == Ty::Float {
                return self.err(line, &format!("swizzle of a scalar: {sw}"));
            }
            return self.err(line, &format!("member {sw} of {}", bt.glsl()));
        }
        let n = bt.size();
        let mut idx = Vec::new();
        for ch in sw.chars() {
            match comp(ch) {
                Some(i) if i < n => idx.push(i),
                _ => return self.err(line, &format!("bad swizzle {sw} on {}", bt.glsl())),
            }
        }
        if idx.len() == 1 {
            let f = field(idx[0]);
            return Ok((
                if Self::simple_base(&b) {
                    format!("{b}.{f}")
                } else {
                    format!("({b}).{f}")
                },
                Ty::Float,
            ));
        }
        let (mut pre, mut v) = (String::new(), b.clone());
        if !Self::simple_base(&b) {
            v = self.fresh("s");
            pre = format!("let {v} = {b}; ");
        }
        let comps: Vec<String> = idx.iter().map(|&i| format!("{v}.{}", field(i))).collect();
        let ctor = match idx.len() {
            2 => "vec2",
            3 => "vec3",
            _ => "vec4",
        };
        let code = format!("{ctor}({})", comps.join(", "));
        Ok((
            if pre.is_empty() {
                code
            } else {
                format!("{{ {pre}{code} }}")
            },
            Ty::vector(idx.len()),
        ))
    }

    /// Constructor arguments flattened to components, binding computed vectors once.
    fn flatten(&mut self, args: &[Expr], line: u32) -> Result<(String, Vec<String>)> {
        let (mut pre, mut comps) = (String::new(), Vec::new());
        for a in args {
            let (c, t) = self.ex(a)?;
            if t.size() == 1 {
                comps.push(self.to(&c, t, Ty::Float, 0)?);
            } else if t.is_vec() {
                let v = if Self::simple_base(&c) {
                    c
                } else {
                    let v = self.fresh("c");
                    pre.push_str(&format!("let {v} = {c}; "));
                    v
                };
                comps.extend((0..t.size()).map(|i| format!("{v}.{}", field(i))));
            } else {
                return self.err(line, &format!("cannot flatten {}", t.glsl()));
            }
        }
        Ok((pre, comps))
    }

    fn constructor(&mut self, name: &str, ty: Ty, args: &[Expr], line: u32) -> Result<Typed> {
        let first = || {
            args.first()
                .ok_or_else(|| Error::new(format!("{name}: no arguments")))
        };
        match ty {
            Ty::Float => {
                let (c, t) = self.ex(first()?)?;
                Ok((self.to(&c, t, Ty::Float, 0)?, Ty::Float))
            }
            Ty::Int => {
                let (c, t) = self.ex(first()?)?;
                Ok(match t {
                    Ty::Float => (format!("({c} as i32)"), Ty::Int),
                    Ty::Bool => (format!("(if {c} {{ 1 }} else {{ 0 }})"), Ty::Int),
                    _ => (c, Ty::Int),
                })
            }
            Ty::Bool => {
                let (c, t) = self.ex(first()?)?;
                Ok((
                    match t {
                        Ty::Float => format!("({c} != 0.0)"),
                        Ty::Int => format!("({c} != 0)"),
                        _ => c,
                    },
                    Ty::Bool,
                ))
            }
            Ty::Vec2 | Ty::Vec3 | Ty::Vec4 => {
                if args.len() == 1 {
                    let (c, t) = self.ex(&args[0])?;
                    if matches!(t, Ty::Float | Ty::Int) {
                        return Ok((
                            format!("{}({})", splat(ty), self.to(&c, t, Ty::Float, 0)?),
                            ty,
                        ));
                    }
                    if t == ty {
                        return Ok((c, ty));
                    }
                }
                let (pre, comps) = self.flatten(args, line)?;
                if comps.len() != ty.size() {
                    return self.err(
                        line,
                        &format!("{name} needs {} components, got {}", ty.size(), comps.len()),
                    );
                }
                let code = format!("{}({})", ty.glsl(), comps.join(", "));
                Ok((
                    if pre.is_empty() {
                        code
                    } else {
                        format!("{{ {pre}{code} }}")
                    },
                    ty,
                ))
            }
            Ty::Mat2 | Ty::Mat3 => {
                let (_, comps) = self.flatten(args, line)?;
                Ok((format!("{}({})", ty.glsl(), comps.join(", ")), ty))
            }
            Ty::Void => self.err(line, &format!("constructor {name}")),
        }
    }

    fn call(&mut self, name: &str, args: &[Expr], line: u32) -> Result<Typed> {
        if let Some(ty) = Ty::from_keyword(name)
            && ty != Ty::Void
        {
            return self.constructor(name, ty, args, line);
        }
        let ovs: Vec<_> = self
            .unit
            .overloads(name)
            .into_iter()
            .filter(|o| o.params.len() == args.len())
            .collect();
        if !ovs.is_empty() {
            let mut evs = Vec::new();
            for (a, p) in args.iter().zip(&ovs[0].params) {
                evs.push(if p.mode == Mode::In {
                    Some(self.ex(a)?)
                } else {
                    None
                });
            }
            let mut best: Option<(u32, usize)> = None;
            for (k, o) in ovs.iter().enumerate() {
                let mut cost = 0;
                for (p, ev) in o.params.iter().zip(&evs) {
                    let Some((_, et)) = ev else { continue };
                    if *et == p.ty {
                        continue;
                    }
                    if (*et == Ty::Int && p.ty == Ty::Float)
                        || (*et == Ty::Float && p.ty == Ty::Int)
                    {
                        cost += 1;
                    } else if *et == Ty::Float && p.ty.is_vec() {
                        cost += 2;
                    } else {
                        cost = 99;
                    }
                }
                if best.is_none_or(|(c, _)| cost < c) {
                    best = Some((cost, k));
                }
            }
            let o = &ovs[best.map_or(0, |b| b.1)];
            let mut out = Vec::new();
            for (p, a) in o.params.iter().zip(args) {
                if p.mode == Mode::In {
                    let (c, t) = self.ex(a)?;
                    out.push(self.to(&c, t, p.ty, line)?);
                } else {
                    out.push(self.lvalue_ref(a, line)?);
                }
            }
            let pure = self.unit.all_pure
                || (self.unit.pure.contains(name) && !self.unit.funcs.contains_key(name));
            let mut all: Vec<String> = Vec::new();
            if !pure {
                all.push("uni_".into());
                if !self.unit.frame_children.is_empty() {
                    all.push("src_".into());
                }
            }
            all.extend(out);
            return Ok((format!("{}({})", o.rust, all.join(", ")), o.ret));
        }
        if self.unit.children.contains(name) || name == "eval" {
            return self.err(line, "child shader call");
        }
        self.builtin(name, args, line)
    }

    fn lvalue_ref(&self, a: &Expr, line: u32) -> Result<String> {
        if let Expr::Var(n, _) = a {
            if let Some((_, true, _)) = self.sc.get(n) {
                return Ok(rsname(n));
            }
            return Ok(format!("&mut {}", rsname(n)));
        }
        self.err(line, "out argument must be a variable")
    }

    fn builtin(&mut self, name: &str, args: &[Expr], line: u32) -> Result<Typed> {
        if name == "any"
            && let [Expr::Call(inner, pair, _)] = args
            && inner == "notEqual"
            && pair.len() == 2
        {
            let (a, b) = (self.ex(&pair[0])?, self.ex(&pair[1])?);
            let parts: Vec<String> = (0..a.1.size())
                .map(|i| format!("a.{} != b.{}", field(i), field(i)))
                .collect();
            return Ok((
                format!(
                    "{{ let a = {}; let b = {}; {} }}",
                    a.0,
                    b.0,
                    parts.join(" || ")
                ),
                Ty::Bool,
            ));
        }
        let mut ev = Vec::new();
        for a in args {
            ev.push(self.ex(a)?);
        }
        let need = |n: usize| -> Result<()> {
            if ev.len() < n {
                self.err(line, &format!("{name} needs {n} arguments"))
            } else {
                Ok(())
            }
        };
        if UNARY.contains(&name) {
            need(1)?;
            let (mut c, mut t) = ev[0].clone();
            if t == Ty::Int {
                c = self.to(&c, t, Ty::Float, 0)?;
                t = Ty::Float;
            }
            if !(name == "atan" && ev.len() == 2) {
                return Ok((format!("{name}({c})"), t));
            }
        }
        if name == "atan2" || (name == "atan" && ev.len() == 2) {
            return self.gen_call("atan2", &ev, line);
        }
        let binary = match name {
            "min" => Some("min"),
            "max" => Some("max"),
            "pow" => Some("pow"),
            "mod" => Some("modulo"),
            "step" => Some("step"),
            _ => None,
        };
        if let Some(rust) = binary {
            need(2)?;
            if ev.iter().all(|(_, t)| *t == Ty::Int) && (name == "min" || name == "max") {
                return Ok((format!("({}).{name}({})", ev[0].0, ev[1].0), Ty::Int));
            }
            return self.gen_call(rust, &ev, line);
        }
        if ["mix", "clamp", "smoothstep"].contains(&name) {
            need(3)?;
            if name == "clamp" && ev.iter().all(|(_, t)| *t == Ty::Int) {
                return Ok((
                    format!("({}).clamp({}, {})", ev[0].0, ev[1].0, ev[2].0),
                    Ty::Int,
                ));
            }
            return self.gen_call(name, &ev, line);
        }
        match name {
            "saturate" => {
                need(1)?;
                self.gen_call(
                    "clamp",
                    &[
                        ev[0].clone(),
                        ("0.0".into(), Ty::Float),
                        ("1.0".into(), Ty::Float),
                    ],
                    line,
                )
            }
            "dot" | "distance" => {
                need(2)?;
                let (ca, cb, _) = self.common(&ev[0], &ev[1], line)?;
                Ok((format!("{name}({ca}, {cb})"), Ty::Float))
            }
            "length" => {
                need(1)?;
                Ok((format!("length({})", ev[0].0), Ty::Float))
            }
            "normalize" => {
                need(1)?;
                Ok((format!("normalize({})", ev[0].0), ev[0].1))
            }
            "cross" => {
                need(2)?;
                Ok((format!("cross({}, {})", ev[0].0, ev[1].0), Ty::Vec3))
            }
            "reflect" => {
                need(2)?;
                Ok((format!("reflect({}, {})", ev[0].0, ev[1].0), ev[0].1))
            }
            _ => self.err(line, &format!("unknown function {name}")),
        }
    }

    /// A component-wise builtin: the widest argument decides, scalars splat.
    fn gen_call(&self, rust: &str, ev: &[Typed], line: u32) -> Result<Typed> {
        let width = ev
            .iter()
            .map(|(_, t)| {
                if *t == Ty::Int || t.size() == 0 {
                    1
                } else {
                    t.size()
                }
            })
            .max()
            .unwrap_or(1);
        let ty = Ty::vector(width);
        let mut args = Vec::new();
        for (c, t) in ev {
            let (mut c, mut t) = (c.clone(), *t);
            if t == Ty::Int {
                c = self.to(&c, t, Ty::Float, 0)?;
                t = Ty::Float;
            }
            if t != ty {
                c = self.to(&c, t, ty, line)?;
            }
            args.push(c);
        }
        Ok((format!("{rust}({})", args.join(", ")), ty))
    }

    fn lvalue(&mut self, e: &Expr) -> Result<(String, Ty, Write)> {
        match e {
            Expr::Var(n, l) => {
                let (code, ty) = self.var(n, *l)?;
                Ok((code.clone(), ty, Write::Plain(code)))
            }
            Expr::Dot(base, sw, line) => {
                let (bc, bt, _) = self.lvalue(base)?;
                let n = bt.size();
                let distinct =
                    sw.chars().collect::<std::collections::HashSet<_>>().len() == sw.len();
                if n == 0 || !distinct {
                    return self.err(*line, "bad swizzle assignment");
                }
                let idx: Vec<usize> = sw.chars().filter_map(comp).collect();
                if idx.len() == 1 {
                    let code = format!("{bc}.{}", field(idx[0]));
                    return Ok((code.clone(), Ty::Float, Write::Plain(code)));
                }
                let read = self.dot(base, sw, *line)?.0;
                Ok((read, Ty::vector(idx.len()), Write::Swizzle(bc, idx)))
            }
            Expr::Idx(base, i, line) => {
                let (b, bt) = self.ex(base)?;
                let (i, _) = self.ex(i)?;
                let ety = match &**base {
                    Expr::Var(n, _) => self
                        .sc
                        .get(n)
                        .and_then(|(ty, _, arr)| arr.as_ref().map(|_| *ty)),
                    _ => None,
                };
                let Some(ety) = ety else {
                    return if bt.is_vec() {
                        self.err(*line, "assignment to a vector element by index")
                    } else {
                        self.err(*line, "unsupported indexed assignment")
                    };
                };
                let code = format!("{b}[{i} as usize]");
                Ok((code.clone(), ety, Write::Plain(code)))
            }
            _ => self.err(0, "cannot assign here"),
        }
    }

    fn write(&mut self, w: &Write, rhs: &str) -> String {
        match w {
            Write::Plain(code) => format!("{code} = {rhs};"),
            Write::Swizzle(bc, idx) => {
                let t = self.fresh("w");
                let sets: Vec<String> = idx
                    .iter()
                    .enumerate()
                    .map(|(j, &i)| format!("{bc}.{} = {t}.{};", field(i), field(j)))
                    .collect();
                format!("{{ let {t} = {rhs}; {} }}", sets.join(" "))
            }
        }
    }

    /// Emit a statement as lines indented by `ind` levels.
    ///
    /// # Errors
    /// On anything the typing rejects.
    pub fn stmts(&mut self, node: &Stmt, ind: usize) -> Result<Vec<String>> {
        let pad = "    ".repeat(ind);
        match node {
            Stmt::Block(list) => {
                let mut out = vec![format!("{pad}{{")];
                self.sc.stack.push(HashMap::new());
                for s in list {
                    out.extend(self.stmts(s, ind + 1)?);
                }
                self.sc.stack.pop();
                out.push(format!("{pad}}}"));
                Ok(out)
            }
            Stmt::Decl(ty, decls, line) => {
                let mut out = Vec::new();
                for (name, n, init) in decls {
                    if let Some(n) = n {
                        let (cnt, _) = self.ex(n)?;
                        self.sc.put(name, *ty, false, Some(cnt.clone()));
                        out.push(format!(
                            "{pad}let mut {} = [{}; {cnt} as usize];",
                            rsname(name),
                            zero(*ty)?
                        ));
                        continue;
                    }
                    if let Some(init) = init {
                        let (c, t) = self.ex(init)?;
                        let c = self.to(&c, t, *ty, *line)?;
                        out.push(format!(
                            "{pad}let mut {}: {} = {c};",
                            rsname(name),
                            ty.rust()
                        ));
                    } else {
                        out.push(format!(
                            "{pad}let mut {}: {} = {};",
                            rsname(name),
                            ty.rust(),
                            zero(*ty)?
                        ));
                    }
                    self.sc.put(name, *ty, false, None);
                }
                Ok(out)
            }
            Stmt::Assign(op, lhs, rhs, line) => {
                let (rc, rt) = self.ex(rhs)?;
                let (lc, lt, w) = self.lvalue(lhs)?;
                let val = if op == "=" {
                    self.to(&rc, rt, lt, *line)?
                } else {
                    let (v, vt) = self.compound(&op[..1], &(lc, lt), &(rc, rt), *line)?;
                    self.to(&v, vt, lt, *line)?
                };
                Ok(vec![format!("{pad}{}", self.write(&w, &val))])
            }
            Stmt::Expr(e, _) => {
                let (c, _) = self.ex(e)?;
                Ok(vec![format!("{pad}let _ = {c};")])
            }
            Stmt::If(c, a, b, _) => {
                let (c, _) = self.ex(c)?;
                let mut out = vec![format!("{pad}if {c} {{")];
                out.extend(self.sub(a, ind + 1)?);
                if let Some(b) = b {
                    out.push(format!("{pad}}} else {{"));
                    out.extend(self.sub(b, ind + 1)?);
                }
                out.push(format!("{pad}}}"));
                Ok(out)
            }
            Stmt::For(f) => self.for_loop(f, ind),
            Stmt::While(c, body, _) => {
                let (c, _) = self.ex(c)?;
                let mut out = vec![format!("{pad}while {c} {{")];
                out.extend(self.sub(body, ind + 1)?);
                out.push(format!("{pad}}}"));
                Ok(out)
            }
            Stmt::Return(None, _) => Ok(vec![format!("{pad}return;")]),
            Stmt::Return(Some(e), line) => {
                let (c, t) = self.ex(e)?;
                Ok(vec![format!(
                    "{pad}return {};",
                    self.to(&c, t, self.ret, *line)?
                )])
            }
            Stmt::Break => Ok(vec![format!("{pad}break;")]),
            Stmt::Continue => Ok(vec![format!("{pad}continue;")]),
        }
    }

    /// `a op= b`: the arithmetic of the pair (matrices after the scalar and vector cases).
    fn compound(&self, op: &str, a: &Typed, b: &Typed, line: u32) -> Result<Typed> {
        self.arith_plain(op, a, b, line)
    }

    /// A branch body: a block's statements without braces, or one statement.
    fn sub(&mut self, node: &Stmt, ind: usize) -> Result<Vec<String>> {
        self.sc.stack.push(HashMap::new());
        let mut out = Vec::new();
        let r = match node {
            Stmt::Block(list) => list.iter().try_for_each(|s| {
                out.extend(self.stmts(s, ind)?);
                Ok(())
            }),
            _ => self.stmts(node, ind).map(|v| out = v),
        };
        self.sc.stack.pop();
        r.map(|()| out)
    }

    fn for_loop(&mut self, f: &ForLoop, ind: usize) -> Result<Vec<String>> {
        let pad = "    ".repeat(ind);
        self.sc.stack.push(HashMap::new());
        let r = self.for_body(f, ind, &pad);
        self.sc.stack.pop();
        r
    }

    /// `for (int i = a; i < b; i++)` with `i` untouched by the body: a Rust range.
    fn simple_range(f: &ForLoop) -> Option<(&str, &Expr, &str, &Expr)> {
        let Some(Stmt::Decl(Ty::Int, decls, _)) = &f.init else {
            return None;
        };
        let [(name, None, Some(start))] = decls.as_slice() else {
            return None;
        };
        let Some(Expr::Bin(op, l, r, _)) = &f.cond else {
            return None;
        };
        if op != "<" && op != "<=" {
            return None;
        }
        if !matches!(&**l, Expr::Var(n, _) if n == name) {
            return None;
        }
        let Some(Stmt::Assign(sop, target, one, _)) = &f.step else {
            return None;
        };
        if sop != "+="
            || *one != Expr::Int("1".into())
            || !matches!(target, Expr::Var(n, _) if n == name)
        {
            return None;
        }
        if assigns(&f.body, name) || has_continue(&f.body) {
            return None;
        }
        Some((name, start, op, r))
    }

    fn for_body(&mut self, f: &ForLoop, ind: usize, pad: &str) -> Result<Vec<String>> {
        let mut out = Vec::new();
        if let Some((name, start, op, end)) = Self::simple_range(f) {
            let (a, _) = self.ex(start)?;
            let (b, bt) = self.ex(end)?;
            let b = self.to(&b, bt, Ty::Int, f.line)?;
            self.sc.put(name, Ty::Int, false, None);
            let rng = if op == "<" {
                format!("{a}..{b}")
            } else {
                format!("{a}..={b}")
            };
            out.push(format!("{pad}for {} in {rng} {{", rsname(name)));
            out.extend(self.sub(&f.body, ind + 1)?);
            out.push(format!("{pad}}}"));
            return Ok(out);
        }
        out.push(format!("{pad}{{"));
        if let Some(init) = &f.init {
            out.extend(self.stmts(init, ind + 1)?);
        }
        let c = match &f.cond {
            Some(c) => self.ex(c)?.0,
            None => "true".to_string(),
        };
        let cont = has_continue(&f.body);
        if cont {
            self.unit.warn.push(format!(
                "{}:{}: for loop with continue emitted as loop",
                self.fname, f.line
            ));
            out.push(format!("{pad}    let mut first = true;"));
            out.push(format!("{pad}    loop {{"));
            out.push(format!("{pad}        if !first {{"));
            if let Some(step) = &f.step {
                out.extend(self.stmts(step, ind + 3)?);
            }
            out.push(format!("{pad}        }}"));
            out.push(format!("{pad}        first = false;"));
            out.push(format!("{pad}        if !({c}) {{ break; }}"));
        } else {
            out.push(format!("{pad}    while {c} {{"));
        }
        out.extend(self.sub(&f.body, ind + 2)?);
        if let Some(step) = &f.step
            && !cont
        {
            out.extend(self.stmts(step, ind + 2)?);
        }
        out.push(format!("{pad}    }}"));
        out.push(format!("{pad}}}"));
        Ok(out)
    }
}

fn root_var(e: &Expr) -> Option<&str> {
    match e {
        Expr::Dot(b, ..) | Expr::Idx(b, ..) => root_var(b),
        Expr::Var(n, _) => Some(n),
        _ => None,
    }
}

fn assigns(s: &Stmt, name: &str) -> bool {
    match s {
        Stmt::Assign(_, lhs, ..) => root_var(lhs) == Some(name),
        Stmt::Block(l) => l.iter().any(|x| assigns(x, name)),
        Stmt::If(_, a, b, _) => assigns(a, name) || b.as_ref().is_some_and(|b| assigns(b, name)),
        Stmt::For(f) => {
            f.init.as_ref().is_some_and(|x| assigns(x, name))
                || f.step.as_ref().is_some_and(|x| assigns(x, name))
                || assigns(&f.body, name)
        }
        Stmt::While(_, b, _) => assigns(b, name),
        _ => false,
    }
}

fn has_continue(s: &Stmt) -> bool {
    match s {
        Stmt::Continue => true,
        Stmt::Block(l) => l.iter().any(has_continue),
        Stmt::If(_, a, b, _) => has_continue(a) || b.as_ref().is_some_and(|b| has_continue(b)),
        _ => false,
    }
}

/// Emit every function of the program. `pure` functions take no uniforms (the prelude).
///
/// # Errors
/// On anything the typing rejects.
pub fn emit_funcs(
    unit: &mut Unit,
    items: &Items,
    pure: bool,
    keep: Option<&std::collections::HashSet<String>>,
) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut emitted = std::collections::HashSet::new();
    for (file, it) in items {
        let Item::Func(func) = it else { continue };
        let rname = if func.name == "main" {
            "main_".to_string()
        } else {
            unit.add_func(&func.name, func.ret, &func.params)
        };
        let key = (
            file.clone(),
            func.name.clone(),
            func.params.iter().map(|p| p.ty).collect::<Vec<_>>(),
        );
        if func.name != "main" && seen.contains(&key) {
            continue;
        }
        if emitted.contains(&rname) && func.name != "main" {
            continue;
        }
        if keep.is_some_and(|k| !k.contains(&rname)) {
            continue;
        }
        emitted.insert(rname.clone());
        seen.insert(key);
        let frame = !unit.frame_children.is_empty();
        let consts = if unit.fold {
            unit.const_items.clone()
        } else {
            Default::default()
        };
        let mut em = Emit::new(unit, file);
        em.ret = func.ret;
        let mut ps: Vec<String> = Vec::new();
        if !pure {
            ps.push("uni_: &U".into());
            if frame {
                ps.push("src_: &Frame".into());
            }
        }
        for Param { mode, ty, name } in &func.params {
            if *mode == Mode::In {
                em.sc.put(name, *ty, false, None);
                ps.push(format!("mut {}: {}", rsname(name), ty.rust()));
            } else {
                em.sc.put(name, *ty, true, None);
                ps.push(format!("{}: &mut {}", rsname(name), ty.rust()));
            }
        }
        let mut lines = Vec::new();
        for s in &fold_top(&func.body, &consts) {
            lines.extend(em.stmts(s, 1)?);
        }
        let rt = if func.ret == Ty::Void {
            String::new()
        } else {
            format!(" -> {}", func.ret.rust())
        };
        out.push(format!(
            "pub fn {rname}({}){rt} {{\n{}\n}}\n",
            ps.join(", "),
            lines.join("\n")
        ));
    }
    Ok(out)
}

/// Replace whole-word `key` by `value` everywhere in `text`.
///
/// # Errors
/// Never in practice; the pattern is built from an escaped word.
pub fn define(text: &str, key: &str, value: &str) -> Result<String> {
    let re = Regex::new(&format!(r"\b{}\b", regex::escape(key)))
        .map_err(|e| Error::new(e.to_string()))?;
    Ok(re.replace_all(text, regex::NoExpand(value)).into_owned())
}

/// The names of the emitted functions that `main_` reaches, by name occurrence in their bodies.
#[must_use]
pub fn reachable(funcs: &[String]) -> std::collections::HashSet<String> {
    let head = |f: &String| {
        f.strip_prefix("pub fn ")
            .and_then(|r| r.split('(').next())
            .map(str::to_string)
    };
    let names: Vec<Option<String>> = funcs.iter().map(head).collect();
    let word = |text: &str, name: &str| {
        text.match_indices(name).any(|(i, _)| {
            let b = text.as_bytes();
            let before = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
            let end = i + name.len();
            let after = end >= b.len() || !(b[end].is_ascii_alphanumeric() || b[end] == b'_');
            before && after
        })
    };
    let mut live: std::collections::HashSet<String> = ["main_".to_string()].into();
    loop {
        let before = live.len();
        for (f, n) in funcs.iter().zip(&names) {
            if n.as_ref().is_some_and(|n| live.contains(n)) {
                for m in names.iter().flatten() {
                    if !live.contains(m) && word(f, m) {
                        live.insert(m.clone());
                    }
                }
            }
        }
        if live.len() == before {
            return live;
        }
    }
}

/// The consts of a program, by name: (type, expression, line, file).
type Consts = std::collections::HashMap<String, (Ty, Expr, u32, String)>;

/// The value of a number literal, with `(..)` and `-` looked through.
fn literal(e: &Expr, k: &Consts) -> Option<f64> {
    match e {
        Expr::Float(t) | Expr::Int(t) => t.trim_end_matches(['f', 'h']).parse().ok(),
        Expr::Paren(a) => literal(a, k),
        Expr::Var(n, _) => k.get(n).and_then(|(_, e, ..)| literal(e, k)),
        Expr::Un(op, a) if op == "-" => literal(a, k).map(|v| -v),
        _ => None,
    }
}

/// `Some(truth)` of a comparison of two literals (what a `#define`d switch leaves behind).
fn constant_truth(c: &Expr, k: &Consts) -> Option<bool> {
    match c {
        Expr::Paren(a) => constant_truth(a, k),
        Expr::Bin(op, a, b, _) => {
            let (a, b) = (literal(a, k)?, literal(b, k)?);
            Some(match op.as_str() {
                "<" => a < b,
                ">" => a > b,
                "<=" => a <= b,
                ">=" => a >= b,
                "==" => (a - b).abs() < f64::EPSILON,
                "!=" => (a - b).abs() >= f64::EPSILON,
                _ => return None,
            })
        }
        _ => None,
    }
}

fn ends_in_return(body: &[Stmt]) -> bool {
    match body.last() {
        Some(Stmt::Return(..)) => true,
        Some(Stmt::Block(b)) => ends_in_return(b),
        _ => false,
    }
}

/// The top-level statements of a function with the `if`s on constants resolved: the branch that cannot run is
/// dropped, and what follows a branch that always returns goes with it.
fn fold_top(body: &[Stmt], k: &Consts) -> Vec<Stmt> {
    let mut out = Vec::new();
    for s in body {
        let folded = match s {
            Stmt::If(c, a, b, _) => constant_truth(c, k).map(|truth| {
                let taken: Option<&Stmt> = if truth { Some(a) } else { b.as_deref() };
                taken.map(|t| match t {
                    Stmt::Block(v) => v.clone(),
                    other => vec![other.clone()],
                })
            }),
            _ => None,
        };
        match folded {
            None => out.push(s.clone()),
            Some(None) => {}
            Some(Some(inner)) => {
                if ends_in_return(&inner) {
                    out.extend(fold_top(&inner, k));
                    break;
                }
                out.push(Stmt::Block(fold_top(&inner, k)));
            }
        }
    }
    out
}
