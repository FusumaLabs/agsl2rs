#!/usr/bin/env python3
"""AGSL -> Rust (pixshade, CPU and rust-gpu).

A typed translator for the GLSL subset the paf-themes shaders use: scalars, vec2/3/4, mat2/3, int/bool, user
functions with `out`/`inout`, consts, loops, ternaries, swizzles. Everything becomes plain Rust over
`pixshade_math::glsl` (a `Gen` trait for the builtins). Uniforms become fields of one struct `U`.

    agsl2rs.py translate  --out DIR  spec.json     # one Rust module per program in the spec

Nothing here is clever on purpose: every expression is typed, scalars are splatted where GLSL broadcasts, ints are
converted where GLSL converts, and anything unknown stops the run with the file and line.
"""
import json
import re
import sys

KEYWORDS = set("""as break const continue crate else enum extern false fn for if impl in let loop match mod move mut pub
ref return self Self static struct super trait true type unsafe use where while async await dyn abstract become box do
final macro override priv typeof unsized virtual yield try""".split())

RS = {"float": "f32", "int": "i32", "bool": "bool", "vec2": "Vec2", "vec3": "Vec3", "vec4": "Vec4",
      "mat2": "Mat2", "mat3": "Mat3", "void": "()"}
SYN = {"half": "float", "half2": "vec2", "half3": "vec3", "half4": "vec4", "float2": "vec2", "float3": "vec3",
       "float4": "vec4", "int2": "vec2", "int3": "vec3", "bool2": "bvec2", "float2x2": "mat2", "half2x2": "mat2",
       "float3x3": "mat3", "half3x3": "mat3", "vec2": "vec2", "vec3": "vec3", "vec4": "vec4", "float": "float",
       "int": "int", "bool": "bool", "void": "void", "mat2": "mat2", "mat3": "mat3"}
SIZE = {"float": 1, "int": 1, "bool": 1, "vec2": 2, "vec3": 3, "vec4": 4}
VEC = {1: "float", 2: "vec2", 3: "vec3", 4: "vec4"}
COMP = {"x": 0, "y": 1, "z": 2, "w": 3, "r": 0, "g": 1, "b": 2, "a": 3, "s": 0, "t": 1, "p": 2, "q": 3}
FIELD = "xyzw"


class Err(Exception):
    pass


def rsname(n):
    return n + "_" if n in KEYWORDS else n


# ------------------------------------------------------------------ lexer

TOK = re.compile(r"""
  (?P<ws>\s+|//[^\n]*|/\*.*?\*/)
 |(?P<num>(?:\d+\.\d*|\.\d+|\d+)(?:[eE][+-]?\d+)?[fF]?)
 |(?P<id>[A-Za-z_][A-Za-z_0-9]*)
 |(?P<op>\+\+|--|\+=|-=|\*=|/=|==|!=|<=|>=|&&|\|\||[-+*/%<>=!?:;,.(){}\[\]&|^])
""", re.X | re.S)


def lex(src, name):
    toks, pos, line = [], 0, 1
    while pos < len(src):
        m = TOK.match(src, pos)
        if not m:
            raise Err(f"{name}:{line}: cannot read {src[pos:pos+20]!r}")
        text = m.group()
        kind = m.lastgroup
        if kind != "ws":
            toks.append((kind, text, line))
        line += text.count("\n")
        pos = m.end()
    toks.append(("eof", "", line))
    return toks


# ------------------------------------------------------------------ parser (AST as tuples)

