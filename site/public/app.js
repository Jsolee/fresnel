// Fresnel landing: the turning hero, the film's edit list, moves, relight, sets, aperture, capture clock, language.
(() => {
  const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const smooth = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
  const onLang = [];
  let ca = false;

  // On Windows the calls to install speak to Windows.
  const win = /win/i.test(navigator.userAgentData?.platform || navigator.platform || "");
  if (win) $$("[data-win]").forEach((el) => { el.innerHTML = el.dataset.win; el.dataset.ca = el.dataset.caWin; });

  // Language: English in the markup, Catalan in data-ca.
  const texts = $$("[data-ca]");
  texts.forEach((el) => { el.dataset.en = el.innerHTML; });
  const lang = $(".lang");
  function setLang(next) {
    ca = next;
    document.documentElement.lang = ca ? "ca" : "en";
    texts.forEach((el) => {
      const alt = el.getAttribute("aria-pressed") === "true" && el.dataset.enAlt;
      el.innerHTML = alt ? (ca ? el.dataset.caAlt : el.dataset.enAlt) : (ca ? el.dataset.ca : el.dataset.en);
    });
    lang.textContent = ca ? "EN" : "CA";
    lang.setAttribute("aria-label", ca ? "English" : "Català");
    try { localStorage.setItem("fresnel-lang", ca ? "ca" : "en"); } catch (_) {}
    onLang.forEach((f) => f());
  }
  lang.addEventListener("click", () => setLang(!ca));

  // Nav turns solid once the hero has scrolled away.
  const nav = $("#nav");
  const turn = $(".turn");
  // (also over the end of the hero, where the phone's screen fills the view)
  let heroGone = false, overScreen = false;
  const navState = () => nav.classList.toggle("solid", heroGone || overScreen);
  new IntersectionObserver(([e]) => { heroGone = !e.isIntersecting; navState(); }, { rootMargin: "-68px 0px 0px 0px" }).observe(turn);

  // ---------------------------------------------------------------- hero
  // 180 frames of one shot (Fresnel, 3000 × 1250, cropped to the middle 68 %), rendered with even motion per frame:
  // the phone turns from its back, holds under a glint, then the camera pushes into the screen.
  // The scroll pulls a spring, so the phone carries momentum and comes to rest like an object with weight.
  // Between frames it crossfades; once the page rests it glides onto a whole frame, so it never rests on a double image.
  {
    const N = 180, HOLD = 90;
    const K = 8; // spring stiffness in rad/s, critically damped: about a quarter second of lag, no overshoot
    const FW = 3000, FH = 1250, CX0 = 480; // full frame and the crop's left edge, in image pixels
    const canvas = $(".turn-canvas");
    const ctx = canvas.getContext("2d");
    const copy = $(".turn-copy");
    const meter = $(".meter-n");
    const hud = $$(".hud li");
    const svg = $(".hud-lines");
    const frames = new Array(N);
    let shown = 0, vel = 0, last = 0, running = false, idle = true, idleTimer = 0;

    const progress = () => {
      if (reduce) return 0;
      const r = turn.getBoundingClientRect();
      return clamp(-r.top / Math.max(turn.offsetHeight - innerHeight, 1), 0, 1);
    };
    // the loaded frames on either side of f, and how far f sits between them (smooth even while frames stream in)
    function pair(f) {
      let a = Math.floor(f), b = Math.ceil(f);
      while (a > 0 && !frames[a]) a--;
      while (b < N - 1 && !frames[b]) b++;
      if (!frames[a]) a = b;
      if (!frames[b]) b = a;
      return frames[a] ? [a, b, b > a ? (f - a) / (b - a) : 0] : null;
    }

    // where the full frame sits on the canvas: scale and centre
    function place(p, W, H) {
      if (W >= H) {
        const s = Math.max(W / FW, H / FH);
        const fx = 0.72 + (0.5 - 0.72) * smooth(0.05, 0.42, p); // the phone glides from the right to the centre
        return { s, cx: clamp(W * fx, W - FW * s / 2, FW * s / 2), cy: H / 2 };
      }
      const s = (H / FH) * (0.66 + 0.22 * smooth(0.7, 1, p));
      const lift = smooth(0.04, 0.22, p);
      return { s, cx: W / 2, cy: (FH * s / 2) * (1 - lift) + (H / 2) * lift };
    }

    function draw(p) {
      const dpr = Math.min(devicePixelRatio || 1, 2);
      const W = canvas.width, H = canvas.height;
      const f = reduce ? HOLD : p * (N - 1);
      const q = pair(f);
      if (!q) return;
      const [a, b, mix] = q;
      const { s, cx, cy } = place(p, W, H);
      const x = cx - FW * s / 2 + CX0 * s, y = cy - FH * s / 2;
      ctx.globalAlpha = 1;
      ctx.fillStyle = "#0b0a08";
      ctx.fillRect(0, 0, W, H);
      ctx.drawImage(frames[a], x, y, frames[a].naturalWidth * s, FH * s);
      if (mix > 0.004) {
        ctx.globalAlpha = mix;
        ctx.drawImage(frames[b], x, y, frames[b].naturalWidth * s, FH * s);
        ctx.globalAlpha = 1;
      }
      meter.textContent = String(Math.round(f)).padStart(3, "0");
      if (overScreen !== p > 0.8) { overScreen = p > 0.8; navState(); }

      const fade = smooth(0.03, 0.15, p);
      copy.style.opacity = String(1 - fade);
      copy.style.transform = `translateY(${-48 * fade}px)`;
      copy.style.visibility = fade > 0.99 ? "hidden" : "";

      // HUD: labels anchored to the phone with lines, while it holds
      const wide = W / dpr >= 760 && !reduce;
      let lines = "";
      hud.forEach((li, k) => {
        const o = wide ? smooth(0.42 + k * 0.025, 0.47 + k * 0.025, p) * (1 - smooth(0.58, 0.63, p)) : 0;
        li.style.opacity = o.toFixed(3);
        if (o <= 0) return;
        const [ax, ay] = li.dataset.a.split(",").map(Number);
        const px = (cx + (ax - 0.5) * FW * s) / dpr, py = (cy + (ay - 0.5) * FH * s) / dpr;
        const left = li.dataset.side === "left";
        const lx = px + (left ? -1 : 1) * (W / dpr > 1200 ? 150 : 96);
        const ly = py + Number(li.dataset.dy || 0);
        const w = li.offsetWidth, h = li.offsetHeight;
        li.style.transform = `translate(${(left ? lx - w - 10 : lx + 10).toFixed(1)}px, ${(ly - h / 2).toFixed(1)}px)`;
        lines += `<line x1="${px.toFixed(1)}" y1="${py.toFixed(1)}" x2="${lx.toFixed(1)}" y2="${ly.toFixed(1)}" opacity="${o.toFixed(3)}"/><circle cx="${px.toFixed(1)}" cy="${py.toFixed(1)}" r="3" opacity="${o.toFixed(3)}"/>`;
      });
      svg.innerHTML = lines;
    }

    // the scroll position pulls the shown frame through a spring: wheel ticks and flicks become one continuous motion
    function step(t) {
      const dt = Math.min(0.034, (t - (last || t)) / 1000);
      last = t;
      let target = progress();
      if (idle) target = Math.round(target * (N - 1)) / (N - 1);
      if (reduce) { shown = target; vel = 0; }
      else { vel += (K * K * (target - shown) - 2 * K * vel) * dt; shown += vel * dt; }
      const done = Math.abs(target - shown) < 0.00005 && Math.abs(vel) < 0.0005;
      if (done) { shown = target; vel = 0; }
      draw(shown);
      if (done) { running = false; last = 0; } else requestAnimationFrame(step);
    }
    const kick = () => { if (running) return; running = true; requestAnimationFrame(step); };
    addEventListener("scroll", () => {
      idle = false;
      clearTimeout(idleTimer);
      idleTimer = setTimeout(() => { idle = true; kick(); }, 140);
      kick();
    }, { passive: true });
    const size = () => {
      const dpr = Math.min(devicePixelRatio || 1, 2);
      canvas.width = Math.round(canvas.clientWidth * dpr);
      canvas.height = Math.round(canvas.clientHeight * dpr);
    };
    new ResizeObserver(() => { size(); draw(shown); }).observe(canvas);

    // first frame, the hold, then every fourth, every second, the rest: coarse scrubbing works early and sharpens
    const all = Array.from({ length: N }, (_, k) => k);
    const order = [...new Set([0, HOLD, ...all.filter((k) => k % 4 === 0), ...all.filter((k) => k % 2 === 0), ...all])];
    let next = 0;
    const load = () => {
      if (next >= order.length) return;
      const k = order[next++];
      const img = new Image();
      img.decoding = "async";
      img.onload = () => {
        frames[k] = img;
        if (!turn.classList.contains("live") && (k === 0 || reduce)) turn.classList.add("live");
        draw(shown);
        load();
      };
      img.onerror = load;
      img.src = `/media/turn/${String(k).padStart(3, "0")}.jpg?v=8`;
    };
    shown = Math.round(progress() * (N - 1)) / (N - 1);
    for (let k = 0; k < 6; k++) load();
  }

  // ---------------------------------------------------------------- relight
  // Nine renders of the same shot with the key on a 3 × 3 grid (rows high to low, columns left to right).
  // WebGL blends the four around the light in linear light, so the pointer moves the key.
  {
    const KX = [-1.2, 0, 1.2];
    const KY = [1.3, 0.55, 0.1];
    const stage = $(".relight");
    const canvas = $(".relight-canvas");
    const pad = $(".pad");
    const dot = $(".pad-dot");
    const rx = $(".rx");
    const ry = $(".ry");
    const cur = { x: 1, y: 0.4 };
    const tgt = { x: 1, y: 0.4 };
    const fmt = (v) => (v < 0 ? "−" : "") + Math.abs(v).toFixed(2);
    const keyX = (c) => KX[0] + (KX[2] - KX[0]) * c / 2;
    const keyY = (r) => (r <= 1 ? KY[0] + (KY[1] - KY[0]) * r : KY[1] + (KY[2] - KY[1]) * (r - 1));
    const gl = canvas.getContext("webgl", { alpha: false, antialias: false, depth: false, preserveDrawingBuffer: true });
    if (gl) {
      const sh = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); return s; };
      const prog = gl.createProgram();
      gl.attachShader(prog, sh(gl.VERTEX_SHADER, "attribute vec2 p;varying vec2 uv;void main(){uv=p*.5+.5;gl_Position=vec4(p,0.,1.);}"));
      gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, `precision mediump float;
        varying vec2 uv; uniform sampler2D t0,t1,t2,t3; uniform vec2 w; uniform vec4 crop;
        vec3 lin(sampler2D t, vec2 s){ vec3 c = texture2D(t, s).rgb; return c * c; }
        void main(){
          vec2 s = crop.xy + vec2(uv.x, 1. - uv.y) * crop.zw;
          vec3 c = mix(mix(lin(t0, s), lin(t1, s), w.x), mix(lin(t2, s), lin(t3, s), w.x), w.y);
          gl_FragColor = vec4(sqrt(c), 1.);
        }`));
      gl.linkProgram(prog);
      gl.useProgram(prog);
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
      ["t0", "t1", "t2", "t3"].forEach((n, i) => gl.uniform1i(gl.getUniformLocation(prog, n), i));
      const uW = gl.getUniformLocation(prog, "w");
      const uCrop = gl.getUniformLocation(prog, "crop");
      const tex = [];
      let dirty = true, visible = false, last = 0, started = false;
      let intro = reduce ? 1 : 0;

      function size() {
        const dpr = Math.min(devicePixelRatio || 1, 2);
        canvas.width = Math.round(canvas.clientWidth * dpr);
        canvas.height = Math.round(canvas.clientHeight * dpr);
        gl.viewport(0, 0, canvas.width, canvas.height);
        // object-fit: cover, keeping the phone (67 % across the frame) in view
        const a = canvas.width / canvas.height / 1.6;
        const fx = innerWidth <= 760 ? 0.72 : 0.67;
        if (a < 1) gl.uniform4f(uCrop, clamp(fx - a / 2, 0, 1 - a), 0, a, 1);
        else gl.uniform4f(uCrop, 0, (1 - 1 / a) / 2, 1, 1 / a);
        dirty = true;
      }
      function draw() {
        const i = Math.min(Math.floor(cur.x), 1);
        const j = Math.min(Math.floor(cur.y), 1);
        const k = j * 3 + i;
        [k, k + 1, k + 3, k + 4].forEach((n, u) => { gl.activeTexture(gl.TEXTURE0 + u); gl.bindTexture(gl.TEXTURE_2D, tex[n]); });
        gl.uniform2f(uW, cur.x - i, cur.y - j);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        const x = keyX(cur.x), y = keyY(cur.y);
        rx.textContent = fmt(x);
        ry.textContent = fmt(y);
        dot.style.left = `${cur.x * 50}%`;
        dot.style.top = `${cur.y * 50}%`;
        pad.setAttribute("aria-valuenow", x.toFixed(2));
        pad.setAttribute("aria-valuetext", `x ${x.toFixed(2)}, y ${y.toFixed(2)}`);
      }
      function frame(t) {
        const dt = Math.min(0.05, (t - (last || t)) / 1000);
        last = t;
        if (intro < 1 && visible) {
          // one sweep when the stage comes into view: the key comes round from the right and settles high
          intro = Math.min(1, intro + dt / 3.4);
          const e = 1 - Math.pow(1 - intro, 3);
          tgt.x = 2 - 1.45 * e + 0.35 * Math.sin(e * Math.PI);
          tgt.y = 1.5 - 1.1 * e;
        }
        const k = reduce ? 1 : 1 - Math.exp(-dt * 7);
        cur.x += (tgt.x - cur.x) * k;
        cur.y += (tgt.y - cur.y) * k;
        if (Math.abs(tgt.x - cur.x) + Math.abs(tgt.y - cur.y) > 0.0005) dirty = true;
        if (dirty && visible) { draw(); dirty = false; }
        requestAnimationFrame(frame);
      }
      const setTarget = (x, y) => { tgt.x = clamp(x, 0, 2); tgt.y = clamp(y, 0, 2); intro = 1; dirty = true; };
      stage.addEventListener("pointermove", (e) => {
        if (e.pointerType !== "mouse" || pad.hasPointerCapture?.(e.pointerId)) return;
        const r = stage.getBoundingClientRect();
        setTarget((e.clientX - r.left) / r.width * 2, (e.clientY - r.top) / r.height * 2);
      });
      const fromPad = (e) => { const r = pad.getBoundingClientRect(); setTarget((e.clientX - r.left) / r.width * 2, (e.clientY - r.top) / r.height * 2); };
      pad.addEventListener("pointerdown", (e) => { pad.setPointerCapture(e.pointerId); fromPad(e); });
      pad.addEventListener("pointermove", (e) => { if (pad.hasPointerCapture(e.pointerId)) fromPad(e); });
      pad.addEventListener("keydown", (e) => {
        const s = e.shiftKey ? 0.5 : 0.1;
        const d = { ArrowLeft: [-s, 0], ArrowRight: [s, 0], ArrowUp: [0, -s], ArrowDown: [0, s], Home: [-2, 0], End: [2, 0] }[e.key];
        if (!d) return;
        e.preventDefault();
        setTarget(tgt.x + d[0], tgt.y + d[1]);
      });
      // load the nine renders when the stage gets close, start when it is in view
      const start = () => {
        if (started) return;
        started = true;
        let loaded = 0;
        for (let n = 0; n < 9; n++) {
          const img = new Image();
          img.decoding = "async";
          img.onload = () => {
            const t = gl.createTexture();
            gl.bindTexture(gl.TEXTURE_2D, t);
            gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, img);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
            tex[n] = t;
            if (++loaded < 9) return;
            new ResizeObserver(size).observe(canvas);
            size();
            if (reduce) { cur.x = tgt.x = 0.55; cur.y = tgt.y = 0.4; }
            requestAnimationFrame((t0) => { last = t0; frame(t0); stage.classList.add("live"); });
          };
          img.src = `/media/relight/${n}.jpg?v=6`;
        }
      };
      new IntersectionObserver(([e]) => { if (e.isIntersecting) start(); }, { rootMargin: "600px 0px" }).observe(stage);
      new IntersectionObserver(([e]) => { visible = e.isIntersecting; dirty = true; }).observe(stage);
    }
  }

  // Reveal on scroll, once.
  if (!reduce && "IntersectionObserver" in window) {
    const els = $$(".section h2, .film-text > *, .film-player, .moves-head > *, .strip, .relight-copy, .set-frame, .sets-text > *, .lens-head p, .lens-frame, .capture-media, .capture-text > *, .editor-head p, .editor-shot, .specs, .qa, .install-os");
    const io = new IntersectionObserver((es) => es.forEach((e) => {
      if (!e.isIntersecting) return;
      e.target.classList.add("in");
      io.unobserve(e.target);
    }), { rootMargin: "0px 0px -80px 0px" });
    els.forEach((el) => { el.classList.add("rv"); io.observe(el); });
  }

  // Videos play while visible; every pause control pauses all of them (WCAG 2.2.2).
  {
    const videos = $$("video");
    const pauses = $$(".pause");
    const seen = new Set();
    let paused = reduce;
    const sync = () => videos.forEach((v) => (!paused && seen.has(v) ? v.play().catch(() => {}) : v.pause()));
    const vio = new IntersectionObserver((es) => {
      es.forEach((e) => (e.isIntersecting ? seen.add(e.target) : seen.delete(e.target)));
      sync();
    }, { rootMargin: "0px 0px -10% 0px" });
    videos.forEach((v) => vio.observe(v));
    const label = () => pauses.forEach((b) => {
      b.setAttribute("aria-pressed", String(paused));
      b.innerHTML = paused ? (ca ? b.dataset.caAlt : b.dataset.enAlt) : (ca ? b.dataset.ca : b.dataset.en);
    });
    pauses.forEach((b) => b.addEventListener("click", () => { paused = !paused; label(); sync(); }));
    onLang.push(label);

    // the edit list follows the film
    const film = $(".film-video");
    const rows = $$(".edl li");
    const cues = rows.map((r) => Number(r.dataset.t));
    film.addEventListener("timeupdate", () => {
      const t = film.currentTime;
      let k = 0;
      cues.forEach((c, i) => { if (t >= c) k = i; });
      rows.forEach((r, i) => r.classList.toggle("on", i === k));
    });
    rows[0].classList.add("on");
  }

  // Capture: one tick per frame, at 60 fps.
  {
    const box = $(".ticks");
    for (let i = 0; i < 60; i++) box.appendChild(document.createElement("i"));
    const ticks = $$("i", box);
    let on = false, prev = -1;
    const loop = (t) => {
      if (!on) return;
      const k = Math.floor(t / (1000 / 60)) % 60;
      if (k !== prev) {
        ticks[prev]?.classList.remove("on");
        ticks[k].classList.add("on");
        prev = k;
      }
      requestAnimationFrame(loop);
    };
    if (!reduce) new IntersectionObserver(([e]) => { const was = on; on = e.isIntersecting; if (on && !was) requestAnimationFrame(loop); }).observe(box);
  }

  // Sets: the same phone in each set, with the scene line that made it.
  {
    const SETS = {
      plinth: { fx: { set: "plinth", lighting: "spotlight", set_color: "#111113", haze: 0.14 }, alt: ["Phone on a pedestal under one spotlight, with haze", "Mòbil sobre un pedestal sota un sol focus, amb boira"] },
      cyc: { fx: { set: "cyc", lighting: "daylight", set_color: "#ece9e3", grade: "warm" }, alt: ["Phone in a seamless white studio in daylight", "Mòbil en un estudi blanc sense costures amb llum de dia"] },
      arch: { fx: { set: "arch", lighting: "neon", set_color: "#140f1c", grade: "punch" }, alt: ["Phone in front of an arch lit by neon rims", "Mòbil davant d’un arc il·luminat amb contrallums de neó"] },
      orbs: { fx: { set: "orbs", lighting: "sunset", set_color: "#efcfb6", prop_color: "#ff7a45" }, alt: ["Phone among spheres in low sunset light", "Mòbil entre esferes amb llum baixa de posta de sol"] },
    };
    const frameEl = $(".set-frame");
    let front = $(".set-image");
    let back = front.cloneNode();
    back.style.opacity = "0";
    frameEl.append(back);
    const json = $(".set-json");
    const radios = $$(".sets [role=radio]");
    let set = "plinth";
    const describe = () => {
      front.alt = SETS[set].alt[ca ? 1 : 0];
      json.textContent = `"effects": ${JSON.stringify(SETS[set].fx, null, 2)}`;
    };
    async function pick(b, focus) {
      if (b.dataset.set === set) return;
      set = b.dataset.set;
      radios.forEach((r) => { r.setAttribute("aria-checked", String(r === b)); r.tabIndex = r === b ? 0 : -1; });
      if (focus) b.focus();
      const url = `/media/set_${set}.jpg?v=6`;
      back.src = url;
      try { await back.decode(); } catch (_) {}
      if (back.getAttribute("src") !== url) return;
      back.style.zIndex = "1";
      front.style.zIndex = "0";
      back.style.opacity = "1";
      back.alt = front.alt;
      front.alt = "";
      [front, back] = [back, front];
      setTimeout(() => { if (front.getAttribute("src") === url) back.style.opacity = "0"; }, 520);
      describe();
    }
    radios.forEach((b, i) => {
      b.addEventListener("click", () => pick(b));
      b.addEventListener("keydown", (e) => {
        const d = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
        if (!d) return;
        e.preventDefault();
        pick(radios[(i + d + radios.length) % radios.length], true);
      });
    });
    new IntersectionObserver(([e], o) => {
      if (!e.isIntersecting) return;
      Object.keys(SETS).forEach((k) => { if (k !== "plinth") new Image().src = `/media/set_${k}.jpg?v=6`; });
      o.disconnect();
    }, { rootMargin: "400px" }).observe(frameEl);
    onLang.push(describe);
  }

  // Aperture ring: five renders from f/16 to f/1.4, crossfaded between stops.
  {
    const STOPS = ["f/16", "f/8", "f/4", "f/2.8", "f/1.4"];
    const ring = $("#aperture");
    const apA = $(".ap-a");
    const apB = $(".ap-b");
    const marks = $$(".ring-marks li");
    const apAlt = [["Two phones on a dark set, both in focus", "the front one sharp, the back one soft", "the back one falling out of focus", "the back one well out of focus", "the back one a soft shape"], ["Dos mòbils en un plató fosc, tots dos enfocats", "el del davant nítid, el del fons suau", "el del fons desenfocant-se", "el del fons ben desenfocat", "el del fons només una forma suau"]];
    function aperture() {
      const v = Number(ring.value);
      const i = Math.min(Math.floor(v), 3);
      const f = v - i;
      const a = `/media/aperture/${i}.jpg?v=6`;
      const b = `/media/aperture/${i + 1}.jpg?v=6`;
      if (apA.getAttribute("src") !== a) apA.src = a;
      if (apB.getAttribute("src") !== b) apB.src = b;
      apB.style.opacity = f.toFixed(3);
      const n = Math.round(v);
      marks.forEach((m, k) => m.classList.toggle("on", k === n));
      ring.setAttribute("aria-valuetext", STOPS[n]);
      const alt = apAlt[ca ? 1 : 0];
      apA.alt = n === 0 ? alt[0] : `${alt[0].split(",")[0]}, ${alt[n]}`;
    }
    ring.addEventListener("input", aperture);
    new IntersectionObserver(([e], o) => {
      if (!e.isIntersecting) return;
      STOPS.forEach((_, k) => { new Image().src = `/media/aperture/${k}.jpg?v=6`; });
      o.disconnect();
    }, { rootMargin: "400px" }).observe(ring);
    onLang.push(aperture);
  }

  // Install: macOS or Windows, opened on the visitor's own system.
  {
    const tabs = $$(".os-tabs [role=tab]");
    const show = (t) => tabs.forEach((b) => {
      const on = b === t;
      b.setAttribute("aria-selected", String(on));
      b.tabIndex = on ? 0 : -1;
      $("#" + b.getAttribute("aria-controls")).hidden = !on;
    });
    tabs.forEach((b, i) => {
      b.addEventListener("click", () => show(b));
      b.addEventListener("keydown", (e) => {
        const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
        if (!d) return;
        const n = tabs[(i + d + tabs.length) % tabs.length];
        show(n);
        n.focus();
      });
    });
    if (win) show(tabs[1]);
  }

  // Copy the install commands.
  $$(".copy").forEach((copy) => {
    copy.addEventListener("click", async () => {
      const code = $("code", copy.closest(".code"));
      try {
        await navigator.clipboard.writeText(code.textContent);
        copy.innerHTML = ca ? copy.dataset.caAlt : copy.dataset.enAlt;
        setTimeout(() => { copy.innerHTML = ca ? copy.dataset.ca : copy.dataset.en; }, 1600);
      } catch (_) {
        getSelection().selectAllChildren(code);
      }
    });
  });

  // Footer: the wordmark is engraved stroke by stroke as it comes into view, once.
  if (!reduce && "IntersectionObserver" in window) {
    const mark = $(".footer-mark");
    $$("path", mark).forEach((p, i) => { p.setAttribute("pathLength", "1"); p.style.transitionDelay = `${i * 45}ms`; });
    mark.classList.add("engrave");
    new IntersectionObserver(([e], o) => { if (!e.isIntersecting) return; mark.classList.add("in"); o.disconnect(); }, { rootMargin: "0px 0px -15% 0px" }).observe(mark);
  }

  let saved = null;
  try { saved = localStorage.getItem("fresnel-lang"); } catch (_) {}
  setLang(saved ? saved === "ca" : navigator.language.startsWith("ca"));
})();
