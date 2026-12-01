<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/logo/wordmark.svg">
  <img alt="Plató" src="brand/logo/wordmark-ink.svg" width="220">
</picture>

A film set for your app, directed from a chat. **[plato.jsolee.workers.dev](https://plato.jsolee.workers.dev)**

Plató puts real screenshots and recordings of your live app into 3D devices under studio lights, moves the camera and renders stills and videos for Instagram, the App Store or a launch. It ships an MCP server, so Claude can capture your app, film it in use and cut the video for you.

![A phone showing bitllets.cat on a pedestal under a spotlight, rendered by Plató](docs/hero.jpg)

- **Real app, real use.** Headless Chrome captures phone-sized screens with an iOS status bar, and records real use: scrolls, taps with touch ripples, typing. iOS Simulator too.
- **A studio, not a template.** iPhone 17 Pro, Pixel, iPad Pro and MacBook Pro built from signed distance fields, on real 3D sets: a seamless cyclorama, a pedestal, an arch, stepped blocks or orbs.
- **Cinematic light.** A spot key with falloff and visible haze, colored rim lights, a wash on the wall, and five setups (studio, spotlight, neon, sunset, daylight). Motion blur, smooth bokeh, color grades that never touch the app's screen, focus-pull and flash transitions, handheld drift, lens shift.
- **Directed from a chat.** Claude reads the guide, picks a template, checks stills and renders the cut.
- **On your Mac.** Rust and Metal. 55 ms a frame at 1080 × 1920 with 2× supersampling on an M4; cinematic quality averages 8 samples a frame. No uploads, no watermark.

Everything animates: each value can be constant, move from A to B, or follow keyframes. Scenes are plain JSON ([GUIDE.md](GUIDE.md)).

## Install

Needs Apple Silicon, Rust, [ffmpeg](https://ffmpeg.org) (`brew install ffmpeg`) and Google Chrome.

```bash
./bundle.sh --install
```

Builds `target/Plató.app` and copies it to `/Applications`.

## Direct it from Claude

Claude Desktop, in `~/Library/Application Support/Claude/claude_desktop_config.json`, then restart Claude:

```json
"mcpServers": {
  "plato": { "command": "/Applications/Plató.app/Contents/MacOS/plato", "args": ["mcp"] }
}
```

Claude Code:

```bash
claude mcp add --scope user plato -- /Applications/Plató.app/Contents/MacOS/plato mcp
```

Then ask: *"Fes un reel d'Instagram de bitllets.cat: grava com es canvia el color de la marca al configurador i acaba amb el logo."*

| Tool | Does |
|---|---|
| `guide` | Scene format and art direction |
| `list_templates` | Six starting scenes: hero orbit, scroll reveal, duo, laptop opening, spin reveal, promo reel |
| `capture_url` | Screenshot a live web app as phone, tablet or desktop, after optional steps |
| `record_url` | Record real use of a web app as mp4 |
| `capture_simulator` | Screenshot or record the booted iOS Simulator |
| `render_image` | Render a still and return it for review |
| `render_video` | Render the mp4 on a background thread; short renders return the file and a contact sheet |
| `render_status` | Wait for a longer render and return its result |
| `open_in_app` | Open the scene in the editor |

Captures and renders land in `~/Movies/Plato`. The editor follows the scene Claude is working on.

## Editor

Drop a screenshot or a recording on the preview to put it on screen. Set the backdrop, lights and lens, then each shot's camera, devices and titles. Scrub the timeline, export a still or render the video. Edits autosave and changes from Claude reload live.

![The editor](docs/editor.jpg)

## CLI

```bash
plato [scene.json]                                  # editor
plato render scene.json out.mp4                     # or out.png --time 2.5
plato capture https://bitllets.cat phone '[]' --full
plato record https://bitllets.cat phone '[{"scroll":1200,"duration":2500}]' --setup '[...]'
plato mcp                                           # MCP server on stdio
```

## Inside

| | |
|---|---|
| `src/shader.wgsl` | Devices as SDFs, materials, studio light, ground, depth of field, bloom, composite |
| `src/render.rs` | wgpu passes, screen textures, title sprites, readback |
| `src/scene.rs` | Scene JSON, animation tracks, easing |
| `src/browser.rs` | Chrome DevTools Protocol captures and recordings |
| `src/media.rs` | ffmpeg in and out, text, status bar |
| `src/mcp.rs` | MCP server |
| `src/gui.rs` | Editor |
| `GUIDE.md`, `templates/` | What Claude reads and starts from |
| `DESIGN.md`, `brand/` | Brand system, marks and icon |
| `site/` | The landing page (static, Cloudflare Workers). `cd site && npx wrangler@4 deploy` |