class Parser:
    def __init__(self, toks, name):
        self.t, self.i, self.name = toks, 0, name

    def err(self, msg):
        raise Err(f"{self.name}:{self.t[self.i][2]}: {msg} (at {self.t[self.i][1]!r})")

    def peek(self, k=0):
        return self.t[min(self.i + k, len(self.t) - 1)]

    def eat(self, val=None):
        tok = self.t[self.i]
        if val is not None and tok[1] != val:
            self.err(f"expected {val!r}")
        self.i += 1
        return tok

    def at(self, val):
        return self.t[self.i][1] == val

    def is_type(self, k=0):
        tk = self.peek(k)
        return tk[0] == "id" and tk[1] in SYN

    # top level
    def program(self):
        items = []
        while self.peek()[0] != "eof":
            items.append(self.top())
        return items

    def top(self):
        line = self.peek()[2]
        if self.at("layout"):
            self.eat()
            self.eat("(")
            while not self.at(")"):
                self.eat()
            self.eat(")")
        if self.at("uniform"):
            self.eat()
            if self.at("shader"):
                self.eat()
                name = self.eat()[1]
                self.eat(";")
                return ("child", name, line)
            ty = SYN[self.eat()[1]]
            name = self.eat()[1]
            n = None
            if self.at("["):
                self.eat()
                n = self.expr()
                self.eat("]")
            self.eat(";")
            return ("uniform", ty, name, n, line)
        if self.at("const"):
            self.eat()
            ty = self.eat()[1]
            ty = SYN.get(ty) or self.err("type")
            name = self.eat()[1]
            self.eat("=")
            e = self.expr()
            self.eat(";")
            return ("const", ty, name, e, line)
        if not self.is_type():
            self.err("expected a declaration")
        ret = SYN[self.eat()[1]]
        name = self.eat()[1]
        self.eat("(")
        params = []
        while not self.at(")"):
            mode = "in"
            while self.peek()[1] in ("in", "out", "inout", "const"):
                m = self.eat()[1]
                if m != "const":
                    mode = m
            ty = SYN[self.eat()[1]]
            pname = self.eat()[1]
            params.append((mode, ty, pname))
            if self.at(","):
                self.eat()
        self.eat(")")
        body = self.block()
        return ("func", ret, name, params, body, line)

    def block(self):
        self.eat("{")
        out = []
        while not self.at("}"):
            out.append(self.stmt())
        self.eat("}")
        return ("block", out)

    def stmt(self):
        line = self.peek()[2]
        if self.at("{"):
            return self.block()
        if self.at("if"):
            self.eat()
            self.eat("(")
            c = self.expr()
            self.eat(")")
            a = self.stmt()
            b = None
            if self.at("else"):
                self.eat()
                b = self.stmt()
            return ("if", c, a, b, line)
        if self.at("for"):
            self.eat()
            self.eat("(")
            init = None if self.at(";") else self.simple()
            self.eat(";")
            cond = None if self.at(";") else self.expr()
            self.eat(";")
            step = None if self.at(")") else self.simple_expr_stmt()
            self.eat(")")
            return ("for", init, cond, step, self.stmt(), line)
        if self.at("while"):
            self.eat()
            self.eat("(")
            c = self.expr()
            self.eat(")")
            return ("while", c, self.stmt(), line)
        if self.at("return"):
            self.eat()
            e = None if self.at(";") else self.expr()
            self.eat(";")
            return ("return", e, line)
        if self.at("break") or self.at("continue"):
            w = self.eat()[1]
            self.eat(";")
            return (w, line)
        s = self.simple()
        self.eat(";")
        return s

    def simple(self):
        """A declaration or an expression statement (no trailing `;`)."""
        line = self.peek()[2]
        if self.at("const"):
            self.eat()
        if self.is_type() and self.peek(1)[0] == "id":
            ty = SYN[self.eat()[1]]
            decls = []
            while True:
                name = self.eat()[1]
                n = None
                if self.at("["):
                    self.eat()
                    n = self.expr()
                    self.eat("]")
                init = None
                if self.at("="):
                    self.eat()
                    init = self.expr()
                decls.append((name, n, init))
                if self.at(","):
                    self.eat()
                    continue
                break
            return ("decl", ty, decls, line)
        return self.simple_expr_stmt()

    def simple_expr_stmt(self):
        line = self.peek()[2]
        if self.peek()[1] in ("++", "--"):
            op = self.eat()[1]
            return ("assign", "+=" if op == "++" else "-=", self.unary(), ("int", "1"), line)
        e = self.expr()
        if self.peek()[1] in ("=", "+=", "-=", "*=", "/="):
            op = self.eat()[1]
            return ("assign", op, e, self.expr(), line)
        if self.peek()[1] in ("++", "--"):
            op = self.eat()[1]
            return ("assign", "+=" if op == "++" else "-=", e, ("int", "1"), line)
        return ("expr", e, line)

    # expressions
    def expr(self):
        return self.ternary()

    def ternary(self):
        c = self.binary(0)
        if self.at("?"):
            line = self.peek()[2]
            self.eat()
            a = self.expr()
            self.eat(":")
            b = self.expr()
            return ("?", c, a, b, line)
        return c

    LEVELS = [["||"], ["&&"], ["==", "!="], ["<", ">", "<=", ">="], ["+", "-"], ["*", "/"]]

    def binary(self, lvl):
        if lvl == len(self.LEVELS):
            return self.unary()
        a = self.binary(lvl + 1)
        while self.peek()[1] in self.LEVELS[lvl] and self.peek()[0] == "op":
            line = self.peek()[2]
            op = self.eat()[1]
            b = self.binary(lvl + 1)
            a = ("bin", op, a, b, line)
        return a

    def unary(self):
        if self.peek()[1] in ("-", "+", "!") and self.peek()[0] == "op":
            line = self.peek()[2]
            op = self.eat()[1]
            return ("un", op, self.unary(), line)
        return self.postfix()

    def postfix(self):
        e = self.primary()
        while True:
            if self.at("."):
                self.eat()
                member = self.eat()[1]
                if self.at("("):
                    self.eat()
                    args = []
                    while not self.at(")"):
                        args.append(self.expr())
                        if self.at(","):
                            self.eat()
                    self.eat(")")
                    e = ("method", e, member, args, self.peek()[2])
                else:
                    e = ("dot", e, member, self.peek()[2])
            elif self.at("["):
                self.eat()
                i = self.expr()
                self.eat("]")
                e = ("idx", e, i, self.peek()[2])
            else:
                return e

    def primary(self):
        k, v, line = self.peek()
        if k == "num":
            self.eat()
            if re.fullmatch(r"\d+", v):
                return ("int", v)
            return ("float", v.rstrip("fF"))
        if self.at("("):
            self.eat()
            e = self.expr()
            self.eat(")")
            return ("paren", e)
        if k == "id":
            self.eat()
            if v == "true" or v == "false":
                return ("bool", v)
            if self.at("("):
                self.eat()
                args = []
                while not self.at(")"):
                    args.append(self.expr())
                    if self.at(","):
                        self.eat()
                self.eat(")")
                return ("call", v, args, line)
            if self.at("[") and v in SYN:  # array constructor float[3](...)
                pass
            return ("var", v, line)
        self.err("expected an expression")


