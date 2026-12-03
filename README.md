<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo/wordmark.svg">
    <img alt="Fresnel" src="brand/logo/wordmark-ink.svg" width="280">
  </picture>
</p>

<p align="center">
  <b>Your app, under studio light.</b><br>
  Product films of live apps on 3D devices, rendered on your Mac or Windows PC and directed from a chat with Claude.
</p>

<p align="center">
  <a href="https://fresnel.jsolee.workers.dev">Website</a> &nbsp;·&nbsp;
  <a href="#install">Install</a> &nbsp;·&nbsp;
  <a href="#direct-it-from-claude">Use it from Claude</a> &nbsp;·&nbsp;
  <a href="GUIDE.md">Scene guide</a>
</p>

<br>

<img src="docs/banner.jpg" alt="An iPad, a MacBook Pro, an iPhone and a Pixel floating in front of Fresnel's ring lens, each showing a live screen. Rendered by Fresnel.">

<br>

<table>
<tr>
<td width="42%" valign="top"><img src="docs/film.webp" width="360" alt="Fresnel's own 16-second launch film: a phone turning as the lights come up, a whip into its camera moves, two phones under stage beams, a spiral in front of the lens and an end card"></td>
<td valign="top">

### One prompt, one film

Fresnel puts real screenshots and recordings of your app into 3D devices, lights them like a product and cuts a film you could run before a keynote.

> *Make a 16-second film of yourapp.com in the keynote style: record the sign-up flow, cut to the music and end on the logo.*

Claude captures the screens, records the app in use at a frame-perfect 60 fps, fills a template with your brand, checks every shot and renders. The film on the left is Fresnel's own, made that way and rendered on an M4 in under two minutes:

- the lights come up as the phone turns
- a whip into the camera moves, with a zoom into the UI
- a rack focus between two phones under stage beams
- a giant title behind the phone
- an end card that passes every check

</td>
</tr>
</table>

## A camera that knows the moves

One word per shot, on a product-film ease. Shots cut by `dissolve`, `whip`, `zoom`, focus pull, flash or dip, and with a `bpm` every cut lands on the beat.

<table>
<tr>
<td align="center"><img src="docs/moves/reveal.webp" width="276" alt="Reveal: the camera swings round from behind the phone to its screen"><br><code>reveal</code></td>
<td align="center"><img src="docs/moves/orbit.webp" width="276" alt="Orbit: a slow arc around the phone"><br><code>orbit</code></td>
<td align="center"><img src="docs/moves/push.webp" width="276" alt="Push: a dolly in toward the screen"><br><code>push</code></td>
</tr>
<tr>
<td align="center"><img src="docs/moves/dolly-zoom.webp" width="276" alt="Dolly zoom: the phone holds its size while the set behind it stretches"><br><code>dolly-zoom</code></td>
<td align="center"><img src="docs/moves/spiral.webp" width="276" alt="Spiral: orbit, push and rise at once"><br><code>spiral</code></td>
<td align="center"><img src="docs/moves/whip.webp" width="276" alt="Whip: a fast pan that smears into the next shot"><br><code>"transition": "whip"</code></td>
</tr>
</table>

Also `pull`, `rise`, `descend`, `drift`. Devices move on their own too: `turn`, `spin`, `rise`, `drop`, `tilt`, `slide-in`, `slide-out`, `settle`.

## Start from a template

Seven starting scenes, filled with your brand kit by `list_templates`. Each one passes `check` as shipped.

