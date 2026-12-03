# Fresnel guide

Fresnel renders premium 3D device mockups (iPhone 17 Pro, Pixel, iPad Pro, MacBook Pro) of live apps and turns them into Instagram-ready videos. Everything is described by one **scene** JSON.

## Workflow

1. **Capture the real app.**
   - `capture_url` takes a screenshot in a real headless Chrome. `device: phone` gives a 1206x2622 iPhone screen with an iOS status bar; `desktop` gives 3024x1964 for the MacBook; `tablet` for iPad.
   - `full_page: true` captures the whole page (it scrolls through once first so reveal animations render), for a `scroll` animation inside the phone. Fixed headers and the status bar scroll away with it, so for scrolling **prefer `record_url`** with `scroll` steps.
   - `steps` run before the shot: e.g. `[{"click":"Comprar"}, {"wait":800}]` to show a deeper screen.
   - `record_url` records real use as a **frame-perfect 60 fps** mp4: the page runs on a virtual clock that advances exactly one frame per screenshot, so scrolls, taps (with touch ripples), typing and the app's own animations come out perfectly fluid however busy the Mac is. Use it as a device `screen` to show a feature in action. `setup` steps run before recording starts, e.g. jump to a section: `[{"eval":"document.querySelector('#pricing').scrollIntoView()"},{"wait":600}]`. Keep recordings 3–8 s and pace steps with `after`/`wait` so each change is readable (≥ 900 ms).
   - `capture_simulator` grabs the booted iOS Simulator for native apps (macOS only); `capture_app` grabs a desktop app's window, on macOS or Windows (still or recording), for a MacBook screen.
   - `brand` saves the brand kit (colors, logo, url, tagline, font, LUT, music); `list_templates` then comes back already in the brand.