# ------------------------------------------------------------------ typing + emission

BUILTIN_UNARY = {"sin", "cos", "tan", "asin", "acos", "atan", "exp", "exp2", "log", "log2", "sqrt", "inversesqrt",
                 "abs", "sign", "floor", "ceil", "fract", "radians", "degrees", "round", "trunc"}
BUILTIN_BINARY = {"min": "min", "max": "max", "pow": "pow", "mod": "modulo", "step": "step"}
BUILTIN_TERNARY = {"mix", "clamp", "smoothstep"}


def fnum(v):
    if "." not in v and "e" not in v.lower():
        v += ".0"
    if v.startswith("."):
        v = "0" + v
    if v.endswith("."):
        v += "0"
    return v


class Scope:
    def __init__(self):
        self.stack = [{}]

    def push(self):
        self.stack.append({})

    def pop(self):
        self.stack.pop()

    def put(self, name, ty, ref=False, arr=None):
        self.stack[-1][name] = (ty, ref, arr)

    def get(self, name):
        for s in reversed(self.stack):
            if name in s:
                return s[name]
        return None


class Unit:
    """All the functions, consts and uniforms of one program."""

    def __init__(self, external=None):
        self.funcs = {}        # name -> (ret, params)
        self.consts = {}       # name -> (ty, rust const or fn, is_fn)
        self.uniforms = {}     # name -> (ty, arrayLen)
        self.children = set()
        self.const_items = {}  # name -> AST, translated when first used
        self.const_out = []
        self.used = set()
        self.all_pure = False
        self.frame_children = set()   # children read from the picture below (pass `src_` everywhere)
        self.baked = set()
        self.pure = set()      # external functions that take no uniforms
        self.external = external or {"funcs": {}, "consts": {}}
        self.warn = []

    def overloads(self, name):
        return self.funcs.get(name) or self.external["funcs"].get(name) or []

    def add_func(self, name, ret, params):
        lst = self.funcs.setdefault(name, [])
        for o in lst:  # a redefinition (the same helper twice): keep the first
            if [p[1] for p in o[1]] == [p[1] for p in params]:
                return o[2]
        rust = rsname(name)
        lst.append((ret, params, rust))
        if len(lst) > 1:
            for k, (r, ps, _) in enumerate(lst):
                lst[k] = (r, ps, rsname(name) + "_" + "_".join(p[1] for p in ps))
        return lst[-1][2]

    def make_const(self, name):
        it, fname = self.const_items[name]
        self.consts[name] = (it[1], rsname(name), True)  # guards a cycle
        em = Emit(self, fname)
        c, t = em.ex(it[3])
        c = em.to(c, t, it[1], it[4])
        const_ok = it[1] in ("float", "int", "bool") and is_const_expr(it[3])
        rs = rsname(name)
        self.consts[name] = (it[1], rs, not const_ok)
        if const_ok:
            self.const_out.append(f"pub const {rs}: {RS[it[1]]} = {c};")
        else:
            self.const_out.append(f"#[inline]\npub fn {rs}() -> {RS[it[1]]} {{\n    {c}\n}}")


