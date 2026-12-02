//! Headless Chrome over the DevTools protocol (--remote-debugging-pipe): real-time page
//! loading, scripted interaction (scroll, tap, type) and screenshots / screen recordings.

use crate::media::{self, Encoder, R};
use crate::scene;
use base64::Engine;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const CHROME: &str = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const IPHONE_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";
const IPAD_UA: &str = "Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";

struct Cdp {
    child: Child,
    tx: std::io::PipeWriter,
    rx: Receiver<Value>,
    id: u64,
    session: Option<String>,
    events: VecDeque<Value>,
}

impl Cdp {
    fn launch(dpr: u32) -> R<Self> {
        let (to_r, to_w) = std::io::pipe().map_err(|e| e.to_string())?;
        let (from_r, from_w) = std::io::pipe().map_err(|e| e.to_string())?;
        let (a, b) = (to_r.as_raw_fd(), from_w.as_raw_fd());
        let profile = scene::workdir(".chrome-profile");
        let mut cmd = Command::new(CHROME);
        cmd.args(["--headless=new", "--remote-debugging-pipe", "--hide-scrollbars", "--no-first-run", "--no-default-browser-check", "--mute-audio"])
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg(format!("--force-device-scale-factor={dpr}"))
            .arg("about:blank")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // Chrome reads commands on fd 3 and writes replies on fd 4.
        unsafe {
            cmd.pre_exec(move || {
                let (a2, b2) = (libc::fcntl(a, libc::F_DUPFD, 10), libc::fcntl(b, libc::F_DUPFD, 10));
                if a2 < 0 || b2 < 0 || libc::dup2(a2, 3) < 0 || libc::dup2(b2, 4) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = cmd.spawn().map_err(|e| format!("Google Chrome is required ({e})"))?;
        drop((to_r, from_w));
        let (stx, rx) = channel();
        std::thread::spawn(move || {
            let mut rd = BufReader::new(from_r);
            let mut buf = vec![];
            while rd.read_until(0, &mut buf).map(|n| n > 0).unwrap_or(false) {
                buf.pop();
                if let Ok(v) = serde_json::from_slice(&buf) {
                    if stx.send(v).is_err() {
                        break;
                    }
                }
                buf.clear();
            }
        });
        Ok(Self { child, tx: to_w, rx, id: 0, session: None, events: VecDeque::new() })
    }

    fn call(&mut self, method: &str, params: Value) -> R<Value> {
        self.id += 1;
        let mut msg = json!({ "id": self.id, "method": method, "params": params });
        if let Some(s) = &self.session {
            msg["sessionId"] = json!(s);
        }
        let mut bytes = serde_json::to_vec(&msg).map_err(|e| e.to_string())?;
        bytes.push(0);
        self.tx.write_all(&bytes).map_err(|e| format!("chrome: {e}"))?;
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let v = self.rx.recv_timeout(deadline.saturating_duration_since(Instant::now())).map_err(|_| format!("chrome timed out on {method}"))?;
            if v["id"].as_u64() == Some(self.id) {
                if let Some(e) = v.get("error") {
                    return Err(format!("{method}: {}", e["message"]));
                }
                return Ok(v["result"].clone());
            }
            self.events.push_back(v);
        }
    }

    fn next_event(&mut self, timeout: Duration) -> Option<Value> {
        self.events.pop_front().or_else(|| self.rx.recv_timeout(timeout).ok())
    }

    fn wait_event(&mut self, method: &str, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while let Some(rem) = deadline.checked_duration_since(Instant::now()) {
            match self.next_event(rem) {
                Some(e) if e["method"] == method => return true,
                Some(_) => {}
                None => return false,
            }
        }
        false
    }

    /// New tab emulating the device, navigated to `url` and settled for `wait_ms`.
    fn open(url: &str, device: &str, height: Option<u32>, wait_ms: u32, _record: bool) -> R<(Self, Device)> {
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err("url must start with http:// or https://".into());
        }
        let dev = Device::of(device, height);
        let mut c = Self::launch(dev.dpr)?;
        let target = c.call("Target.createTarget", json!({ "url": "about:blank" }))?;
        let s = c.call("Target.attachToTarget", json!({ "targetId": target["targetId"], "flatten": true }))?;
        c.session = s["sessionId"].as_str().map(String::from);
        c.call("Page.enable", json!({}))?;
        c.call("Emulation.setDeviceMetricsOverride", json!({ "width": dev.w, "height": dev.h, "deviceScaleFactor": dev.dpr, "mobile": dev.ua.is_some() }))?;
        if let Some(ua) = dev.ua {
            c.call("Emulation.setUserAgentOverride", json!({ "userAgent": ua, "platform": "iPhone" }))?;
            c.call("Emulation.setTouchEmulationEnabled", json!({ "enabled": true, "maxTouchPoints": 5 }))?;
        }
        c.call("Page.navigate", json!({ "url": url }))?;
        c.wait_event("Page.loadEventFired", Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(wait_ms as u64));
        Ok((c, dev))
    }

    fn run_steps(&mut self, steps: &Value) -> R<()> {
        let js = format!("({RUNNER})({})", serde_json::to_string(steps).unwrap_or("[]".into()));
        self.call("Runtime.evaluate", json!({ "expression": js, "awaitPromise": false }))?;
        Ok(())
    }

    /// Run steps and wait until they finish.
    fn run_all(&mut self, steps: &Value) -> R<()> {
        if steps.as_array().is_none_or(|a| a.is_empty()) {
            return Ok(());
        }
        self.run_steps(steps)?;
        let deadline = Instant::now() + Duration::from_secs(60);
        while !self.steps_done() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(150));
        }
        std::thread::sleep(Duration::from_millis(400));
        Ok(())
    }

    fn steps_done(&mut self) -> bool {
        self.call("Runtime.evaluate", json!({ "expression": "window.__smDone === true", "returnByValue": true }))
            .map(|r| r["result"]["value"] == true)
            .unwrap_or(true)
    }
}

