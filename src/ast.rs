//! The syntax tree of the AGSL subset: scalars, vectors, matrices, functions with `out` parameters, loops.

/// A value type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ty {
    /// `float`, `half`.
    Float,
    /// `int`.
    Int,
    /// `bool`.
    Bool,
    /// `float2`, `half2`, `vec2`.
    Vec2,
    /// `float3`, `half3`, `vec3`.
    Vec3,
    /// `float4`, `half4`, `vec4`.
    Vec4,
    /// `float2x2`, `mat2`.
    Mat2,
    /// `float3x3`, `mat3`.
    Mat3,
    /// `void`.
    Void,
}

impl Ty {
    /// The type a source keyword names, if it is one.
    #[must_use]
    pub fn from_keyword(word: &str) -> Option<Self> {
        Some(match word {
            "float" | "half" => Self::Float,
            "int" => Self::Int,
            "bool" => Self::Bool,
            "vec2" | "float2" | "half2" | "int2" => Self::Vec2,
            "vec3" | "float3" | "half3" | "int3" => Self::Vec3,
            "vec4" | "float4" | "half4" => Self::Vec4,
            "mat2" | "float2x2" | "half2x2" => Self::Mat2,
            "mat3" | "float3x3" | "half3x3" => Self::Mat3,
            "void" => Self::Void,
            _ => return None,
        })
    }

    /// The name in GLSL spelling, which is how overloads are named.
    #[must_use]
    pub const fn glsl(self) -> &'static str {
        match self {
            Self::Float => "float",
            Self::Int => "int",
            Self::Bool => "bool",
            Self::Vec2 => "vec2",
            Self::Vec3 => "vec3",
            Self::Vec4 => "vec4",
            Self::Mat2 => "mat2",
            Self::Mat3 => "mat3",
            Self::Void => "void",
        }
    }

    /// The Rust type.
    #[must_use]
    pub const fn rust(self) -> &'static str {
        match self {
            Self::Float => "f32",
            Self::Int => "i32",
            Self::Bool => "bool",
            Self::Vec2 => "Vec2",
            Self::Vec3 => "Vec3",
            Self::Vec4 => "Vec4",
            Self::Mat2 => "Mat2",
            Self::Mat3 => "Mat3",
            Self::Void => "()",
        }
    }

    /// Components: 1 for scalars, 2 to 4 for vectors, 0 for the rest.
    #[must_use]
    pub const fn size(self) -> usize {
        match self {
            Self::Float | Self::Int | Self::Bool => 1,
            Self::Vec2 => 2,
            Self::Vec3 => 3,
            Self::Vec4 => 4,
            _ => 0,
        }
    }

    /// The float type of `n` components.
    #[must_use]
    pub const fn vector(n: usize) -> Self {
        match n {
            2 => Self::Vec2,
            3 => Self::Vec3,
            4 => Self::Vec4,
            _ => Self::Float,
        }
    }

    /// Is this a vector of 2 to 4 floats?
    #[must_use]
    pub const fn is_vec(self) -> bool {
        matches!(self, Self::Vec2 | Self::Vec3 | Self::Vec4)
    }

    /// Is this a matrix?
    #[must_use]
    pub const fn is_mat(self) -> bool {
        matches!(self, Self::Mat2 | Self::Mat3)
    }
}

/// An expression. `u32` fields are source lines.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// A float literal, without its suffix.
    Float(String),
    /// An integer literal.
    Int(String),
    /// `true` or `false`.
    Bool(bool),
    /// `( e )`.
    Paren(Box<Expr>),
    /// A name.
    Var(String, u32),
    /// A prefix operator `-`, `+` or `!`.
    Un(String, Box<Expr>),
    /// A binary operator.
    Bin(String, Box<Expr>, Box<Expr>, u32),
    /// `c ? a : b`.
    Tern(Box<Expr>, Box<Expr>, Box<Expr>, u32),
    /// `e.swizzle`.
    Dot(Box<Expr>, String, u32),
    /// `e[i]`.
    Idx(Box<Expr>, Box<Expr>, u32),
    /// `f(args)`: a constructor, a builtin or a user function.
    Call(String, Vec<Expr>, u32),
    /// `e.method(args)`: only `child.eval(p)`.
    Method(Box<Expr>, String, Vec<Expr>, u32),
}

/// One declarator of a declaration: name, array length, initialiser.
pub type Declarator = (String, Option<Expr>, Option<Expr>);

/// A statement.
#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    /// `{ ... }`.
    Block(Vec<Stmt>),
    /// `float a = 1.0, b;`.
    Decl(Ty, Vec<Declarator>, u32),
    /// `lhs op= rhs` (`++` is `+= 1`).
    Assign(String, Expr, Expr, u32),
    /// An expression statement.
    Expr(Expr, u32),
    /// `if (c) a else b`.
    If(Expr, Box<Stmt>, Option<Box<Stmt>>, u32),
    /// `for (init; cond; step) body`.
    For(Box<ForLoop>),
    /// `while (c) body`.
    While(Expr, Box<Stmt>, u32),
    /// `return e;`.
    Return(Option<Expr>, u32),
    /// `break;`.
    Break,
    /// `continue;`.
    Continue,
}

/// A `for` loop.
#[derive(Clone, Debug, PartialEq)]
pub struct ForLoop {
    /// The initialiser.
    pub init: Option<Stmt>,
    /// The condition.
    pub cond: Option<Expr>,
    /// The step.
    pub step: Option<Stmt>,
    /// The body.
    pub body: Stmt,
    /// Source line.
    pub line: u32,
}

/// How a parameter is passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// By value.
    In,
    /// Written by the callee.
    Out,
    /// Read and written.
    InOut,
}

/// A function parameter.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    /// How it is passed.
    pub mode: Mode,
    /// Its type.
    pub ty: Ty,
    /// Its name.
    pub name: String,
}

/// A function.
#[derive(Clone, Debug, PartialEq)]
pub struct Func {
    /// Return type.
    pub ret: Ty,
    /// Name.
    pub name: String,
    /// Parameters.
    pub params: Vec<Param>,
    /// The statements of the body.
    pub body: Vec<Stmt>,
}

/// A top-level item.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// `uniform shader name;`.
    Child(String),
    /// `uniform T name[n];`.
    Uniform(Ty, String, Option<Expr>),
    /// `const T name = e;`.
    Const(Ty, String, Expr, u32),
    /// A function.
    Func(Func),
}
