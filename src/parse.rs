//! Lexer and parser.

use crate::ast::{Expr, ForLoop, Func, Item, Mode, Param, Stmt, Ty};
use crate::error::{Error, Result};

/// A token kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Num,
    Id,
    Op,
    Eof,
}

#[derive(Clone, Debug)]
struct Token {
    kind: Kind,
    text: String,
    line: u32,
}

fn lex(src: &str, name: &str) -> Result<Vec<Token>> {
    let b = src.as_bytes();
    let (mut pos, mut line) = (0, 1u32);
    let mut out = Vec::new();
    while pos < b.len() {
        let c = b[pos];
        if c.is_ascii_whitespace() {
            if c == b'\n' {
                line += 1;
            }
            pos += 1;
        } else if src[pos..].starts_with("//") {
            while pos < b.len() && b[pos] != b'\n' {
                pos += 1;
            }
        } else if src[pos..].starts_with("/*") {
            let end = src[pos + 2..]
                .find("*/")
                .ok_or_else(|| Error::new(format!("{name}:{line}: unterminated comment")))?;
            let stop = pos + 2 + end + 2;
            line += u32::try_from(src[pos..stop].matches('\n').count()).unwrap_or(0);
            pos = stop;
        } else if c.is_ascii_digit()
            || (c == b'.' && b.get(pos + 1).is_some_and(u8::is_ascii_digit))
        {
            let start = pos;
            while pos < b.len() && b[pos].is_ascii_digit() {
                pos += 1;
            }
            if pos < b.len() && b[pos] == b'.' {
                pos += 1;
                while pos < b.len() && b[pos].is_ascii_digit() {
                    pos += 1;
                }
            }
            if pos < b.len() && (b[pos] == b'e' || b[pos] == b'E') {
                let mut q = pos + 1;
                if q < b.len() && (b[q] == b'+' || b[q] == b'-') {
                    q += 1;
                }
                if q < b.len() && b[q].is_ascii_digit() {
                    while q < b.len() && b[q].is_ascii_digit() {
                        q += 1;
                    }
                    pos = q;
                }
            }
            if pos < b.len() && (b[pos] == b'f' || b[pos] == b'F') {
                pos += 1;
            }
            out.push(Token {
                kind: Kind::Num,
                text: src[start..pos].to_string(),
                line,
            });
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let start = pos;
            while pos < b.len() && (b[pos].is_ascii_alphanumeric() || b[pos] == b'_') {
                pos += 1;
            }
            out.push(Token {
                kind: Kind::Id,
                text: src[start..pos].to_string(),
                line,
            });
        } else {
            let two = src.get(pos..pos + 2).unwrap_or("");
            let text = if [
                "++", "--", "+=", "-=", "*=", "/=", "==", "!=", "<=", ">=", "&&", "||",
            ]
            .contains(&two)
            {
                two
            } else if "-+*/%<>=!?:;,.(){}[]&|^".contains(c as char) {
                &src[pos..=pos]
            } else {
                let rest: String = src[pos..].chars().take(20).collect();
                return Err(Error::new(format!("{name}:{line}: cannot read {rest:?}")));
            };
            pos += text.len();
            out.push(Token {
                kind: Kind::Op,
                text: text.to_string(),
                line,
            });
        }
    }
    out.push(Token {
        kind: Kind::Eof,
        text: String::new(),
        line,
    });
    Ok(out)
}

struct Parser<'a> {
    t: Vec<Token>,
    i: usize,
    name: &'a str,
}

const LEVELS: [&[&str]; 6] = [
    &["||"],
    &["&&"],
    &["==", "!="],
    &["<", ">", "<=", ">="],
    &["+", "-"],
    &["*", "/"],
];

