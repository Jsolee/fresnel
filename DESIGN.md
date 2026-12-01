# Plató design system

The study behind it, in Catalan: [brand/BRAND.md](brand/BRAND.md).

**Idea.** On a film set the crew tapes a mark on the floor where each actor stands. Plató is the set; the pink spike tape marks where your app goes. Pink always means *here*: the current shot, the playhead, the thing about to go out.

## Marks

| File | Use |
|---|---|
| `brand/logo/wordmark.svg` | Paper letters, spike accent. On dark |
| `brand/logo/wordmark-ink.svg` | Ink letters, dark spike accent. On light |
| `brand/logo/wordmark-mono.svg` | `currentColor`. Single-color print, embossing |
| `brand/logo/symbol*.svg` | A phone standing on its spike mark. Favicon, avatar |
| `brand/icon/icon.svg`, `AppIcon.icns` | macOS app icon |

The wordmark is drawn, not typeset: caps on a 100-unit cap height with a 22-unit stroke. The Ó accent is a strip of spike tape with torn ends, and it is the only colored part. Clear space: the stroke width (22 units) on every side. Minimum size: 64 px wide for the wordmark, 16 px for the symbol.

Don't: recolor the letters, move or straighten the tape, add effects, set "Plató" in a font as a logo, put the wordmark on a busy image.

## Color

All solid. No gradients, no opacity ladders.

| Token | Hex | Use |
|---|---|---|
| `cinefoil` | `#121211` | Set and app background |
| `flag` | `#1c1c1a` | Panels |
| `duvetyne` | `#2a2a27` | Controls |
| `duvetyne-hover` | `#353531` | Hovered and pressed controls |
| `grip` | `#9a9a94` | Secondary text, labels (6.6:1 on cinefoil) |
| `paper` | `#f1f1ef` | Primary text (16.6:1) |
| `cyc` | `#e6e6e3` | Light surfaces |
| `spike` | `#ff3d8b` | The one accent, on dark (5.6:1). Text on it is `cinefoil` |
| `spike-ink` | `#c2165f` | The accent on light (4.7:1 on cyc) |

Spike covers under 5 % of any surface.

## Type

| Role | Face | Notes |
|---|---|---|
| Logo | Drawn | Never typeset |
| Display | Anton (OFL) | Caps, one big move per piece: a cover, a headline |
| Text and UI | SF Pro (system) | Regular, tracking 0 |
| Figures and code | IBM Plex Mono (OFL) | Timecodes, JSON, CLI |

## Editor (egui)

Tokens live as constants at the top of `src/gui.rs`. Corner radius 6. Spacing 8 × 6, buttons 10 × 4, controls 22 px tall. Text 13 px, small 11, headings 15, mono 12. Selection and primary actions use spike with cinefoil text. The preview sits on cinefoil, panels on flag.

Words come from the set: backdrop, lights and lens, shots, camera, titles, still, render.

## Voice

1. Talk like a crew: short sentences, concrete verbs, set vocabulary. No hype words.
2. Show, don't claim: every claim comes with a rendered frame.
3. Catalan first, English for the world, never mixed in one sentence.

No em dashes in UI copy. No period at the end of headings, buttons or labels.

## Imagery

Rendered with Plató itself, on cinefoil, with the product filling the frame. No stock photos, no clapperboards, film reels or cine cameras.