class Emit:
    def __init__(self, unit, fname):
        self.unit, self.fname = unit, fname
        self.sc = Scope()
        self.ret = "void"
        self.tmp = 0

    def fresh(self, base="t"):
        self.tmp += 1
        return f"{base}{self.tmp}"

    def err(self, line, msg):
        raise Err(f"{self.fname}:{line}: {msg}")

    # ---- conversions
    def to(self, code, have, want, line=0):
        if have == want:
            return code
        if want == "float" and have == "int":
            return f"({code} as f32)"
        if want == "int" and have == "float":
            return f"({code} as i32)"
        if want == "float" and have == "bool":
            return f"(if {code} {{ 1.0 }} else {{ 0.0 }})"
        if want in VEC.values() and have == "float":
            return f"{self.splat(want)}({code})"
        if want in VEC.values() and have == "int":
            return f"{self.splat(want)}({code} as f32)"
        self.err(line, f"cannot convert {have} to {want}")

    def splat(self, ty):
        return {"vec2": "Vec2::splat", "vec3": "Vec3::splat", "vec4": "Vec4::splat"}.get(ty) or "(|x| x)"

    def num(self, ty):
        return ty in ("float", "int")

    def promote(self, a, b, line=0):
        """Common type of two operands: int+float -> float, scalar+vec -> vec."""
        (ca, ta), (cb, tb) = a, b
        if ta == tb:
            return ca, cb, ta
        if {ta, tb} == {"int", "float"}:
            return self.to(ca, ta, "float"), self.to(cb, tb, "float"), "float"
        return None

    # ---- expressions: returns (code, type)
    def ex(self, e):
        k = e[0]
        if k == "float":
            return fnum(e[1]), "float"
        if k == "int":
            return e[1], "int"
        if k == "bool":
            return e[1], "bool"
        if k == "paren":
            c, t = self.ex(e[1])
            return f"({c})", t
        if k == "var":
            return self.var(e)
        if k == "un":
            c, t = self.ex(e[2])
            if e[1] == "!":
                return f"(!{c})", "bool"
            if e[1] == "+":
                return c, t
            return f"(-{c})", t
        if k == "bin":
            return self.bin(e)
        if k == "?":
            c, ct = self.ex(e[1])
            a, b = self.ex(e[2]), self.ex(e[3])
            p = self.common(a, b, e[4])
            return f"(if {c} {{ {p[0]} }} else {{ {p[1]} }})", p[2]
        if k == "dot":
            return self.dot(e)
        if k == "idx":
            b, bt = self.ex(e[1])
            i, it = self.ex(e[2])
            base = e[1]
            info = self.sc.get(base[1]) if base[0] == "var" else None
            if info and info[2] is not None:
                return f"{b}[{i} as usize]", info[0]
            if base[0] == "var" and base[1] in self.unit.uniforms and self.unit.uniforms[base[1]][1] is not None:
                return f"{b}[{i} as usize]", self.unit.uniforms[base[1]][0]
            if bt in ("vec2", "vec3", "vec4"):
                return f"{self.field_idx(b, i)}", "float"
            self.err(e[3], "unsupported index")
        if k == "call":
            return self.call(e)
        if k == "method":
            if e[1][0] == "var" and e[1][1] in self.unit.children and e[2] == "eval":
                c, t = self.ex(e[3][0])
                self.unit.used.add("child:" + e[1][1])
                if e[1][1] in self.unit.baked:
                    return f"uni_.eval_{rsname(e[1][1])}({c})", "vec4"
                return f"eval_{rsname(e[1][1])}(src_, uni_, {c})", "vec4"
            self.err(e[4], f"method {e[2]}")
        self.err(0, f"unsupported expression {k}")

    def field_idx(self, b, i):
        return f"{{ let t = {b}; match {i} {{ 0 => t.x, 1 => t.y, 2 => t.z, _ => t.w }} }}"

    def common(self, a, b, line):
        (ca, ta), (cb, tb) = a, b
        if ta == tb:
            return ca, cb, ta
        if "bool" in (ta, tb):
            self.err(line, "bool mix")
        sa, sb = SIZE.get(ta), SIZE.get(tb)
        if sa and sb:
            if sa == 1 and sb == 1:
                return self.to(ca, ta, "float"), self.to(cb, tb, "float"), "float"
            if sa == 1:
                return self.to(ca, ta, tb), cb, tb
            if sb == 1:
                return ca, self.to(cb, tb, ta), ta
        self.err(line, f"mismatched types {ta} and {tb}")

    def var(self, e):
        name, line = e[1], e[2]
        info = self.sc.get(name)
        if info:
            ty, ref, arr = info
            return (f"(*{rsname(name)})" if ref else rsname(name)), ty
        if name not in self.unit.consts and name in self.unit.const_items:
            self.unit.make_const(name)
        if name in self.unit.consts:
            ty, rust, is_fn = self.unit.consts[name]
            return (f"{rust}()" if is_fn else rust), ty
        if name in self.unit.external["consts"]:
            ty, rust, is_fn = self.unit.external["consts"][name]
            return (f"{rust}()" if is_fn else rust), ty
        if name in self.unit.uniforms:
            ty, n = self.unit.uniforms[name]
            self.unit.used.add(name)
            return f"uni_.{rsname(name)}", ty
        self.err(line, f"unknown name {name}")

    def bin(self, e):
        op, line = e[1], e[4]
        a, b = self.ex(e[2]), self.ex(e[3])
        if op in ("&&", "||"):
            return f"({a[0]} {op} {b[0]})", "bool"
        if op in ("==", "!=", "<", ">", "<=", ">="):
            if a[1] == b[1] == "bool":
                return f"({a[0]} {op} {b[0]})", "bool"
            p = self.common(a, b, line)
            return f"({p[0]} {op} {p[1]})", "bool"
        # arithmetic
        ta, tb = a[1], b[1]
        if "mat2" in (ta, tb) or "mat3" in (ta, tb):
            ty = "vec2" if "vec2" in (ta, tb) else ("vec3" if "vec3" in (ta, tb) else ta)
            return f"({a[0]} {op} {b[0]})", ty
        if ta == tb:
            return f"({a[0]} {op} {b[0]})", ta
        if {ta, tb} == {"int", "float"}:
            return f"({self.to(a[0], ta, 'float')} {op} {self.to(b[0], tb, 'float')})", "float"
        sa, sb = SIZE.get(ta), SIZE.get(tb)
        if sa and sb and sa > 1 and sb == 1:
            return f"({a[0]} {op} {self.to(b[0], tb, 'float')})", ta
        if sa and sb and sb > 1 and sa == 1:
            return f"({self.to(a[0], ta, 'float')} {op} {b[0]})", tb
        self.err(line, f"cannot {op} {ta} and {tb}")

    def simple_base(self, code):
        return re.fullmatch(r"[A-Za-z_][A-Za-z_0-9.]*|\(\*[A-Za-z_0-9]+\)", code) is not None

    def dot(self, e):
        base, sw, line = e[1], e[2], e[3]
        b, bt = self.ex(base)
        if bt not in ("vec2", "vec3", "vec4", "float"):
            # a struct-like uniform field? not supported
            self.err(line, f"member {sw} of {bt}")
        if bt == "float":
            self.err(line, f"swizzle of a scalar: {sw}")
        n = SIZE[bt]
        idx = []
        for ch in sw:
            if ch not in COMP or COMP[ch] >= n:
                self.err(line, f"bad swizzle {sw} on {bt}")
            idx.append(COMP[ch])
        if len(idx) == 1:
            return (f"{b}.{FIELD[idx[0]]}" if self.simple_base(b) else f"({b}).{FIELD[idx[0]]}"), "float"
        pre = ""
        v = b
        if not self.simple_base(b):
            v = self.fresh("s")
            pre = f"let {v} = {b}; "
        comps = ", ".join(f"{v}.{FIELD[i]}" for i in idx)
        ctor = {2: "vec2", 3: "vec3", 4: "vec4"}[len(idx)]
        code = f"{ctor}({comps})"
        return (f"{{ {pre}{code} }}" if pre else code), VEC[len(idx)]

    def flatten(self, args, line):
        """Constructor arguments as a list of (component code, ...), binding vectors once."""
        pre, comps = "", []
        for a in args:
            c, t = self.ex(a)
            if t in ("float", "int", "bool"):
                comps.append(self.to(c, t, "float"))
            elif t in ("vec2", "vec3", "vec4"):
                if self.simple_base(c):
                    v = c
                else:
                    v = self.fresh("c")
                    pre += f"let {v} = {c}; "
                comps += [f"{v}.{FIELD[i]}" for i in range(SIZE[t])]
            else:
                self.err(line, f"cannot flatten {t}")
        return pre, comps

    def call(self, e):
        name, args, line = e[1], e[2], e[3]
        # constructors
        if name in SYN and name not in ("void",):
            ty = SYN[name]
            if ty == "float":
                c, t = self.ex(args[0])
                return self.to(c, t, "float"), "float"
            if ty == "int":
                c, t = self.ex(args[0])
                if t == "float":
                    return f"({c} as i32)", "int"
                if t == "bool":
                    return f"(if {c} {{ 1 }} else {{ 0 }})", "int"
                return c, "int"
            if ty == "bool":
                c, t = self.ex(args[0])
                return (f"({c} != 0.0)" if t == "float" else f"({c} != 0)" if t == "int" else c), "bool"
            if ty in ("vec2", "vec3", "vec4"):
                n = SIZE[ty]
                if len(args) == 1:
                    c, t = self.ex(args[0])
                    if t in ("float", "int"):
                        return f"{self.splat(ty)}({self.to(c, t, 'float')})", ty
                    if t == ty:
                        return c, ty
                pre, comps = self.flatten(args, line)
                if len(comps) != n:
                    self.err(line, f"{name} needs {n} components, got {len(comps)}")
                code = f"{ty}({', '.join(comps)})"
                return (f"{{ {pre}{code} }}" if pre else code), ty
            if ty == "mat2":
                pre, comps = self.flatten(args, line)
                return f"mat2({', '.join(comps)})", "mat2"
            if ty == "mat3":
                pre, comps = self.flatten(args, line)
                return f"mat3({', '.join(comps)})", "mat3"
            self.err(line, f"constructor {name}")
        # user functions
        ovs = [o for o in self.unit.overloads(name) if len(o[1]) == len(args)]
        if ovs:
            evs = [self.ex(a) if p[0] == "in" else None for a, p in zip(args, ovs[0][1])]
            best = None
            for o in ovs:
                cost = 0
                for (mode, pty, _), ev in zip(o[1], evs):
                    if ev is None:
                        continue
                    if ev[1] == pty:
                        continue
                    if {ev[1], pty} == {"int", "float"}:
                        cost += 1
                    elif ev[1] == "float" and pty in ("vec2", "vec3", "vec4"):
                        cost += 2
                    else:
                        cost = 99
                if best is None or cost < best[0]:
                    best = (cost, o)
            ret, params, rname = best[1]
            out = []
            for (mode, pty, _), a in zip(params, args):
                if mode == "in":
                    c, t = self.ex(a)
                    out.append(self.to(c, t, pty, line))
                else:
                    out.append(self.lvalue_ref(a, line))
            pure = self.unit.all_pure or (name in self.unit.pure and name not in self.unit.funcs)
            extra = [] if pure else ['uni_'] + (['src_'] if self.unit.frame_children else [])
            return f"{rname}({', '.join(extra + out)})", ret
        # child shader
        if name in self.unit.children or (name == "eval"):
            self.err(line, "child shader call")
        # builtins
        return self.builtin(name, args, line)

    def lvalue_ref(self, a, line):
        if a[0] == "var":
            info = self.sc.get(a[1])
            if info and info[1]:
                return rsname(a[1])  # already a &mut
            return f"&mut {rsname(a[1])}"
        self.err(line, "out argument must be a variable")

    def builtin(self, name, args, line):
        if name == "any" and len(args) == 1 and args[0][0] == "call" and args[0][1] == "notEqual":
            a, b = self.ex(args[0][2][0]), self.ex(args[0][2][1])
            n = SIZE[a[1]]
            return ("{ let a = %s; let b = %s; %s }" % (a[0], b[0], " || ".join(f"a.{FIELD[i]} != b.{FIELD[i]}" for i in range(n)))), "bool"
        ev = [self.ex(a) for a in args]
        if name in BUILTIN_UNARY:
            c, t = ev[0]
            if t == "int":
                c, t = self.to(c, t, "float"), "float"
            if name == "atan" and len(ev) == 2:
                name = "atan2"
            else:
                return f"{name}({c})", t
        if name == "atan2" or (name == "atan" and len(ev) == 2):
            return self.gen_call("atan2", ev, line)
        if name in BUILTIN_BINARY:
            if all(t == "int" for _, t in ev) and name in ("min", "max"):
                return f"({ev[0][0]}).{name}({ev[1][0]})", "int"
            return self.gen_call(BUILTIN_BINARY[name], ev, line)
        if name in BUILTIN_TERNARY:
            if name == "clamp" and all(t == "int" for _, t in ev):
                return f"({ev[0][0]}).clamp({ev[1][0]}, {ev[2][0]})", "int"
            return self.gen_call(name, ev, line)
        if name == "saturate":
            c, t = ev[0]
            return self.gen_call("clamp", [ev[0], ("0.0", "float"), ("1.0", "float")], line)
        if name in ("dot", "distance"):
            a, b = self.match_vec(ev[0], ev[1], line)
            return f"{name}({a[0]}, {b[0]})", "float"
        if name == "length":
            return f"length({ev[0][0]})", "float"
        if name == "normalize":
            return f"normalize({ev[0][0]})", ev[0][1]
        if name == "cross":
            return f"cross({ev[0][0]}, {ev[1][0]})", "vec3"
        if name == "reflect":
            return f"reflect({ev[0][0]}, {ev[1][0]})", ev[0][1]
        self.err(line, f"unknown function {name}")

    def match_vec(self, a, b, line):
        p = self.common(a, b, line)
        return (p[0], p[2]), (p[1], p[2])

    def gen_call(self, rust, ev, line):
        # result type: the widest of the arguments; scalars splat
        width = max(SIZE.get(t, 1) if t != "int" else 1 for _, t in ev)
        ty = VEC[width]
        args = []
        for c, t in ev:
            if t == "int":
                c, t = self.to(c, t, "float"), "float"
            if t != ty:
                c = self.to(c, t, ty, line)
            args.append(c)
        return f"{rust}({', '.join(args)})", ty

    # ---- lvalues
    def lvalue(self, e):
        """(read code, type, write(rhs code of the same type) -> statement string)."""
        k = e[0]
        if k == "var":
            code, ty = self.var(e)
            return code, ty, (lambda rhs: f"{code} = {rhs};")
        if k == "dot":
            base, sw, line = e[1], e[2], e[3]
            bc, bt, bw = self.lvalue(base)
            n = SIZE.get(bt)
            if not n or len(set(sw)) != len(sw):
                self.err(line, "bad swizzle assignment")
            idx = [COMP[ch] for ch in sw]
            if len(idx) == 1:
                f = FIELD[idx[0]]
                return f"{bc}.{f}", "float", (lambda rhs: f"{bc}.{f} = {rhs};")

            def write(rhs):
                t = self.fresh("w")
                return "{ let %s = %s; %s }" % (t, rhs, " ".join(f"{bc}.{FIELD[i]} = {t}.{FIELD[j]};" for j, i in enumerate(idx)))
            return self.dot(e)[0], VEC[len(idx)], write
        if k == "idx":
            b, bt = self.ex(e[1])
            i, it = self.ex(e[2])
            ety = None
            base = e[1]
            info = self.sc.get(base[1]) if base[0] == "var" else None
            if info and info[2] is not None:
                ety = info[0]
            elif bt in ("vec2", "vec3", "vec4"):
                self.err(e[3], "assignment to a vector element by index")
            else:
                self.err(e[3], "unsupported indexed assignment")
            code = f"{b}[{i} as usize]"
            return code, ety, (lambda rhs: f"{code} = {rhs};")
        self.err(0, "cannot assign here")

    # ---- statements
    def stmts(self, node, ind):
        k = node[0]
        pad = "    " * ind
        if k == "block":
            out = [f"{pad}{{"]
            self.sc.push()
            for s in node[1]:
                out += self.stmts(s, ind + 1)
            self.sc.pop()
            out.append(f"{pad}}}")
            return out
        if k == "decl":
            out = []
            for name, n, init in node[2]:
                ty = node[1]
                if n is not None:
                    cnt, _ = self.ex(n)
                    self.sc.put(name, ty, arr=cnt)
                    out.append(f"{pad}let mut {rsname(name)} = [{self.zero(ty)}; {cnt} as usize];")
                    continue
                if init is None:
                    out.append(f"{pad}let mut {rsname(name)}: {RS[ty]} = {self.zero(ty)};")
                else:
                    c, t = self.ex(init)
                    c = self.to(c, t, ty, node[3])
                    out.append(f"{pad}let mut {rsname(name)}: {RS[ty]} = {c};")
                self.sc.put(name, ty)
            return out
        if k == "assign":
            op, lhs, rhs = node[1], node[2], node[3]
            rc, rt = self.ex(rhs)
            lc, lt, w = self.lvalue(lhs)
            if op == "=":
                val = self.to(rc, rt, lt, node[4])
            else:
                o = op[0]
                p = self.arith(o, (lc, lt), (rc, rt), node[4])
                val = p[0]
                val = self.to(val, p[1], lt, node[4])
            return [pad + w(val)]
        if k == "expr":
            c, t = self.ex(node[1])
            return [f"{pad}let _ = {c};"]
        if k == "if":
            c, t = self.ex(node[1])
            out = [f"{pad}if {c} {{"]
            out += self.sub(node[2], ind + 1)
            if node[3] is not None:
                out.append(f"{pad}}} else {{")
                out += self.sub(node[3], ind + 1)
            out.append(f"{pad}}}")
            return out
        if k == "for":
            return self.for_loop(node, ind)
        if k == "while":
            c, t = self.ex(node[1])
            out = [f"{pad}while {c} {{"]
            out += self.sub(node[2], ind + 1)
            out.append(f"{pad}}}")
            return out
        if k == "return":
            if node[1] is None:
                return [f"{pad}return;"]
            c, t = self.ex(node[1])
            return [f"{pad}return {self.to(c, t, self.ret, node[2])};"]
        if k in ("break", "continue"):
            return [f"{pad}{k};"]
        self.err(0, f"statement {k}")

    def arith(self, op, a, b, line):
        return self.bin(("bin", op, ("raw",) + a, ("raw",) + b, line)) if False else self._arith(op, a, b, line)

    def _arith(self, op, a, b, line):
        ta, tb = a[1], b[1]
        if ta == tb:
            return f"({a[0]} {op} {b[0]})", ta
        if {ta, tb} == {"int", "float"}:
            return f"({self.to(a[0], ta, 'float')} {op} {self.to(b[0], tb, 'float')})", "float"
        sa, sb = SIZE.get(ta), SIZE.get(tb)
        if sa and sb and sa > 1 and sb == 1:
            return f"({a[0]} {op} {self.to(b[0], tb, 'float')})", ta
        if sa and sb and sb > 1 and sa == 1:
            return f"({self.to(a[0], ta, 'float')} {op} {b[0]})", tb
        if ta in ("mat2", "mat3") or tb in ("mat2", "mat3"):
            return f"({a[0]} {op} {b[0]})", ta if tb in ("float",) else tb
        self.err(line, f"cannot {op} {ta} and {tb}")

    def sub(self, node, ind):
        """A branch body: a block's statements without braces, or one statement."""
        if node[0] == "block":
            self.sc.push()
            out = []
            for s in node[1]:
                out += self.stmts(s, ind)
            self.sc.pop()
            return out
        self.sc.push()
        out = self.stmts(node, ind)
        self.sc.pop()
        return out

    def zero(self, ty):
        return {"float": "0.0", "int": "0", "bool": "false", "vec2": "Vec2::splat(0.0)", "vec3": "Vec3::splat(0.0)",
                "vec4": "Vec4::splat(0.0)"}.get(ty) or self.err(0, f"zero of {ty}")

    def for_loop(self, node, ind):
        pad = "    " * ind
        init, cond, step, body, line = node[1:]
        self.sc.push()
        out = []
        simple = False
        # for (int i = a; i < b; i++)
        if (init and init[0] == "decl" and init[1] == "int" and len(init[2]) == 1 and init[2][0][2] is not None
                and cond and cond[0] == "bin" and cond[1] in ("<", "<=") and cond[2][0] == "var" and cond[2][1] == init[2][0][0]
                and step and step[0] == "assign" and step[1] == "+=" and step[3] == ("int", "1")
                and step[2][0] == "var" and step[2][1] == init[2][0][0]
                and not self.assigns(body, init[2][0][0]) and not self.has_continue(body)):
            simple = True
        if simple:
            name = init[2][0][0]
            a, at = self.ex(init[2][0][2])
            b, bt = self.ex(cond[3])
            b = self.to(b, bt, "int", line)
            self.sc.put(name, "int")
            rng = f"{a}..{b}" if cond[1] == "<" else f"{a}..={b}"
            out.append(f"{pad}for {rsname(name)} in {rng} {{")
            out += self.sub(body, ind + 1)
            out.append(f"{pad}}}")
        else:
            out.append(f"{pad}{{")
            if init:
                out += self.stmts(init, ind + 1)
            c = "true"
            if cond:
                c, _ = self.ex(cond)
            has_cont = self.has_continue(body)
            if has_cont:
                self.unit.warn.append(f"{self.fname}:{line}: for loop with continue emitted as loop")
                out.append(f"{pad}    let mut first = true;")
                out.append(f"{pad}    loop {{")
                out.append(f"{pad}        if !first {{")
                out += self.stmts(step, ind + 3) if step else []
                out.append(f"{pad}        }}")
                out.append(f"{pad}        first = false;")
                out.append(f"{pad}        if !({c}) {{ break; }}")
            else:
                out.append(f"{pad}    while {c} {{")
            out += self.sub(body, ind + 2)
            if step and not has_cont:
                out += self.stmts(step, ind + 2)
            out.append(f"{pad}    }}")
            out.append(f"{pad}}}")
        self.sc.pop()
        return out

    def assigns(self, node, name):
        if isinstance(node, tuple):
            if node and node[0] == "assign" and self.root_var(node[2]) == name:
                return True
            return any(self.assigns(x, name) for x in node)
        if isinstance(node, list):
            return any(self.assigns(x, name) for x in node)
        return False

    def root_var(self, e):
        while isinstance(e, tuple) and e[0] in ("dot", "idx"):
            e = e[1]
        return e[1] if isinstance(e, tuple) and e[0] == "var" else None

    def has_continue(self, node):
        if isinstance(node, tuple):
            if node and node[0] == "continue":
                return True
            if node and node[0] in ("for", "while"):
                return False  # a nested loop's own continue
            return any(self.has_continue(x) for x in node)
        if isinstance(node, list):
            return any(self.has_continue(x) for x in node)
        return False


