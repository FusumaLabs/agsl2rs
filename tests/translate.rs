//! The translator on small programs: what GLSL does implicitly must be explicit in the Rust.

use agsl2rs::standalone::translate;

fn rust(src: &str) -> String {
    translate(&[("t.agsl".into(), src.into())], "m").unwrap_or_else(|e| panic!("{e}"))
}

fn fails(src: &str) -> String {
    translate(&[("t.agsl".into(), src.into())], "m")
        .expect_err("should not translate")
        .to_string()
}

#[test]
fn scalars_splat_and_ints_convert() {
    let r = rust("float f(float2 p, int n) { return length(p) * n + 1; }");
    assert!(
        r.contains("pub fn f(uni_: &U, mut p: Vec2, mut n: i32) -> f32"),
        "{r}"
    );
    assert!(r.contains("(n as f32)"), "{r}");
    let r = rust("float2 g(float2 p) { return p * 2.0 + 1.0; }");
    assert!(r.contains("((p * 2.0) + 1.0)"), "{r}");
}

#[test]
fn swizzles_read_and_write() {
    let r = rust("float3 h(float4 c) { float3 r = c.xyz; r.xy = c.zw; r.z += 1.0; return r.zyx; }");
    assert!(r.contains("vec3(c.x, c.y, c.z)"), "{r}");
    assert!(r.contains("r.x = w"), "{r}");
    assert!(r.contains("r.z = (r.z + 1.0)"), "{r}");
}

#[test]
fn out_parameters_become_mutable_references() {
    let r = rust(
        "void split(float v, out float a, out float b) { a = floor(v); b = fract(v); }\nfloat u(float v) { float a; float b; split(v, a, b); return a + b; }",
    );
    assert!(r.contains("a: &mut f32"), "{r}");
    assert!(r.contains("split(uni_, v, &mut a, &mut b)"), "{r}");
    assert!(r.contains("(*a) = floor(v);"), "{r}");
}

#[test]
fn overloads_are_told_apart_by_parameter_types() {
    let r = rust(
        "float k(float a) { return a; }\nfloat k(float2 a) { return a.x; }\nfloat z() { return k(1.0) + k(float2(1.0, 2.0)); }",
    );
    assert!(r.contains("fn k_float("), "{r}");
    assert!(r.contains("fn k_vec2("), "{r}");
}

#[test]
fn counting_loops_become_ranges_and_continue_a_loop() {
    let r = rust(
        "float s() { float t = 0.0; for (int i = 0; i < 4; i++) { t += float(i); } return t; }",
    );
    assert!(r.contains("for i in 0..4 {"), "{r}");
    let r = rust(
        "float s() { float t = 0.0; for (int i = 0; i < 4; i++) { if (i == 2) continue; t += 1.0; } return t; }",
    );
    assert!(r.contains("let mut first = true;"), "{r}");
}

#[test]
fn consts_are_consts_when_they_can_be() {
    let r = rust(
        "const float A = 2.0 * 3.0;\nconst float2 B = float2(1.0, 2.0);\nfloat f() { return A + B.x; }",
    );
    assert!(r.contains("pub const A: f32"), "{r}");
    assert!(r.contains("pub fn B() -> Vec2"), "{r}");
}

#[test]
fn uniforms_are_collected_in_a_struct() {
    let r =
        rust("uniform float time;\nuniform float2 pts[4];\nfloat f() { return time + pts[1].x; }");
    assert!(r.contains("pub time: f32"), "{r}");
    assert!(r.contains("pub pts: [Vec2; 4]"), "{r}");
}

#[test]
fn errors_name_the_file_and_line() {
    let e = fails("float f() {\n  return nope(1.0);\n}");
    assert!(e.contains("t.agsl:2") && e.contains("nope"), "{e}");
    let e = fails("float f() { return 1.0 }");
    assert!(e.contains("t.agsl:1"), "{e}");
}