<table>
<tr>
<td align="center"><img src="docs/templates/keynote.webp" width="200" alt="Keynote template: lights come up on a phone, a whip to the app in use, two phones under beams, a spiral, an end card"><br><code>keynote</code> · 16 s</td>
<td align="center"><img src="docs/templates/promo_reel.webp" width="200" alt="Promo reel template: a phone rises into a hook, whips to the app and two phones, an end card"><br><code>promo_reel</code> · 12 s</td>
<td align="center"><img src="docs/templates/hero_orbit.webp" width="200" alt="Hero orbit template: one phone settling as the camera orbits over an aurora"><br><code>hero_orbit</code> · 5 s</td>
<td align="center"><img src="docs/templates/spin_reveal.webp" width="200" alt="Spin reveal template: a phone spins under a neon arch, then a title"><br><code>spin_reveal</code> · 6 s</td>
</tr>
<tr>
<td align="center"><img src="docs/templates/scroll_reveal.webp" width="200" alt="Scroll reveal template: a phone in a light studio plays a scrolling recording under changing captions"><br><code>scroll_reveal</code> · 7 s</td>
<td align="center"><img src="docs/templates/duo_tilt.webp" width="200" alt="Duo tilt template: two phones rise and drop into place among warm orbs"><br><code>duo_tilt</code> · 5 s</td>
<td align="center" colspan="2"><img src="docs/templates/laptop_open.webp" width="410" alt="Laptop open template: a MacBook lid opens under stage beams as the camera pushes in"><br><code>laptop_open</code> · 5.5 s</td>
</tr>
</table>

## Every device, up close

<img src="docs/detail.jpg" alt="Close-ups: the iPhone's camera module with sapphire lenses and a Fresnel-lens flash, and the MacBook's key caps and speaker grille">

iPhone 17 Pro, Pixel, iPad Pro and MacBook Pro, built from signed distance fields and shaded like the real things: sapphire lens covers with coated reflections, a flash that is itself a Fresnel lens, LiDAR, brushed titanium with polished chamfers, frosted back glass, key caps in a recessed well and speaker grilles. Screens keep their blacks under any light: the studio shows on them as a soft sheen, never as stripes across the app, and a glint still sweeps across the glass once per shot.

## Sets, light and lens

<img src="docs/sets.jpg" alt="The same phone on four sets: a pedestal, a seamless cyclorama, a neon arch and floating orbs">

- **Backdrops in the world.** A giant Fresnel lens, drifting aurora, stage beams, your logo or a photo, on a plane behind the devices: they take perspective, blur with depth of field and show up in reflections.
- **Light.** Keynote, studio, spotlight, neon, sunset and daylight setups, an HDRI studio, haze, rim lights and lights that can come up mid-shot.
- **Lens and grade.** Depth of field with rack focus, bloom, 8 to 16 samples of motion blur a frame, AgX tone mapping and your brand's LUT. The app's own screen is never graded.

## See the edit, check it like a director

<img src="docs/storyboard.jpg" alt="Storyboard of the five-shot launch film: a column per shot with its start, middle and end frames, timing, transition and moves">

`storyboard` draws the whole film on one image. `check` reviews every shot before anything renders: devices cut by the frame, screens too small to read, titles over a device, under Instagram's bars or without contrast against the brightest part behind them. With `fix` it moves the camera and the titles, recolors them, reviews again and hands back the fixed scene.

<img src="docs/editor.jpg" alt="The Fresnel editor with the Check panel open, listing what it can fix and an Apply fixes button">

## Install