impl Parser<'_> {
    fn err<T>(&self, msg: &str) -> Result<T> {
        let t = &self.t[self.i];
        Err(Error::new(format!(
            "{}:{}: {msg} (at {:?})",
            self.name, t.line, t.text
        )))
    }

    fn peek(&self, k: usize) -> &Token {
        &self.t[(self.i + k).min(self.t.len() - 1)]
    }

    fn line(&self) -> u32 {
        self.peek(0).line
    }

    fn eat(&mut self) -> Token {
        let t = self.t[self.i].clone();
        self.i += 1;
        t
    }

    fn expect(&mut self, val: &str) -> Result<()> {
        if self.t[self.i].text != val {
            return self.err(&format!("expected {val:?}"));
        }
        self.i += 1;
        Ok(())
    }

    fn at(&self, val: &str) -> bool {
        self.t[self.i].text == val
    }

    fn is_type(&self, k: usize) -> bool {
        let t = self.peek(k);
        t.kind == Kind::Id && Ty::from_keyword(&t.text).is_some()
    }

    fn type_name(&mut self) -> Result<Ty> {
        match Ty::from_keyword(&self.peek(0).text) {
            Some(ty) => {
                self.i += 1;
                Ok(ty)
            }
            None => self.err("type"),
        }
    }

    fn program(&mut self) -> Result<Vec<Item>> {
        let mut items = Vec::new();
        while self.peek(0).kind != Kind::Eof {
            items.push(self.top()?);
        }
        Ok(items)
    }

    fn top(&mut self) -> Result<Item> {
        let line = self.line();
        if self.at("layout") {
            self.i += 1;
            self.expect("(")?;
            while !self.at(")") {
                self.i += 1;
            }
            self.expect(")")?;
        }
        if self.at("uniform") {
            self.i += 1;
            if self.at("shader") {
                self.i += 1;
                let name = self.eat().text;
                self.expect(";")?;
                return Ok(Item::Child(name));
            }
            let ty = self.type_name()?;
            let name = self.eat().text;
            let mut n = None;
            if self.at("[") {
                self.i += 1;
                n = Some(self.expr()?);
                self.expect("]")?;
            }
            self.expect(";")?;
            return Ok(Item::Uniform(ty, name, n));
        }
        if self.at("const") {
            self.i += 1;
            let ty = self.type_name()?;
            let name = self.eat().text;
            self.expect("=")?;
            let e = self.expr()?;
            self.expect(";")?;
            return Ok(Item::Const(ty, name, e, line));
        }
        if !self.is_type(0) {
            return self.err("expected a declaration");
        }
        let ret = self.type_name()?;
        let name = self.eat().text;
        self.expect("(")?;
        let mut params = Vec::new();
        while !self.at(")") {
            let mut mode = Mode::In;
            while ["in", "out", "inout", "const"].contains(&self.peek(0).text.as_str()) {
                match self.eat().text.as_str() {
                    "out" => mode = Mode::Out,
                    "inout" => mode = Mode::InOut,
                    "in" => mode = Mode::In,
                    _ => {}
                }
            }
            let ty = self.type_name()?;
            let pname = self.eat().text;
            params.push(Param {
                mode,
                ty,
                name: pname,
            });
            if self.at(",") {
                self.i += 1;
            }
        }
        self.expect(")")?;
        let body = self.block()?;
        Ok(Item::Func(Func {
            ret,
            name,
            params,
            body,
        }))
    }

    fn block(&mut self) -> Result<Vec<Stmt>> {
        self.expect("{")?;
        let mut out = Vec::new();
        while !self.at("}") {
            out.push(self.stmt()?);
        }
        self.expect("}")?;
        Ok(out)
    }

    fn paren_expr(&mut self) -> Result<Expr> {
        self.expect("(")?;
        let c = self.expr()?;
        self.expect(")")?;
        Ok(c)
    }

    fn stmt(&mut self) -> Result<Stmt> {
        let line = self.line();
        if self.at("{") {
            return Ok(Stmt::Block(self.block()?));
        }
        if self.at("if") {
            self.i += 1;
            let c = self.paren_expr()?;
            let a = self.stmt()?;
            let b = if self.at("else") {
                self.i += 1;
                Some(Box::new(self.stmt()?))
            } else {
                None
            };
            return Ok(Stmt::If(c, Box::new(a), b, line));
        }
        if self.at("for") {
            self.i += 1;
            self.expect("(")?;
            let init = if self.at(";") {
                None
            } else {
                Some(self.simple()?)
            };
            self.expect(";")?;
            let cond = if self.at(";") {
                None
            } else {
                Some(self.expr()?)
            };
            self.expect(";")?;
            let step = if self.at(")") {
                None
            } else {
                Some(self.simple_expr_stmt()?)
            };
            self.expect(")")?;
            let body = self.stmt()?;
            return Ok(Stmt::For(Box::new(ForLoop {
                init,
                cond,
                step,
                body,
                line,
            })));
        }
        if self.at("while") {
            self.i += 1;
            let c = self.paren_expr()?;
            return Ok(Stmt::While(c, Box::new(self.stmt()?), line));
        }
        if self.at("return") {
            self.i += 1;
            let e = if self.at(";") {
                None
            } else {
                Some(self.expr()?)
            };
            self.expect(";")?;
            return Ok(Stmt::Return(e, line));
        }
        if self.at("break") || self.at("continue") {
            let w = self.eat().text;
            self.expect(";")?;
            return Ok(if w == "break" {
                Stmt::Break
            } else {
                Stmt::Continue
            });
        }
        let s = self.simple()?;
        self.expect(";")?;
        Ok(s)
    }

    /// A declaration or an expression statement, without the `;`.
    fn simple(&mut self) -> Result<Stmt> {
        let line = self.line();
        if self.at("const") {
            self.i += 1;
        }
        if self.is_type(0) && self.peek(1).kind == Kind::Id {
            let ty = self.type_name()?;
            let mut decls = Vec::new();
            loop {
                let name = self.eat().text;
                let mut n = None;
                if self.at("[") {
                    self.i += 1;
                    n = Some(self.expr()?);
                    self.expect("]")?;
                }
                let mut init = None;
                if self.at("=") {
                    self.i += 1;
                    init = Some(self.expr()?);
                }
                decls.push((name, n, init));
                if self.at(",") {
                    self.i += 1;
                    continue;
                }
                break;
            }
            return Ok(Stmt::Decl(ty, decls, line));
        }
        self.simple_expr_stmt()
    }

    fn simple_expr_stmt(&mut self) -> Result<Stmt> {
        let line = self.line();
        let one = || Expr::Int("1".into());
        if self.at("++") || self.at("--") {
            let op = if self.eat().text == "++" { "+=" } else { "-=" };
            return Ok(Stmt::Assign(op.into(), self.unary()?, one(), line));
        }
        let e = self.expr()?;
        if ["=", "+=", "-=", "*=", "/="].contains(&self.peek(0).text.as_str()) {
            let op = self.eat().text;
            return Ok(Stmt::Assign(op, e, self.expr()?, line));
        }
        if self.at("++") || self.at("--") {
            let op = if self.eat().text == "++" { "+=" } else { "-=" };
            return Ok(Stmt::Assign(op.into(), e, one(), line));
        }
        Ok(Stmt::Expr(e, line))
    }

    fn expr(&mut self) -> Result<Expr> {
        let c = self.binary(0)?;
        if self.at("?") {
            let line = self.line();
            self.i += 1;
            let a = self.expr()?;
            self.expect(":")?;
            let b = self.expr()?;
            return Ok(Expr::Tern(Box::new(c), Box::new(a), Box::new(b), line));
        }
        Ok(c)
    }

    fn binary(&mut self, lvl: usize) -> Result<Expr> {
        if lvl == LEVELS.len() {
            return self.unary();
        }
        let mut a = self.binary(lvl + 1)?;
        while self.peek(0).kind == Kind::Op && LEVELS[lvl].contains(&self.peek(0).text.as_str()) {
            let line = self.line();
            let op = self.eat().text;
            let b = self.binary(lvl + 1)?;
            a = Expr::Bin(op, Box::new(a), Box::new(b), line);
        }
        Ok(a)
    }

    fn unary(&mut self) -> Result<Expr> {
        if self.peek(0).kind == Kind::Op && ["-", "+", "!"].contains(&self.peek(0).text.as_str()) {
            let op = self.eat().text;
            return Ok(Expr::Un(op, Box::new(self.unary()?)));
        }
        self.postfix()
    }

    fn args(&mut self) -> Result<Vec<Expr>> {
        let mut args = Vec::new();
        while !self.at(")") {
            args.push(self.expr()?);
            if self.at(",") {
                self.i += 1;
            }
        }
        self.expect(")")?;
        Ok(args)
    }

    fn postfix(&mut self) -> Result<Expr> {
        let mut e = self.primary()?;
        loop {
            if self.at(".") {
                self.i += 1;
                let member = self.eat().text;
                if self.at("(") {
                    self.i += 1;
                    let args = self.args()?;
                    e = Expr::Method(Box::new(e), member, args, self.line());
                } else {
                    e = Expr::Dot(Box::new(e), member, self.line());
                }
            } else if self.at("[") {
                self.i += 1;
                let i = self.expr()?;
                self.expect("]")?;
                e = Expr::Idx(Box::new(e), Box::new(i), self.line());
            } else {
                return Ok(e);
            }
        }
    }

    fn primary(&mut self) -> Result<Expr> {
        let Token { kind, text, line } = self.peek(0).clone();
        if kind == Kind::Num {
            self.i += 1;
            if text.bytes().all(|c| c.is_ascii_digit()) {
                return Ok(Expr::Int(text));
            }
            return Ok(Expr::Float(text.trim_end_matches(['f', 'F']).to_string()));
        }
        if self.at("(") {
            self.i += 1;
            let e = self.expr()?;
            self.expect(")")?;
            return Ok(Expr::Paren(Box::new(e)));
        }
        if kind == Kind::Id {
            self.i += 1;
            if text == "true" || text == "false" {
                return Ok(Expr::Bool(text == "true"));
            }
            if self.at("(") {
                self.i += 1;
                return Ok(Expr::Call(text, self.args()?, line));
            }
            return Ok(Expr::Var(text, line));
        }
        self.err("expected an expression")
    }
}

/// Parse one AGSL source into its top-level items.
///
/// # Errors
/// On anything outside the supported subset, naming `name` and the line.
pub fn parse(src: &str, name: &str) -> Result<Vec<Item>> {
    let t = lex(src, name)?;
    Parser { t, i: 0, name }.program()
}
