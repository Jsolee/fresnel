// Fresnel landing: relit hero, set switcher, aperture ring, reels, language.
(() => {
  const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  let ca = false;

  // Language: English in the markup, Catalan in data-ca.
  const texts = $$("[data-ca]");
  texts.forEach((el) => { el.dataset.en = el.innerHTML; });
  const lang = $(".lang");
  const onLang = [];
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
  const hero = $(".hero");
  new IntersectionObserver(([e]) => nav.classList.toggle("solid", !e.isIntersecting), { rootMargin: "-68px 0px 0px 0px" }).observe(hero);

  // Hero: nine renders of the same shot with the key light on a 3 × 3 grid
  // (rows high to low, columns left to right). WebGL blends the four around
  // the light in linear light, so the pointer moves the key.
  const KX = [-1.2, 0, 1.2];
  const KY = [1.3, 0.55, 0.1];
  const canvas = $(".hero-canvas");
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
    let dirty = true;
    let visible = true;
    let last = 0;
    let intro = reduce ? 1 : 0;

    function size() {
      const dpr = Math.min(devicePixelRatio || 1, 2);
      canvas.width = Math.round(canvas.clientWidth * dpr);
      canvas.height = Math.round(canvas.clientHeight * dpr);
      gl.viewport(0, 0, canvas.width, canvas.height);
      // object-fit: cover, keeping the phone (67 % across the frame) in view;
      // on phones it sits left of centre so the light pad doesn't cover it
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
      const x = keyX(cur.x);
      const y = keyY(cur.y);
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
      if (intro < 1) {
        // one sweep on arrival: the key comes round from the right and settles high, then waits for you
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
    hero.addEventListener("pointermove", (e) => {
      if (e.pointerType !== "mouse" || pad.hasPointerCapture?.(e.pointerId)) return;
      const r = hero.getBoundingClientRect();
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
    new IntersectionObserver(([e]) => { visible = e.isIntersecting; dirty = true; }).observe(hero);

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
        requestAnimationFrame((t0) => { last = t0; frame(t0); hero.classList.add("live"); });
      };
      img.src = `/media/relight/${n}.jpg`;
    }
  }

  // Reveal on scroll, once.
  if (!reduce && "IntersectionObserver" in window) {
    const els = $$(".section h2, .work-head p, .strip, .light-frame, .light-text > *:not(h2), .lens-head p, .lens-frame, .step, .devices, .specs, .code");
    const io = new IntersectionObserver((es) => es.forEach((e) => {
      if (!e.isIntersecting) return;
      e.target.classList.add("in");
      io.unobserve(e.target);
    }), { rootMargin: "0px 0px -80px 0px" });
    els.forEach((el) => { el.classList.add("rv"); io.observe(el); });
  }

  // Videos play while visible; one pause control for all of them (WCAG 2.2.2).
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

  // Sets: the same phone in each set, with the scene line that made it.
  const SETS = {
    plinth: { fx: { set: "plinth", lighting: "spotlight", set_color: "#111113", haze: 0.14 }, alt: ["Phone on a pedestal under one spotlight, with haze", "Mòbil sobre un pedestal sota un sol focus, amb boira"] },
    cyc: { fx: { set: "cyc", lighting: "daylight", set_color: "#ece9e3", grade: "warm" }, alt: ["Phone in a seamless white studio in daylight", "Mòbil en un estudi blanc sense costures amb llum de dia"] },
    arch: { fx: { set: "arch", lighting: "neon", set_color: "#140f1c", grade: "punch" }, alt: ["Phone in front of an arch lit by neon rims", "Mòbil davant d’un arc il·luminat amb contrallums de neó"] },
    orbs: { fx: { set: "orbs", lighting: "sunset", set_color: "#efcfb6", prop_color: "#ff7a45" }, alt: ["Phone among spheres in low sunset light", "Mòbil entre esferes amb llum baixa de posta de sol"] },
  };
  const frameEl = $(".light-frame");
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
    const url = `/media/set_${set}.jpg`;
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
  Object.keys(SETS).forEach((k) => { if (k !== "plinth") new Image().src = `/media/set_${k}.jpg`; });
  onLang.push(describe);

  // Aperture ring: five renders from f/16 to f/1.4, crossfaded between stops.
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
    const a = `/media/aperture/${i}.jpg`;
    const b = `/media/aperture/${i + 1}.jpg`;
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
    STOPS.forEach((_, k) => { new Image().src = `/media/aperture/${k}.jpg`; });
    o.disconnect();
  }, { rootMargin: "400px" }).observe(ring);
  onLang.push(aperture);

  // Copy the install commands.
  const copy = $(".copy");
  copy.addEventListener("click", async () => {
    const code = $(".code code");
    try {
      await navigator.clipboard.writeText(code.textContent);
      copy.innerHTML = ca ? copy.dataset.caAlt : copy.dataset.enAlt;
      setTimeout(() => { copy.innerHTML = ca ? copy.dataset.ca : copy.dataset.en; }, 1600);
    } catch (_) {
      getSelection().selectAllChildren(code);
    }
  });

  let saved = null;
  try { saved = localStorage.getItem("fresnel-lang"); } catch (_) {}
  setLang(saved ? saved === "ca" : navigator.language.startsWith("ca"));
})();
