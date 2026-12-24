//! Writes `calls.rs`: one arm per `LegaiaRuntime` export, called by name.
//!
//! The play page's JavaScript calls the runtime through the exports
//! `#[wasm_bindgen]` marks in `crates/web-play/src`. This reads those `impl`
//! blocks and writes, for each export whose types cross the bridge
//! (`src/wire.rs`), an arm that reads its arguments, calls the native method
//! and answers its result. The rest are listed in `UNBRIDGED`, so that a page
//! that calls one fails instead of drawing something else.

use quote::ToTokens;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("web-play's sources")
        .map(|e| e.expect("a directory entry").path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            out.push(p);
        }
    }
}

fn text(t: &impl ToTokens) -> String {
    t.to_token_stream().to_string().replace(' ', "")
}

/// Left out of a native build.
fn wasm_only(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("cfg") && {
            let t = text(&a.meta);
            t.contains("wasm32") && !t.contains("not(")
        }
    })
}

/// `(the owned type an argument is read as, how the call passes it)`.
fn argument(ty: &str) -> Option<(String, &'static str)> {
    let scalar = |t: &str| {
        matches!(
            t,
            "u8" | "i8"
                | "u16"
                | "i16"
                | "u32"
                | "i32"
                | "usize"
                | "f32"
                | "f64"
                | "bool"
                | "String"
        )
    };
    let lanes = |t: &str| matches!(t, "u8" | "u16" | "u32" | "i32" | "f32");
    if scalar(ty) {
        return Some((ty.to_string(), ""));
    }
    if ty == "&str" {
        return Some(("String".to_string(), "&"));
    }
    if let Some(t) = ty.strip_prefix("&[").and_then(|t| t.strip_suffix(']')) {
        return lanes(t).then(|| (format!("Vec<{t}>"), "&"));
    }
    if let Some(t) = ty.strip_prefix("Vec<").and_then(|t| t.strip_suffix('>')) {
        return lanes(t).then(|| (ty.to_string(), ""));
    }
    if let Some(t) = ty.strip_prefix("Option<").and_then(|t| t.strip_suffix('>')) {
        return scalar(t).then(|| (ty.to_string(), ""));
    }
    None
}

fn main() {
    let src = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../web-play/src");
    println!("cargo:rerun-if-changed={}", src.display());
    let mut files = Vec::new();
    sources(&src, &mut files);
    let (mut arms, mut names) = (String::new(), Vec::new());
    // `readers`: the exports on `&self`, whose answer stands until another changes the runtime.
    let (mut unbridged, mut readers) = (Vec::new(), Vec::new());
    for f in files {
        let file = syn::parse_file(&std::fs::read_to_string(&f).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for item in &file.items {
            let syn::Item::Impl(im) = item else { continue };
            let exported = im.attrs.iter().any(|a| a.path().is_ident("wasm_bindgen"));
            if !exported || text(&im.self_ty) != "LegaiaRuntime" || wasm_only(&im.attrs) {
                continue;
            }
            for it in &im.items {
                let syn::ImplItem::Fn(m) = it else { continue };
                if !matches!(m.vis, syn::Visibility::Public(_)) {
                    continue;
                }
                let name = m.sig.ident.to_string();
                if wasm_only(&m.attrs) {
                    unbridged.push(name);
                    continue;
                }
                let method = m.sig.receiver().is_some();
                let args: Option<Vec<_>> = m
                    .sig
                    .inputs
                    .iter()
                    .filter_map(|a| match a {
                        syn::FnArg::Typed(t) => Some(argument(&text(&t.ty))),
                        syn::FnArg::Receiver(_) => None,
                    })
                    .collect();
                let ret = match &m.sig.output {
                    syn::ReturnType::Default => String::new(),
                    syn::ReturnType::Type(_, t) => text(t),
                };
                // `Result<T, JsValue>` is bridged: its error is a trap here.
                let opaque = ret.contains("js_sys") || ret == "JsValue" || !method;
                let (false, Some(args)) = (opaque, args) else {
                    // An associated function has no instance to forward.
                    if method {
                        unbridged.push(name);
                    }
                    continue;
                };
                let _ = write!(arms, "        {name:?} => {{");
                for (i, (ty, _)) in args.iter().enumerate() {
                    let _ = write!(arms, " let a{i}: {ty} = a.take({i})?;");
                }
                let pass: Vec<String> = args
                    .iter()
                    .enumerate()
                    .map(|(i, (_, by))| format!("{by}a{i}"))
                    .collect();
                let _ = writeln!(arms, " rt.{name}({}).answer() }}", pass.join(", "));
                let shared = m.sig.receiver().is_some_and(|r| r.mutability.is_none());
                if shared && !name.contains("take") {
                    readers.push(name.clone());
                }
                names.push(name);
            }
        }
    }
    let out = format!(
        "pub const BRIDGED: &[&str] = &{names:?};\n\
         pub const UNBRIDGED: &[&str] = &{unbridged:?};\n\
         pub const READERS: &[&str] = &{readers:?};\n\
         #[allow(clippy::unit_arg)]\n\
         pub fn call(rt: &mut LegaiaRuntime, name: &str, a: &Args<'_>) -> anyhow::Result<Answer> {{\n\
         \x20   Ok(match name {{\n{arms}\
         \x20       _ => anyhow::bail!(\"not an export: {{name}}\"),\n    }})\n}}\n"
    );
    let dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(dir.join("calls.rs"), out).unwrap();
}