def is_const_expr(e):
    """A constant scalar expression (literals, operators, other consts)."""
    k = e[0]
    if k in ("float", "int", "bool"):
        return True
    if k == "var":
        return True
    if k in ("paren",):
        return is_const_expr(e[1])
    if k == "un":
        return is_const_expr(e[2])
    if k == "bin":
        return is_const_expr(e[2]) and is_const_expr(e[3])
    return False


def translate_program(files, external=None, extra_prelude=None):
    """files: [(name, text)] concatenated into one program. Returns (rust, unit)."""
    unit = Unit(external)
    if external:
        unit.pure = set(external["funcs"])
        for k, v in external.get("uniforms", {}).items():
            unit.uniforms[k] = v
    for _, text in files:
        for m in re.finditer(r"\b(\w+)\.eval\(", text):
            unit.children.add(m.group(1))
    items = []
    for name, text in files:
        items += [(name, it) for it in Parser(lex(text, name), name).program()]
    # pass 1: signatures
    for name, it in items:
        if it[0] == "uniform":
            n = None
            if it[3] is not None:
                n = it[3]
            unit.uniforms[it[2]] = (it[1], n)
        elif it[0] == "child":
            unit.children.add(it[1])
    for name, it in items:
        if it[0] == "func":
            unit.add_func(it[2], it[1], it[3])
    for name, it in items:
        if it[0] == "const":
            unit.const_items[it[2]] = (it, name)
    for cname in list(unit.const_items):
        if cname not in unit.consts:
            unit.make_const(cname)
    out = unit.const_out
    return unit, items, out