impl Drop for Cdp {
    fn drop(&mut self) {
        self.session = None;
        let _ = self.call("Browser.close", json!({}));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Clone, Copy)]
struct Device {
    w: u32,
    h: u32,
    dpr: u32,
    ua: Option<&'static str>,
    phone: bool,
}

impl Device {
    fn of(name: &str, height: Option<u32>) -> Self {
        let d = match name {
            "desktop" | "laptop" | "macbook" => Device { w: 1512, h: 982, dpr: 2, ua: None, phone: false },
            "tablet" | "ipad" => Device { w: 834, h: 1194, dpr: 2, ua: Some(IPAD_UA), phone: false },
            // 874 pt iPhone 17 Pro screen minus the 54 pt status bar we draw ourselves
            _ => Device { w: 402, h: 820, dpr: 3, ua: Some(IPHONE_UA), phone: true },
        };
        Device { h: height.unwrap_or(d.h).clamp(200, 2400), ..d }
    }
}

/// In-page step runner. Steps: {wait: ms} {scroll: px|"bottom", duration} {click: "css or visible text"} {type: "css", text} {eval: "js"}
const RUNNER: &str = r#"async (steps) => {
  window.__smDone = false;
  document.documentElement.style.scrollBehavior = 'auto';
  document.body.style.scrollBehavior = 'auto';
  const sleep = ms => new Promise(r => setTimeout(r, ms));
  const ease = t => t < .5 ? 4*t*t*t : 1 - Math.pow(-2*t + 2, 3) / 2;
  const maxY = () => document.documentElement.scrollHeight - innerHeight;
  const glide = (y, d) => new Promise(res => {
    const y0 = scrollY, t0 = performance.now();
    y = Math.max(0, Math.min(maxY(), y === 'bottom' ? maxY() : +y));
    const f = now => { const t = Math.min(1, (now - t0) / d); window.scrollTo({ top: y0 + (y - y0) * ease(t), behavior: 'instant' }); t < 1 ? requestAnimationFrame(f) : res(); };
    requestAnimationFrame(f);
  });
  const visible = e => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
  const find = s => {
    try { const e = [...document.querySelectorAll(s)].find(visible); if (e) return e; } catch (_) {}
    const t = s.toLowerCase();
    const all = [...document.querySelectorAll('a,button,[role=button],[role=radio],[role=tab],input,label,summary,li,[onclick],[tabindex],[aria-label]')].filter(visible);
    const label = e => [e.innerText, e.value, e.getAttribute('aria-label'), e.title].filter(Boolean).join(' ').trim().toLowerCase();
    return all.find(e => label(e) === t) || all.find(e => label(e).includes(t));
  };
  const tap = (x, y) => {
    const d = document.createElement('div');
    d.style.cssText = `position:fixed;left:${x-22}px;top:${y-22}px;width:44px;height:44px;border-radius:50%;background:rgba(255,255,255,.55);box-shadow:0 0 0 2px rgba(0,0,0,.15);z-index:2147483647;pointer-events:none;transition:transform .45s ease-out,opacity .45s ease-out;transform:scale(.6)`;
    document.body.appendChild(d);
    requestAnimationFrame(() => { d.style.transform = 'scale(1.25)'; d.style.opacity = '0'; });
    setTimeout(() => d.remove(), 600);
  };
  for (const st of steps) {
    try {
      if (st.wait) await sleep(st.wait);
      if (st.scroll !== undefined) await glide(st.scroll, st.duration || 1400);
      if (st.scroll_by !== undefined) await glide(scrollY + st.scroll_by, st.duration || 1000);
      if (st.click) {
        const e = find(st.click);
        if (e) {
          let r = e.getBoundingClientRect();
          if (r.top < 60 || r.bottom > innerHeight - 60) { await glide(scrollY + r.top - innerHeight / 2 + r.height / 2, 700); r = e.getBoundingClientRect(); }
          tap(r.left + r.width / 2, r.top + r.height / 2);
          await sleep(120);
          e.click();
        }
        await sleep(st.after ?? 700);
      }
      if (st.type) {
        const e = find(st.type);
        if (e) {
          e.focus();
          const proto = e.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
          const set = Object.getOwnPropertyDescriptor(proto, 'value').set;
          for (const ch of String(st.text || '')) { set.call(e, e.value + ch); e.dispatchEvent(new Event('input', { bubbles: true })); await sleep(st.delay || 75); }
          e.dispatchEvent(new Event('change', { bubbles: true }));
        }
        await sleep(st.after ?? 400);
      }
      if (st.eval) await (0, eval)(st.eval);
    } catch (err) { console.warn('fresnel step', err); }
  }
  window.__smDone = true;
}"#;