2. **Pick a template** with `list_templates` and replace every `screen` placeholder with capture paths (absolute, `~/…`, or a bare file name from `~/Movies/Fresnel/captures`): `CAPTURE_PHONE`, `CAPTURE_A`, `CAPTURE_B` (phone screenshots), `CAPTURE_DESKTOP` (a desktop capture), `RECORDING_PHONE_MP4` and `RECORDING_SCROLL_MP4` (record_url clips). With a brand kit, `LOGO_PNG`, `Your App`, `yourapp.com`, the tagline and the colors are already filled in; otherwise replace them too. Every template passes `check` as shipped, so keep titles where they are unless you rerun it.
3. **Preview stills** with `render_image` at 2–3 key times (start, middle, end of the key shot). Look at them critically, adjust, repeat.
   Call **`storyboard`** to see the whole film on one image (start, middle and end of every shot, with its timing, transition and moves) and judge the pacing.
   Then call **`check`**: it reviews every shot like a director at the monitor (devices cut by the frame, a screen too small to read, titles over a device, under Instagram's bars or without enough contrast against the brightest part behind them). With `fix: true` it moves the camera and the titles, shrinks or recolors them, reviews again and returns the fixed scene: render that one. Fix by hand whatever it lists as left; a title over a busy background (bright beams and dark gaps) has no color that reads, so darken the backdrop there or move the title.
4. **Render** with `render_video` (`draft: true` first for a quick motion check). A cinematic render at 60 fps takes a few minutes per 15 s of 9:16 video: if it does not finish within the call you get a job id, then call `render_status` until it returns the mp4. Videos land in `~/Movies/Fresnel/renders`, with the scene JSON saved next to them.
5. **Deliver.** `render_video` with `formats: ["story","post","landscape"]` renders every size from one scene (titles keep their size relative to the frame) and `versions: [6, 15]` adds cut-downs that keep the opening and the end card. For a client master set `"codec": "prores"` (10-bit ProRes 422 HQ .mov) or `"prores4444"`. An `output` ending in `.gif` or `.webp` gives a looping file for a README, Dribbble or chat (WebP is far smaller; GIFs drop the film grain to stay compressible).
6. `open_in_app` opens the scene in the Mac editor for hand tweaks.

## Scene

```jsonc
{
  "size": "story",          // story 1080x1920 (Reels/Stories) | post 1080x1350 | square | landscape 1920x1080 | 4k | "WxH"
  "fps": 60,                // 60 for product films (fluid, Apple-like); 30 for a filmic look
  "quality": 3,             // 3 cinematic: 8 samples per frame, motion blur, clean edges · 2 sharp (2x supersampling) · 1 draft
  "fade": 0.4,              // fade from/to black at start and end (s)
  "audio": "~/Music/track.mp3", // optional music, faded out at the end
  "bpm": 96,                // optional: with `beats` on each shot, every cut lands on the beat of the music
  "sync": true,             // find the music's tempo and first beat: fills bpm and `audio_start` (seconds into the track)
  "sfx": true,              // built-in sound design, synthesised: a panned whoosh on whips and zooms, a rising swell on dissolves, a sub hit on cuts
  "sounds": [{ "file": "~/sfx/tap.wav", "at": 3.2, "gain": 0.6 }],
  "codec": "h264",          // h264 (social) · prores (10-bit 422 HQ master) · prores4444
  "background": { ... },
  "effects": { ... },
  "shots": [ ... ]          // played in order; each shot's `transition` says how it enters
}
```

**For an ad that looks like Apple's:** start from the `keynote` template. Black `void`, `lighting: "keynote"`, `glint` 1–1.2, `ease: "cine"` on every shot, one `move` per shot, `words` titles in `#f5f5f7` at weight 600–650, transitions `whip` → `dissolve` → `zoom` → `dissolve`, `fps` 60, shots of 4–6 beats at 90–110 bpm, and the app's logo screen on the last shot.

### background
| field | default | notes |
|---|---|---|
| `colors` | `["#16161a","#060607"]` | up to four hex colors: the base first, then the lights of `aurora`, `rings` or `beams` |
| `kind` | `linear` | `linear` · `radial` (center → edges) · `aurora` (soft fields of the 2nd–4th colors drifting over the base: Apple wallpapers) · `rings` (a giant Fresnel lens behind the devices, its facets catching a light that circles slowly) · `beams` (stage light shafts fanning down from above) |
| `motion` | 1 | speed of `aurora`, `rings` and `beams` (0 = still) |
| `space` | `world` | `world`: the backdrop is a wall `depth` units behind the first device, so camera moves show parallax, depth of field blurs it by its real distance and the devices reflect it · `screen`: painted flat on the frame |
| `depth` | 6 | how far the world backdrop sits behind the first device |
| `angle` | 180 | linear gradient angle, CSS-like (180 = top → bottom) |
| `glow` | none | hex color of a soft light bloom behind the devices |
| `glow_pos` / `glow_size` / `glow_strength` | `[0.5,0.42]` / 0.45 / 0.25 | position in frame (0..1), radius, intensity (keep 0.1–0.3) |
| `image` | none | photo or graphic behind the devices. A png with transparency is laid over the colors |
| `image_fit` | `cover` | `cover` fills the frame; `contain` places it at `image_pos` (0..1), `image_size` wide (fraction of the frame width) |
| `image_opacity` | 1 | e.g. 0.12–0.2 for a giant wordmark behind the phone |

### effects

**The set is the biggest choice.** `void` keeps the flat backdrop from `background` with an invisible shadow catcher. Every other set is a real 3D studio the lights fall on: a floor that sweeps into a round wall (a cyclorama), plus props.

| field | default | notes |
|---|---|---|
| `set` | `void` | `void`, `cyc` (seamless studio), `plinth` (round pedestal under the first device), `arch` (pedestal and an arch panel behind), `blocks` (stepped blocks), `orbs` (spheres around) |
| `set_color` | first background color | wall and floor color |
| `prop_color` | lighter set color | pedestal, arch, blocks, orbs |
| `lighting` | `studio` | `keynote` (black stage, strong white rims that draw the device's edges: product films) · `studio` (soft key, white rims) · `spotlight` (one hard pool of light from above, visible beam, dark) · `neon` (pink and blue rims, violet wall) · `sunset` (low warm key, blue fill) · `daylight` (bright, airy, soft shadows) |
| `light_color` | none | tints the key and rims, e.g. `#f5d4a1` (tungsten) or the app's brand color |
| `haze` | per lighting | 0–1 atmosphere that makes the key's beam visible |
| `grade` | `neutral` | `warm`, `cool`, `teal-orange`, `mono`, `punch`, `matte`. The app's screen is never graded |
| `motion_blur` | 0.5 | shutter as a fraction of the frame (0.5 = 180°). Video only, with quality 3 |
| `dof` | 0 | depth of field aperture. 3 subtle, 5 cinematic, 9 strong. Background blurs too |
| `focus` | camera distance | focus distance |
| `bloom` / `bloom_threshold` | 0.15 / 0.8 | glow on bright pixels |
| `vignette` | 0.25 | 0..1 |
| `grain` | 0.15 | film grain; keep ≤ 0.2 |
| `ground` | `floor` | invisible shadow-catcher plane: `floor`, `wall` (behind devices, for front shots) or `none` |
| `ground_gap` | 0.35 | gap under devices. 0 = resting on the floor (laptops) |
| `shadow` | 0.6 | ground shadow opacity |
| `reflection` | 0 | glossy mirror floor 0..1 (0.15–0.3 looks premium on dark scenes) |
| `tonemap` | `standard` | `agx`: filmic highlight roll-off (bright glass, glints and bloom fade to white instead of clipping). The app's screen keeps its colors |
| `hdri` | none | an equirectangular studio HDRI (.hdr/.exr) the devices reflect instead of the built-in softboxes; `hdri_intensity`, `hdri_rotation` (degrees) |
| `lut` | none | a .cube 3D LUT on the final image (the brand's grade); `lut_strength` 0..1 |
| `glint` | 0 | a tall strip light that sweeps across the glass and the frame once per shot, the highlight of a product film. 1 standard, up to 2 |
| `light` | `[-0.5,0.8,0.6]` | key light direction for `studio` (top-front-left) |
| `env` / `exposure` | 1 / 1 | studio light intensity / overall exposure |

**Effects animate.** `dof`, `focus`, `bloom`, `vignette`, `reflection`, `env`, `exposure`, `haze` and `glint` take a track like the camera (`[0, 8]` or keyframes); `light` takes `[[x,y,z],[x,y,z]]`; `light_color` and every background color take `["#a", "#b"]` or `[[0,"#a"],[0.6,"#b"]]`. Use it for a **rack focus** (`"focus": [4.2, 6.4]` with `dof` 6 between two phones), a **lights-on** moment (`"exposure": [[0,0.2],[0.3,1]]`), a light that travels (`"light": [[-0.8,0.6,0.5],[0.8,0.6,0.5]]`) or a backdrop that changes color on the beat.

### shot
```jsonc
{
  "duration": 4,
  "beats": 4,                // instead of duration, when the scene has a `bpm`
  "ease": "cine",            // cine (product-film glide) | glide (fast start, long settle) | smooth | ease | linear | in | out | expo | spring | "bezier(0.6,0,0.15,1)"
  "camera": { "yaw": 0, "pitch": 0, "distance": 4.2, "fov": 30, "roll": 0, "target": [0,0,0], "move": "push" },
  "devices": [ ... ],        // up to 4
  "overlays": [ ... ],
  "background": { ... },     // optional, replaces the scene background for this shot
  "effects": { ... },        // optional, replaces ALL scene effects for this shot (give the full set)
  "transition": "cut"        // how this shot enters, see below
}
```

**Transitions** (how a shot enters):
- `cut`: hard cut. Put it on a beat.
- `dissolve`: half-second cross-fade between the two shots, both moving.
- `whip` / `whip-left`: the camera whips right (or left) out of the shot and into the next one, smeared by motion blur. The energetic cut of an ad.
- `zoom`: the camera rushes in, the next shot arrives from further away and settles: a push through the cut.
- `blur` (focus pull), `flash` (white, on a beat or reveal), `dip` (through black, before an end card).

**Animation.** Every number can be a constant `4.2`, a move over the shot `[5.2, 4.3]`, or keyframes `[[0,5.2],[0.4,4.6],[1,4.3]]` (time 0..1 of the shot, eased per segment). Vectors: `[x,y,z]` or `[[x,y,z],[x,y,z]]`.

### camera
Orbits `target`. Units: an iPhone is 1.5 tall and 0.72 wide; a MacBook is 3.1 wide.
- `yaw` degrees around the vertical axis. Positive moves the camera to the device's right.
- `pitch` degrees. Positive looks down from above.
- `distance`: 4.2–5 frames one phone in 9:16; 5–6 for two phones; 7–9 for a MacBook.
- `target`: `[0, 0.12, 0]` lowers the device in frame, leaving room for a headline on top.
- `fov` 20–35 (lower = flatter telephoto look).
- `shift` `[x, y]`: lens shift in frame units. `[0.4, 0]` moves the device right, `[0, -0.15]` moves it down to leave room for a headline, without changing perspective.
- `shake` 0–1: handheld drift. 0.3–0.5 makes a move feel shot by a person.
- `move`: a ready-made camera move over the shot, on top of the tracks: `push` (dolly in), `pull` (dolly out), `orbit` / `orbit-left` (32° arc), `rise` / `descend` (crane), `drift` (slow, barely there), `dolly-zoom` (the device keeps its size while the background stretches), `reveal` (swings round from behind the device to its screen: a great first shot), `spiral` (orbit + push + rise). `amount` scales it (default 1). Moves follow the shot's `ease`.
- With a set, keep the first device low enough that its pedestal shows: `target` y around 0 to -0.1 for `plinth`, `arch` and `blocks`.

### device
| field | default | notes |
|---|---|---|
| `model` | `iphone` | `iphone`, `android`, `ipad`, `macbook` |
| `color` | `black` | `black`, `silver`, `white`, `orange`, `blue`, `titanium`, `green`, `midnight`, `pink` or hex |
| `screen` | none | png/jpg screenshot or mp4/mov recording. Taller images can scroll |
| `position` | `[0,0,0]` | world position |
| `rotation` | `[0,0,0]` | `[pitch, yaw, roll]` degrees. Yaw 180 shows the back (camera module) |
| `scale` | 1 | |
| `scroll` | 0 | 0 = top of a tall screenshot, 1 = bottom. Use keyframes to hold, scroll, hold |
| `lid` | 110 | MacBook lid angle (0 closed). Animate `[[0,0],[0.15,0],[0.7,110],[1,110]]` for an opening |
| `float` | 0 | gentle idle hover (0–1). Use 0.5–1 for floating phones |
| `brightness` | 1 | screen brightness |
| `zoom`, `zoom_at` | 1, `[0.5,0.5]` | magnify part of the screen (`zoom` is a track, `zoom_at` the point on the screen, 0..1 from the top left): push into one button or number of the UI |
| `move`, `amount` | none, 1 | a ready-made device move that lands on `position`/`rotation` at the end of the shot: `turn` (half turn from its back), `spin` (full turn), `rise` / `drop` (enters from below / above, tipping as it comes), `tilt` (tips up into place), `slide-in` (from the left, turning), `slide-out` (leaves to the right), `settle` (a small push and turn into rest). Follows the shot's `ease`; pairs well with a still camera or a slow `drift` |

### overlay (text or image)
| field | default | notes |
|---|---|---|
| `text` / `image` | — | text (use `\n` for line breaks) or a png path (logo, app icon) |
| `x`, `y` | 0.5, 0.12 | anchor in frame (0..1, y from top) |
| `size` | 76 | font px at 1080 px frame width |
| `width` | 0.84 | wrap width (text) or image width, as a fraction of the frame width |
| `weight` | 700 | 100–900 (SF Pro variable) |
| `color` | `#ffffff` | |
| `align` | `center` | `left`, `center`, `right` (anchor is that edge) |
| `font` | SF Pro | path to a .ttf/.otf |
| `tracking`, `line_height` | -0.02, 1.08 | |
| `start`, `end` | 0.15, shot end | seconds inside the shot. With `end` set it animates out |
| `anim` | `rise` | `words` (each word rises out of a blur, one after another: Apple keynote titles) · `lines` (each line slides up inside its own mask) · `blur` (the whole title sharpens into place) · `scale` · `rise` · `fade` · `pop` · `slide` · `none` |
| `stagger` | 0.08 | seconds between words (`words`), letters (`letters`, use 0.03) or lines (`lines`) |
| `layer` | `front` | `back` puts the title on the backdrop behind the devices: huge type the phone stands in front of, with parallax and depth of field. It fades in from `start` |
| `point`, `side`, `reach` | none, `right`, 170 | a **callout**: `[device, x, y]` of a point on that device's screen (0..1); the text sits on a line `reach` px to the `side`, and follows the screen's zoom |

## Art direction for Instagram

- **Format.** Reels and Stories: `story` (9:16). Feed: `post` (4:5). Keep text between y 0.08 and 0.75: Instagram covers the top ~8% and bottom ~20% with UI.
- **Length.** 6–15 s. Shots of 2–4 s. Open with the strongest visual in the first second (hook). End with a 2–3 s card: logo + URL + call to action (a shot with `"devices": []`).
- **Motion.** Always move a little: one `move` per shot (`push`, `orbit`, `drift`), `float` 0.4–1 on phones. `cine` for premium, `glide` for UI-like motion, `expo` for punchy, `spring` for playful. Alternate direction between consecutive shots so cuts feel intentional. Never cut from a still shot to a still shot.
- **Composition.** One hero device per shot, or two at different depths (z ±0.4) for parallax. A 15–30° yaw reads as 3D; 0° reads as flat. Show the back (yaw 180 → 360 spin) once at most.
- **A powerful background.** On a black `void` stage, give the shot something to stand in front of: `rings` in the brand's warm or cool accent for a launch, `aurora` with three colors from the app's palette for something lush, `beams` for drama, or the app's logo as a giant `contain` image at opacity 0.15 behind the phone. Change the background between shots (`shot.background`) so each cut feels new; keep `ground: "none"` so no floor line crosses it, and `dof` at 1–3 so it stays readable.
- **Sets and light.** Pick by mood: `plinth` + `spotlight` on a near-black set for a launch hero; `cyc` + `daylight` on a warm off-white set for an editorial, airy look; `arch` + `neon` for nightlife and entertainment; `orbs` + `sunset` on a peach set for something playful; `blocks` + `studio` for tools and SaaS. Set `background.glow` to tint the wall with the app's accent color.
- **Between shots.** `dissolve` for calm, `whip` for energy, `zoom` to push into the next idea, `flash` on a beat, `dip` before the end card. With music, set `bpm` and give shots `beats`. Change set and lighting between shots of a reel only when each shot has its own `effects`.
- **Color.** Build the palette from the app: background close to the app's dark or light base, `glow` in the brand accent at 0.12–0.25, device finish that contrasts (black device on light scenes, silver/white on dark). Dark scene + `reflection` 0.2 + `dof` 5 = premium launch look. Light warm scene + soft `shadow` 0.45 = editorial look.
- **Text.** At most 6 words per line, 1–2 lines, weight 600–750, size 80–110 for headlines, 36–44 for support lines. Use the app's language. One message per shot; a sentence can run across shots ("Your brand," → "your tickets.").
- **Showing the app.** Hero = the most recognizable screen. Feature shots = `record_url` recordings or tall captures with `scroll`. Tap a real button in `steps` to reach the screen that sells the value (checkout, ticket, result).
- **Check before rendering.** Render stills at the middle of each shot, then run `check`. It catches text overlapping the device, devices cut by the frame, screens too small to read, titles under Instagram's bars and titles without enough contrast.
- **Brand-ad polish.** `tonemap: "agx"` on every film; the brand's `lut`; one rack focus or lights-on moment; a `back` title huge behind the phone on the reveal; callouts on the one number that matters; a `zoom` into the UI detail you are selling; `sync` + `sfx` with the music; deliver a `prores` master plus `formats` and `versions` for social.
