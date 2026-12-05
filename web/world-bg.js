(function () {
  const canvas = document.getElementById("world");
  const ctx = canvas.getContext("2d", { alpha: false });
  const reduce = window.matchMedia("(prefers-reduced-motion: reduce)");
  const FRAME_MS = 83;
  const SCROLL_MS = 50;
  let world = null;
  let last = 0;
  let frac = 0;
  let drawnCam = -1;
  let scrolled = false;
  let running = false;

  function readFrac() {
    const maxScroll = Math.max(1, document.documentElement.scrollHeight - window.innerHeight);
    frac = Math.max(0, Math.min(1, window.scrollY / maxScroll));
  }

  function camOf() {
    return Math.round(frac * Math.max(0, world.worldH - world.viewH));
  }

  function resize() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.ceil(window.innerWidth * dpr);
    const h = Math.ceil(window.innerHeight * dpr);
    if (!w || !h) return;
    const scale = Math.max(3, Math.round(h / 210));
    canvas.width = Math.ceil(w / scale);
    canvas.height = Math.ceil(h / scale);
    world = MakoWorld.build(canvas.width, canvas.height, 17);
    readFrac();
    render(performance.now());
  }

  function render(now) {
    MakoWorld.draw(ctx, world, reduce.matches ? 2.4 : now / 1000, frac);
    drawnCam = camOf();
    last = now;
  }

  function loop(now) {
    if (!running) return;
    if (world) {
      const age = now - last;
      if (scrolled) {
        if (age >= SCROLL_MS) {
          scrolled = false;
          readFrac();
          if (camOf() !== drawnCam) render(now);
        }
      } else if (!reduce.matches && age >= FRAME_MS) {
        render(now);
      }
    }
    requestAnimationFrame(loop);
  }

  function start() {
    if (running) return;
    running = true;
    requestAnimationFrame(loop);
  }

  document.addEventListener("visibilitychange", function () {
    if (document.hidden) running = false;
    else start();
  });
  window.addEventListener("scroll", function () { scrolled = true; }, { passive: true });
  let resizeTimer = 0;
  window.addEventListener("resize", function () {
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(resize, 120);
  });
  resize();
  start();
})();
