<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/logo/wordmark.svg">
  <img alt="Fresnel" src="brand/logo/wordmark-ink.svg" width="240">
</picture>

Your app, under studio light. **[fresnel.jsolee.workers.dev](https://fresnel.jsolee.workers.dev)**

Fresnel puts real screenshots and recordings of your live app into 3D devices, lights them like a product and renders stills and videos for Instagram, the App Store or a launch. It ships an MCP server, so Claude can capture your app, film it in use and cut the video for you.

![A phone showing Fresnel's own launch screen under a spotlight, rendered by Fresnel](docs/hero.jpg)

- **Real app, real use, every frame.** Headless Chrome captures phone-sized screens with an iOS status bar, and records real use (scrolls, taps with touch ripples, typing) at a frame-perfect 60 fps: the page runs on a virtual clock that advances exactly one frame per screenshot. iOS Simulator too.
- **A studio, not a template.** iPhone 17 Pro, Pixel, iPad Pro and MacBook Pro built from signed distance fields, on real 3D sets: a seamless cyclorama, a pedestal, an arch, stepped blocks or orbs.
- **A background with weight.** A giant Fresnel lens whose facets catch a circling light, drifting aurora fields, stage beams, or the app's logo huge behind the phone, changing from shot to shot.
- **Cinematic light.** A spot key with falloff and visible haze, colored rim lights, a wash on the wall, and six setups (keynote, studio, spotlight, neon, sunset, daylight), plus a glint: a strip light that sweeps across the glass once per shot. Motion blur, smooth bokeh, color grades that never touch the app's screen.
- **A camera that knows the moves.** One word per shot: `push`, `pull`, `orbit`, `rise`, `drift`, `dolly-zoom`, `reveal`, `spiral`, on a product-film ease. Shots enter by `dissolve`, `whip`, `zoom`, focus pull, flash or dip, and with a `bpm` every cut lands on the beat. Titles rise word by word out of a blur, like a keynote.
- **A director's eye.** Lights that come up, rack focus, zooms into the UI with callouts, titles huge behind the phone, brushed titanium and an HDRI studio, AgX tone mapping and the brand's LUT. A `check` pass flags cropped devices, unreadable screens and titles without contrast before anything renders, and repairs what it can; a storyboard shows the whole edit on one image.
- **Directed from a chat.** Claude reads the guide, fills a template with the brand kit, checks stills and renders the cut: on the beat of the music with sound design, in every format and cut-down, as an H.264 for social or a 10-bit ProRes master.
- **On your Mac.** Rust and Metal. About 2 minutes for a 16 s 1080 × 1920 film at 60 fps, and 0.3 s for a still, with 8 samples a frame on an M4. No uploads, no watermark.

Everything animates: each value can be constant, move from A to B, or follow keyframes. Scenes are plain JSON ([GUIDE.md](GUIDE.md)).

## Install

Needs Apple Silicon, Rust, [ffmpeg](https://ffmpeg.org) (`brew install ffmpeg`) and Google Chrome.

```bash
./bundle.sh --install
```

Builds `target/Fresnel.app` and copies it to `/Applications`.

## Direct it from Claude

Claude Desktop, in `~/Library/Application Support/Claude/claude_desktop_config.json`, then restart Claude:

```json
"mcpServers": {
  "fresnel": { "command": "/Applications/Fresnel.app/Contents/MacOS/fresnel", "args": ["mcp"] }
}
```

Claude Code:

```bash
claude mcp add --scope user fresnel -- /Applications/Fresnel.app/Contents/MacOS/fresnel mcp
```

Then ask: *"Make a 15-second Apple-style ad for yourapp.com: record the sign-up flow, give it strong backgrounds and end on the logo."*

| Tool | Does |
|---|---|
| `guide` | Scene format and art direction |
| `list_templates` | Seven starting scenes: keynote (an Apple-style ad), hero orbit, scroll reveal, duo, laptop opening, spin reveal, promo reel |
| `capture_url` | Screenshot a live web app as phone, tablet or desktop, after optional steps |
| `record_url` | Record real use of a web app as a frame-perfect 60 fps mp4 |
| `capture_simulator` | Screenshot or record the booted iOS Simulator |
| `capture_mac_app` | Screenshot or record a Mac app's window |
| `brand` | Save the brand kit that templates are filled with |
| `check` | Review a scene before rendering; with `fix` it repairs what it can |
| `storyboard` | The whole film on one image, a row per shot |
| `render_image` | Render a still and return it for review |
| `render_video` | Render the mp4 on a background thread; short renders return the file and a contact sheet |
| `render_status` | Wait for a longer render and return its result |
| `open_in_app` | Open the scene in the editor |

Captures and renders land in `~/Movies/Fresnel`. The editor follows the scene Claude is working on.

## Editor

Drop a screenshot or a recording on the preview to put it on screen. Set the backdrop, lights and lens, then each shot's camera, devices and titles. Scrub the timeline, export a still or render the video. Edits autosave and changes from Claude reload live.

![The editor](docs/editor.jpg)

## CLI

```bash
fresnel [scene.json]                                # editor
fresnel render scene.json out.mp4                   # or out.png --time 2.5
fresnel capture https://yourapp.com phone '[]' --full
fresnel record https://yourapp.com phone '[{"scroll":1200,"duration":2500}]' --setup '[...]'
fresnel mcp                                         # MCP server on stdio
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
