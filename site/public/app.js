// Plató landing: scroll-scrubbed hero orbit, set picker, language toggle, video pause.
(() => {
  const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;

  // Hero: 72 frames of a camera orbit rendered by Plató, scrubbed by scroll.
  const hero = document.querySelector(".hero");
  const canvas = hero.querySelector(".hero-canvas");
  const playhead = hero.querySelector(".playhead");
  const ctx = canvas.getContext("2d");
  const N = 72;
  const frames = [];
  let current = -1;
  let loaded = 0;

  const progress = () => {
    const r = hero.getBoundingClientRect();
    const span = hero.offsetHeight - innerHeight;
    return Math.min(1, Math.max(0, -r.top / Math.max(span, 1)));
  };

  const size = () => {
    const dpr = Math.min(devicePixelRatio || 1, 2);
    canvas.width = Math.round(canvas.clientWidth * dpr);
    canvas.height = Math.round(canvas.clientHeight * dpr);
    current = -1;
    draw();
  };

  function draw() {
    const p = progress();
    playhead.style.left = `${p * 100}%`;
    const i = Math.round(p * (N - 1));
    const img = frames[i];
    if (!img || !img.complete || i === current) return;
    current = i;
    const s = Math.max(canvas.width / img.naturalWidth, canvas.height / img.naturalHeight);
    const w = img.naturalWidth * s;
    const h = img.naturalHeight * s;
    // the phone sits at 71% of the frame: keep it in view when a narrow screen crops the sides
    const x = Math.min(0, Math.max(canvas.width - w, canvas.width / 2 - w * 0.71));
    ctx.drawImage(img, w > canvas.width * 1.15 ? x : (canvas.width - w) / 2, (canvas.height - h) / 2, w, h);
  }

  if (!reduce) {
    for (let i = 0; i < N; i++) {
      const img = new Image();
      img.decoding = "async";
      img.src = `/media/orbit/${String(i + 1).padStart(2, "0")}.jpg`;
      img.onload = () => {
        if (++loaded === N) {
          hero.classList.add("ready");
          size();
        }
      };
      frames.push(img);
    }
    let ticking = false;
    addEventListener("scroll", () => {
      if (ticking) return;
      ticking = true;
      requestAnimationFrame(() => { ticking = false; draw(); });
    }, { passive: true });
    addEventListener("resize", size);
  }

  // Language: English in the markup, Catalan in data-ca.
  const lang = document.querySelector(".lang");
  const texts = [...document.querySelectorAll("[data-ca]")];
  texts.forEach((el) => { el.dataset.en = el.innerHTML; });
  const setLang = (ca) => {
    document.documentElement.lang = ca ? "ca" : "en";
    texts.forEach((el) => {
      const pressed = el.getAttribute("aria-pressed") === "true" && el.dataset.caAlt;
      el.innerHTML = ca ? (pressed ? el.dataset.caAlt : el.dataset.ca) : (pressed ? el.dataset.enAlt : el.dataset.en);
    });
    lang.textContent = ca ? "EN" : "CA";
    lang.setAttribute("aria-label", ca ? "English" : "Català");
    try { localStorage.setItem("plato-lang", ca ? "ca" : "en"); } catch (_) {}
    caption();
  };
  let ca = false;
  try { ca = localStorage.getItem("plato-lang") === "ca" || (!localStorage.getItem("plato-lang") && navigator.language.startsWith("ca")); } catch (_) {}
  lang.addEventListener("click", () => { ca = !ca; setLang(ca); });

  // Set picker: the same shot in each set.
  const captions = {
    plinth: ["A pedestal under one spotlight, with haze.", "Un pedestal sota un sol focus, amb boira."],
    cyc: ["A seamless studio wall in daylight. Soft shadows, airy.", "Una paret d'estudi sense costures amb llum de dia. Ombres suaus."],
    arch: ["An arch panel lit by pink and blue neon rims.", "Un arc il·luminat amb contrallums neó rosa i blau."],
    orbs: ["Spheres around the device in low sunset light.", "Esferes al voltant del dispositiu amb llum baixa de posta de sol."],
    void: ["A flat backdrop with a shadow catcher. Any colors, any glow.", "Un fons pla amb ombra al terra. Qualsevol color, qualsevol resplendor."],
  };
  const setImg = document.querySelector(".set-image");
  const setCap = document.querySelector(".set-caption");
  const setButtons = [...document.querySelectorAll("[data-set]")];
  let set = "plinth";
  function caption() {
    setCap.textContent = captions[set][ca ? 1 : 0];
    setImg.alt = captions[set][ca ? 1 : 0];
  }
  Object.keys(captions).forEach((k) => { const i = new Image(); i.src = `/media/set_${k}.jpg`; });
  setButtons.forEach((b) => b.addEventListener("click", () => {
    set = b.dataset.set;
    setButtons.forEach((x) => x.setAttribute("aria-pressed", String(x === b)));
    setImg.src = `/media/set_${set}.jpg`;
    caption();
  }));

  // Videos play while visible, unless paused or reduced motion.
  const videos = [...document.querySelectorAll(".reel video")];
  const pause = document.querySelector(".pause");
  let paused = reduce;
  const visible = new Set();
  const sync = () => videos.forEach((v) => (!paused && visible.has(v) ? v.play().catch(() => {}) : v.pause()));
  const io = new IntersectionObserver((es) => {
    es.forEach((e) => (e.isIntersecting ? visible.add(e.target) : visible.delete(e.target)));
    sync();
  }, { rootMargin: "0px 0px -10% 0px" });
  videos.forEach((v) => io.observe(v));
  function label() {
    pause.setAttribute("aria-pressed", String(paused));
    pause.innerHTML = ca ? (paused ? pause.dataset.caAlt : pause.dataset.ca) : (paused ? pause.dataset.enAlt : pause.dataset.en);
  }
  pause.addEventListener("click", () => { paused = !paused; label(); sync(); });

  // Copy the install commands.
  const copy = document.querySelector(".copy");
  copy.addEventListener("click", async () => {
    const code = document.querySelector(".code code").textContent;
    try {
      await navigator.clipboard.writeText(code);
      copy.innerHTML = ca ? copy.dataset.caAlt : copy.dataset.enAlt;
      setTimeout(() => { copy.innerHTML = ca ? copy.dataset.ca : copy.dataset.en; }, 1600);
    } catch (_) {
      getSelection().selectAllChildren(document.querySelector(".code code"));
    }
  });

  setLang(ca);
  label();
})();
