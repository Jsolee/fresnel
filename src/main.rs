mod browser;
mod export;
mod gui;
mod mcp;
mod media;
mod render;
mod scene;

use std::path::PathBuf;

fn usage() -> ! {
    eprintln!(
        "Fresnel — 3D device mockups & promo videos\n\n  fresnel [scene.json]              open the editor\n  fresnel render <scene.json> <out.mp4|out.png> [--time s]\n  fresnel capture <url> [phone|tablet|desktop] [steps-json] [--full]\n  fresnel record <url> [phone|tablet|desktop] <steps-json> [--setup steps-json]\n  fresnel mcp                       MCP server on stdio"
    );
    std::process::exit(2)
}

fn load(path: &str) -> scene::Scene {
    let txt = std::fs::read_to_string(path).unwrap_or_else(|e| fail(format!("{path}: {e}")));
    serde_json::from_str(&txt).unwrap_or_else(|e| fail(format!("{path}: {e}")))
}

fn fail(e: String) -> ! {
    eprintln!("error: {e}");
    std::process::exit(1)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("render") => {
            let (Some(sp), Some(out)) = (args.get(1), args.get(2)) else { usage() };
            let sc = load(sp);
            let mut r = render::Renderer::headless().unwrap_or_else(|e| fail(e));
            let out = PathBuf::from(out);
            let t0 = std::time::Instant::now();
            let res = if out.extension().is_some_and(|e| e == "png" || e == "jpg") {
                let t = args.iter().position(|a| a == "--time").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(sc.duration() * 0.5);
                export::render_png(&mut r, &sc, t, &out).map(|_| ())
            } else {
                export::render_video(&mut r, &sc, &out, &mut |p| eprint!("\r{:>3.0}%", p * 100.0)).map(|_| ())
            };
            for e in &r.errors {
                eprintln!("warning: {e}");
            }
            res.unwrap_or_else(|e| fail(e));
            eprintln!("\n{} in {:.1}s", out.display(), t0.elapsed().as_secs_f32());
        }
        Some(cmd @ ("capture" | "record")) => {
            let Some(url) = args.get(1) else { usage() };
            let dev = args.get(2).map(String::as_str).unwrap_or("phone");
            let steps: serde_json::Value = args.get(3).map(|s| serde_json::from_str(s).unwrap_or_else(|e| fail(e.to_string()))).unwrap_or(serde_json::json!([]));
            let full = args.iter().any(|a| a == "--full");
            let setup: serde_json::Value = args.iter().position(|a| a == "--setup").and_then(|i| args.get(i + 1)).map(|s| serde_json::from_str(s).unwrap_or_else(|e| fail(e.to_string()))).unwrap_or(serde_json::json!([]));
            let p = if cmd == "record" { browser::record_url(url, dev, &setup, &steps, 4000) } else { browser::capture_url(url, dev, &steps, 4000, full) };
            println!("{}", p.unwrap_or_else(|e| fail(e)).display());
        }
        Some("mcp") => mcp::serve(),
        Some("-h" | "--help") => usage(),
        Some(p) if p.ends_with(".json") => gui_run(PathBuf::from(p)),
        None => gui_run(scene::workdir("").join("current.json")),
        _ => usage(),
    }
}

fn gui_run(path: PathBuf) {
    if let Err(e) = gui::run(path) {
        fail(e.to_string());
    }
}