def emit_funcs(unit, items, mains, pure=False):
    """mains: {file name: rust name for its `main`}."""
    out = []
    seen = set()
    emitted = set()
    for name, it in items:
        if it[0] != "func":
            continue
        ret, fname, params, body = it[1], it[2], it[3], it[4]
        rname = mains.get(name, "main_") if fname == "main" else unit.add_func(fname, ret, params)
        if fname != "main" and (name, fname, tuple(p[1] for p in params)) in seen:
            continue
        if rname in emitted and fname != "main":
            continue
        emitted.add(rname)
        seen.add((name, fname, tuple(p[1] for p in params)))
        em = Emit(unit, f"{name}")
        em.ret = ret
        ps = [] if pure else ["uni_: &U"] + (["src_: &Frame"] if unit.frame_children else [])
        for mode, pty, pname in params:
            if mode == "in":
                em.sc.put(pname, pty)
                ps.append(f"mut {rsname(pname)}: {RS[pty]}")
            else:
                em.sc.put(pname, pty, ref=True)
                ps.append(f"{rsname(pname)}: &mut {RS[pty]}")
        lines = []
        for s in body[1]:
            lines += em.stmts(s, 1)
        rt = "" if ret == "void" else f" -> {RS[ret]}"
        out.append(f"pub fn {rname}({', '.join(ps)}){rt} {{\n" + "\n".join(lines) + "\n}\n")
    return out