fn decode(b64: &str) -> R<image::RgbaImage> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
    Ok(image::load_from_memory(&bytes).map_err(|e| e.to_string())?.to_rgba8())
}

fn host(url: &str) -> &str {
    url.split("//").nth(1).unwrap_or(url).split('/').next().unwrap_or("page")
}

/// Screenshot a live web app after optional steps. Phone shots are iPhone 17 Pro sized (1206x2622) with a status bar.
/// `full_page` captures the whole scrollable page (for scroll animations in the mockup).
pub fn capture_url(url: &str, device: &str, steps: &Value, wait_ms: u32, full_page: bool) -> R<PathBuf> {
    let (mut c, dev) = Cdp::open(url, device, None, wait_ms, false)?;
    c.run_all(steps)?;
    let mut params = json!({ "format": "png" });
    if full_page {
        // scroll through once so lazy content and reveal-on-scroll animations render
        c.run_all(&json!([{ "scroll": "bottom", "duration": 2500 }, { "wait": 700 }, { "scroll": 0, "duration": 50 }, { "wait": 500 }]))?;
        let m = c.call("Page.getLayoutMetrics", json!({}))?;
        let h = m["cssContentSize"]["height"].as_f64().unwrap_or(dev.h as f64).min(8000.0 / dev.dpr as f64);
        params = json!({ "format": "png", "captureBeyondViewport": true, "clip": { "x": 0, "y": 0, "width": dev.w, "height": h, "scale": 1 } });
    }
    let shot = c.call("Page.captureScreenshot", params)?;
    let mut img = decode(shot["data"].as_str().unwrap_or(""))?;
    if dev.phone {
        img = media::add_strip(&img, &media::status_strip(img.width(), media::top_color(&img)));
    }
    let out = media::stamp(host(url), "png");
    img.save(&out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Record a real interaction (steps) as an mp4 screen recording at 30 fps. `setup` steps run before recording starts.
pub fn record_url(url: &str, device: &str, setup: &Value, steps: &Value, wait_ms: u32) -> R<PathBuf> {
    let (mut c, dev) = Cdp::open(url, device, None, wait_ms, true)?;
    c.run_all(setup)?;
    let (fw, fh) = (dev.w * dev.dpr, dev.h * dev.dpr);
    c.call("Page.startScreencast", json!({ "format": "jpeg", "quality": 92, "maxWidth": fw, "maxHeight": fh, "everyNthFrame": 1 }))?;
    let t0 = Instant::now();
    c.run_steps(steps)?;
    let mut frames: Vec<(f32, String)> = vec![];
    let mut ts0: Option<f64> = None;
    let mut done_at: Option<Instant> = None;
    let mut last_poll = Instant::now();
    while t0.elapsed() < Duration::from_secs(90) {
        if let Some(ev) = c.next_event(Duration::from_millis(30)) {
            if ev["method"] == "Page.screencastFrame" {
                let p = &ev["params"];
                let _ = c.call("Page.screencastFrameAck", json!({ "sessionId": p["sessionId"] }));
                let ts = p["metadata"]["timestamp"].as_f64();
                let t = match (ts, ts0) {
                    (Some(ts), Some(z)) => (ts - z) as f32,
                    (Some(ts), None) => {
                        ts0 = Some(ts - t0.elapsed().as_secs_f64());
                        t0.elapsed().as_secs_f32()
                    }
                    _ => t0.elapsed().as_secs_f32(),
                };
                frames.push((t, p["data"].as_str().unwrap_or("").to_string()));
            }
        }
        if done_at.is_none() && last_poll.elapsed() > Duration::from_millis(250) {
            last_poll = Instant::now();
            if c.steps_done() {
                done_at = Some(Instant::now());
            }
        }
        if done_at.is_some_and(|d| d.elapsed() > Duration::from_millis(600)) {
            break;
        }
    }
    let _ = c.call("Page.stopScreencast", json!({}));
    drop(c);
    let Some(first) = frames.first() else { return Err("no frames recorded".into()) };
    let first_img = decode(&first.1)?;
    let strip = dev.phone.then(|| media::status_strip(first_img.width(), media::top_color(&first_img)));
    let (w, h) = (first_img.width() & !1, (first_img.height() + strip.as_ref().map_or(0, |s| s.height())) & !1);
    let dur = frames.last().map(|f| f.0).unwrap_or(1.0).max(0.5);
    let out = media::stamp(host(url), "mp4");
    let mut enc = Encoder::new(&out, w, h, 30, None, dur)?;
    let (mut idx, mut cur): (usize, Option<image::RgbaImage>) = (0, None);
    for k in 0..(dur * 30.0) as usize {
        let t = k as f32 / 30.0;
        let mut changed = cur.is_none();
        while idx + 1 < frames.len() && frames[idx + 1].0 <= t {
            idx += 1;
            changed = true;
        }
        if changed {
            let mut img = decode(&frames[idx].1)?;
            if let Some(s) = &strip {
                img = media::add_strip(&img, s);
            }
            if img.dimensions() != (w, h) {
                img = image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle);
            }
            cur = Some(img);
        }
        enc.frame(cur.as_ref().unwrap().as_raw())?;
    }
    enc.finish()?;
    Ok(out)
}
