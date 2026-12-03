mod browser;
mod check;
mod export;
mod gui;
mod mcp;
mod media;
mod os;
mod render;
mod scene;

use std::path::PathBuf;

fn usage() -> ! {
    eprintln!(
        "Fresnel — 3D device mockups & promo videos\n\n  fresnel [scene.json]              open the editor\n  fresnel render <scene.json> <out.mp4|out.png> [--time s]\n  fresnel check <scene.json> [--fix]   review a scene; --fix repairs it in place\n  fresnel storyboard <scene.json> <out.png>\n  fresnel capture-app <app name> [seconds]\n  fresnel capture <url> [phone|tablet|desktop] [steps-json] [--full]\n  fresnel record <url> [phone|tablet|desktop] <steps-json> [--setup steps-json]\n  fresnel mcp                       MCP server on stdio"
    );
    std::process::exit(2)
}

fn load(path: &str) -> scene::Scene {
    let txt = std::fs::read_to_string(path).unwrap_or_else(|e| fail(format!("{path}: {e}")));
    let mut s: scene::Scene = serde_json::from_str(&txt).unwrap_or_else(|e| fail(format!("{path}: {e}")));
    if let Some(e) = export::prepare(&mut s) {
        eprintln!("warning: sync: {e}");
    }
    s
}

fn fail(e: String) -> ! {
    eprintln!("error: {e}");
    std::process::exit(1)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_none_or(|a| a.ends_with(".json")) {
        os::hide_own_console();
    }
    match args.first().map(String::as_str) {
        Some("render") => {
            let (Some(sp), Some(out)) = (args.get(1), args.get(2)) else { usage() };
            let sc = load(sp);
            let mut r = render::Renderer::headless().unwrap_or_else(|e| fail(e));
            let out = PathBuf::from(out);
            let t0 = std::time::Instant::now();
            let list = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(|v| v.split(',').map(String::from).collect::<Vec<_>>());
            let res = if out.extension().is_some_and(|e| e == "png" || e == "jpg") {
                let t = args.iter().position(|a| a == "--time").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(sc.duration() * 0.5);
                export::render_png(&mut r, &sc, t, &out).map(|_| ())
            } else {
                // one render per format × version: out-story-15s.mp4 …
                let formats = list("--formats").unwrap_or_else(|| vec![sc.size.clone()]);
                let versions: Vec<Option<f32>> = list("--versions").map(|v| v.iter().filter_map(|x| x.parse().ok()).map(Some).collect()).unwrap_or(vec![None]);
                let many = formats.len() * versions.len() > 1;
                let mut res = Ok(());
                for f in &formats {
                    for v in &versions {
                        let mut s = export::reframe(&sc, f);
                        if let Some(secs) = v {
                            s = export::cutdown(&s, *secs);
                        }
                        let o = if many {
                            let stem = out.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                            let ext = out.extension().map(|x| x.to_string_lossy().to_string()).unwrap_or("mp4".into());
                            out.with_file_name(format!("{stem}-{f}{}.{ext}", v.map(|x| format!("-{x}s")).unwrap_or_default()))
                        } else {
                            out.clone()
                        };
                        res = res.and(export::render_video(&mut r, &s, &o, &mut |p| eprint!("\r{:>3.0}%", p * 100.0)).map(|_| eprintln!("\n{}", o.display())));
                    }
                }
                res
            };
            for e in &r.errors {
                eprintln!("warning: {e}");
            }
            res.unwrap_or_else(|e| fail(e));
            eprintln!("\n{} in {:.1}s", out.display(), t0.elapsed().as_secs_f32());
        }
        Some("capture-app") => {
            let Some(app) = args.get(1) else { usage() };
            let secs = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.0);
            println!("{}", media::capture_app(app, secs).unwrap_or_else(|e| fail(e)).display());
        }
        Some("storyboard") => {
            let (Some(sp), Some(out)) = (args.get(1), args.get(2)) else { usage() };
            let sc = load(sp);
            let mut r = render::Renderer::headless().unwrap_or_else(|e| fail(e));
            let img = export::storyboard(&mut r, &sc).unwrap_or_else(|e| fail(e));
            img.save(out).unwrap_or_else(|e| fail(e.to_string()));
            println!("{out}");
        }
        Some("check") => {
            let Some(sp) = args.get(1) else { usage() };
            let sc = load(sp);
            let mut r = render::Renderer::headless().unwrap_or_else(|e| fail(e));
            if args.iter().any(|a| a == "--fix") {
                let (fixed, done, left) = check::fix(&mut r, &sc);
                for f in &done {
                    println!("fixed · {f}");
                }
                for f in &left {
                    println!("· {f}");
                }
                if !done.is_empty() {
                    std::fs::write(sp, serde_json::to_string_pretty(&fixed).unwrap_or_default() + "\n").unwrap_or_else(|e| fail(e.to_string()));
                    println!("Saved {sp}");
                } else if left.is_empty() {
                    println!("No problems found.");
                }
                return;
            }
            let found = check::check(&mut r, &sc);
            if found.is_empty() {
                println!("No problems found.");
            }
            for f in found {
                println!("· {f}");
            }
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
