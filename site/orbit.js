// A fixed seed keeps the print and browser versions of the orbital field alike.
const canvas = document.querySelector(".orbit canvas");
const ctx = canvas.getContext("2d");
const turn = 2 * Math.PI;

function paint() {
  const scale = Math.min(devicePixelRatio, 2);
  const width = Math.round(canvas.clientWidth * scale);
  const height = Math.round(canvas.clientHeight * scale);
  if (!width || !height || (canvas.width === width && canvas.height === height)) return;
  canvas.width = width;
  canvas.height = height;
  ctx.setTransform(width / 1000, 0, 0, height / 800, width / 2, height / 2);
  ctx.globalCompositeOperation = "lighter";
  let seed = 20;
  function random() {
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0;
    return seed / 4294967296;
  }

  function point(x, y, radius, color) {
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.arc(x, y, radius, 0, turn);
    ctx.fill();
  }

  function beacon(x, y, size) {
    const halo = ctx.createRadialGradient(x, y, 0, x, y, size * 6);
    halo.addColorStop(0, "#e9baff");
    halo.addColorStop(0.18, "#aa4affaa");
    halo.addColorStop(1, "#7020ff00");
    point(x, y, size * 6, halo);
    point(x, y, size * 0.65, "#f9efff");
  }

  for (let i = 0; i < 1150; ++i) {
    point(random() * 1000 - 500, random() * 800 - 400, random() ** 3 + 0.25, "#c6b1ff80");
  }

  ctx.rotate(-0.49);
  for (const [rx, ry, angle] of [[426, 258, 3.75], [289, 221, 5.59], [385, 184, 0.78]]) {
    ctx.beginPath();
    ctx.ellipse(0, 0, rx, ry, 0, 0, turn);
    ctx.strokeStyle = "#b985ff54";
    ctx.lineWidth = 0.85;
    ctx.stroke();
    beacon(rx * Math.cos(angle), ry * Math.sin(angle), 4.5);
  }

  // Adjacent orbits bunch into bright filaments and spread into a fine mesh.
  function path(t, depth) {
    const radius = 333 + 58 * depth + 20 * Math.sin(3 * t + depth * 2);
    const wave = 45 * Math.sin(2 * t + depth * 2.3) + 16 * Math.cos(4 * t - depth);
    return [radius * Math.cos(t), (226 + 20 * depth) * Math.sin(t) + wave];
  }

  for (let ring = 0; ring < 66; ++ring) {
    const depth = ring / 32.5 - 1;
    ctx.beginPath();
    for (let step = 0; step <= 320; ++step) {
      ctx.lineTo(...path(turn * step / 320, depth));
    }
    ctx.strokeStyle = ring % 5 ? "#8732ff29" : "#e598ff50";
    ctx.lineWidth = 0.85;
    ctx.stroke();
    for (let i = 0; i < 135; ++i) {
      const [x, y] = path(random() * turn, depth);
      const jitter = 85 * random() ** 4;
      const r = random() ** 3;
      point(x + jitter * (random() - 0.5), y + jitter * (random() - 0.5),
        0.28 + 1.15 * r, r > 0.85 ? "#ecacffcc" : "#9b57ff8a");
    }
  }
  for (const angle of [0.05, 1.82, 3.24, 4.63]) {
    beacon(...path(angle, 0.18), 5.5);
  }
}

if (ctx) {
  paint();
  new ResizeObserver(paint).observe(canvas);
}