**macOS** (Apple Silicon, Metal). Needs Rust, [ffmpeg](https://ffmpeg.org) (`brew install ffmpeg`) and Google Chrome.

```bash
./bundle.sh --install
```

Builds `target/Fresnel.app` and copies it to `/Applications`.

**Windows 10 and 11** (x64, DirectX 12). Needs ffmpeg (`winget install Gyan.FFmpeg`) and Google Chrome, or Microsoft Edge, which every Windows has. Download `Fresnel-windows-x64.zip` from the [latest release](https://github.com/Jsolee/fresnel/releases/latest), unzip it and run:

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

It installs to `%LOCALAPPDATA%\Programs\Fresnel`, adds Fresnel to the Start menu and prints the line that connects it to Claude. To build it yourself: `.\bundle.ps1 -Install` (needs Rust). The exe is not signed yet, so SmartScreen asks once. Captures and renders land in `Videos\Fresnel`.

## Direct it from Claude

Claude Code (on Windows, use the path `install.ps1` prints):

```bash
claude mcp add --scope user fresnel -- /Applications/Fresnel.app/Contents/MacOS/fresnel mcp
```

Claude Desktop, in `~/Library/Application Support/Claude/claude_desktop_config.json`, then restart Claude:

```json
"mcpServers": {
  "fresnel": { "command": "/Applications/Fresnel.app/Contents/MacOS/fresnel", "args": ["mcp"] }
}
```

| Tool | Does |
|---|---|
| `guide` | Scene format and art direction |
| `list_templates` | Seven starting scenes that pass `check` as shipped, filled with your brand kit |
| `brand` | Save the brand kit: name, colors, logo, font, LUT, music |
| `capture_url` | Screenshot a live web app as phone, tablet or desktop, after optional steps |
| `record_url` | Record real use of a web app as a frame-perfect 60 fps mp4 |
| `capture_simulator` | Screenshot or record the booted iOS Simulator (macOS) |
| `capture_app` | Screenshot or record a desktop app's window (macOS or Windows) |
| `render_image` | Render a still and return it for review |
| `storyboard` | The whole film on one image |
| `check` | Review a scene before rendering; with `fix` it repairs what it can |
| `render_video` | Render on a background thread: every format and cut-down, H.264, 10-bit ProRes, GIF or WebP |
| `render_status` | Wait for a longer render and return its result |
| `open_in_app` | Open the scene in the editor, which follows Claude's later edits |

Captures and renders land in `~/Movies/Fresnel` (`Videos\Fresnel` on Windows).

## Deliver

- **Every format from one scene.** `formats: ["story", "post", "landscape"]` reframes the film; titles keep their size relative to the frame.
- **Cut-downs.** `versions: [6, 15]` keeps the opening and the end card and fits what it can between.
- **Masters.** `"codec": "prores"` for 10-bit ProRes 422 HQ, `"prores4444"` for 4444.
- **Loops.** An output ending in `.gif` or `.webp` makes a looping file for a README, Dribbble or chat.
- **Sound.** Finds the music's tempo and first beat, cuts on it and adds synthesised whooshes, swells and hits.

## Editor

Drop a screenshot or a recording on the preview to put it on screen. Set the backdrop, lights and lens, then each shot's camera, devices and titles. Scrub the timeline, run Check, open the storyboard, export a still or render the film. Edits autosave and changes from Claude reload live.

## CLI

```bash
fresnel [scene.json]                                 # editor
fresnel render scene.json out.mp4                    # or .gif, .webp, or out.png --time 2.5
fresnel check scene.json [--fix]                     # review; --fix repairs it in place
fresnel storyboard scene.json board.png
fresnel capture https://yourapp.com phone '[]' --full
fresnel record https://yourapp.com phone '[{"scroll":1200,"duration":2500}]'
fresnel capture-app Safari 5                         # an app's window, 5 s
fresnel mcp                                          # MCP server on stdio
```

## Inside

| | |
|---|---|
| `src/shader.wgsl` | Devices as SDFs, materials, studio light, backdrops, depth of field, bloom, AgX, LUT |
| `src/render.rs` | wgpu passes, motion-blur accumulation, screen textures, title sprites, readback |
| `src/scene.rs` | Scene JSON, animation tracks, camera and device moves, easing |
| `src/export.rs` | Video, formats, cut-downs, storyboard |
| `src/check.rs` | The pre-flight review and its fixes |
| `src/media.rs` | ffmpeg in and out, text, tempo detection, sound synthesis |
| `src/browser.rs` | Chrome DevTools Protocol captures and virtual-clock recordings |
| `src/mcp.rs`, `src/gui.rs` | MCP server and editor |
| `src/os.rs` | What differs between macOS, Windows and Linux |
| `bundle.sh`, `bundle.ps1`, `.github/workflows/windows.yml` | The Mac app, the Windows zip and its CI build |
| `GUIDE.md`, `templates/` | What Claude reads and starts from |
| `DESIGN.md`, `brand/` | Brand system, marks and icon |
| `site/`, `docs/` | The landing page and these images: `site/render.sh`, then `docs/render.sh` |

<br>

<p align="center"><sub>Rust · wgpu on Metal and DirectX 12 · WGSL · ffmpeg · Chrome DevTools Protocol. Everything renders locally: no uploads, no watermark.</sub></p>

## License

Fresnel is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Issues and pull requests are welcome.
