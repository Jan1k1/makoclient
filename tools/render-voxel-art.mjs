import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const outputDir = resolve(process.argv[2] ?? join(root, "launcher", "assets", "voxel"));

const clamp = (v, lo = 0, hi = 1) => Math.max(lo, Math.min(hi, v));
const mix = (a, b, t) => a + (b - a) * t;
const smooth = (a, b, v) => {
  const t = clamp((v - a) / (b - a));
  return t * t * (3 - 2 * t);
};
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const norm = (a) => {
  const l = Math.hypot(a[0], a[1], a[2]) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};
const hex = (value) => {
  const n = parseInt(value.slice(1), 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
};
const tint = (c, k) => [c[0] * k, c[1] * k, c[2] * k];

function hash(a, b = 0, c = 0) {
  let n = Math.imul(a, 73856093) ^ Math.imul(b, 19349663) ^ Math.imul(c, 83492791);
  n = Math.imul(n ^ (n >>> 16), 0x45d9f3b);
  n = Math.imul(n ^ (n >>> 16), 0x45d9f3b);
  return ((n ^ (n >>> 16)) >>> 0) / 4294967296;
}

function noise(x, y, seed) {
  const xi = Math.floor(x);
  const yi = Math.floor(y);
  const u = x - xi;
  const v = y - yi;
  const su = u * u * (3 - 2 * u);
  const sv = v * v * (3 - 2 * v);
  const a = hash(xi, yi, seed);
  const b = hash(xi + 1, yi, seed);
  const c = hash(xi, yi + 1, seed);
  const d = hash(xi + 1, yi + 1, seed);
  return mix(mix(a, b, su), mix(c, d, su), sv);
}

function fbm(x, y, seed, octaves = 5) {
  let sum = 0;
  let amp = 0.5;
  for (let i = 0; i < octaves; i++) {
    sum += amp * noise(x, y, seed + i * 101);
    x *= 2.03;
    y *= 2.03;
    amp *= 0.5;
  }
  return sum;
}

function random(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

class Model {
  constructor() {
    this.cells = new Map();
  }
  key(x, y, z) {
    return `${x},${y},${z}`;
  }
  set(x, y, z, color, glow = 0) {
    this.cells.set(this.key(x, y, z), { x, y, z, color, glow });
  }
  has(x, y, z) {
    return this.cells.has(this.key(x, y, z));
  }
  get(x, y, z) {
    return this.cells.get(this.key(x, y, z));
  }
  paint(x, y, z, color) {
    const cell = this.get(x, y, z);
    if (cell) cell.color = color;
  }
  box(x0, y0, z0, x1, y1, z1, color, glow = 0) {
    for (let x = x0; x <= x1; x++)
      for (let y = y0; y <= y1; y++)
        for (let z = z0; z <= z1; z++) this.set(x, y, z, color, glow);
  }
  fill(bounds, inside, colorAt) {
    const [x0, y0, z0, x1, y1, z1] = bounds;
    for (let x = x0; x <= x1; x++)
      for (let y = y0; y <= y1; y++)
        for (let z = z0; z <= z1; z++)
          if (inside(x, y, z)) {
            const color = colorAt(x, y, z);
            if (color) this.set(x, y, z, color);
          }
  }
}

const FACES = [
  { n: [1, 0, 0], u: [0, 1, 0], v: [0, 0, 1] },
  { n: [-1, 0, 0], u: [0, 0, 1], v: [0, 1, 0] },
  { n: [0, 1, 0], u: [0, 0, 1], v: [1, 0, 0] },
  { n: [0, -1, 0], u: [1, 0, 0], v: [0, 0, 1] },
  { n: [0, 0, 1], u: [1, 0, 0], v: [0, 1, 0] },
  { n: [0, 0, -1], u: [0, 1, 0], v: [1, 0, 0] },
];
const AO = [0.5, 0.68, 0.84, 1];

function rotation(yaw = 0, pitch = 0, roll = 0) {
  const [cy, sy] = [Math.cos(yaw), Math.sin(yaw)];
  const [cp, sp] = [Math.cos(pitch), Math.sin(pitch)];
  const [cr, sr] = [Math.cos(roll), Math.sin(roll)];
  return (p) => {
    let [x, y, z] = p;
    [x, y] = [x * cr - y * sr, x * sr + y * cr];
    [y, z] = [y * cp - z * sp, y * sp + z * cp];
    [x, z] = [x * cy + z * sy, -x * sy + z * cy];
    return [x, y, z];
  };
}

function quads(placed) {
  const out = [];
  for (const { model, at = [0, 0, 0], turn = [0, 0, 0], size = 1 } of placed) {
    const rotate = rotation(...turn);
    const place = (p) => {
      const r = rotate(p);
      return [r[0] * size + at[0], r[1] * size + at[1], r[2] * size + at[2]];
    };
    for (const cell of model.cells.values()) {
      const { x, y, z } = cell;
      const jitter = 0.94 + hash(x, y, z) * 0.1;
      for (const face of FACES) {
        const [nx, ny, nz] = face.n;
        if (model.has(x + nx, y + ny, z + nz)) continue;
        const base = [
          x + 0.5 + nx * 0.5 - (face.u[0] + face.v[0]) * 0.5,
          y + 0.5 + ny * 0.5 - (face.u[1] + face.v[1]) * 0.5,
          z + 0.5 + nz * 0.5 - (face.u[2] + face.v[2]) * 0.5,
        ];
        const corners = [];
        const ao = [];
        for (const [a, b] of [
          [0, 0],
          [1, 0],
          [1, 1],
          [0, 1],
        ]) {
          corners.push(
            place([
              base[0] + face.u[0] * a + face.v[0] * b,
              base[1] + face.u[1] * a + face.v[1] * b,
              base[2] + face.u[2] * a + face.v[2] * b,
            ]),
          );
          const su = a ? 1 : -1;
          const sv = b ? 1 : -1;
          const side = (d) => (model.has(x + nx + d[0], y + ny + d[1], z + nz + d[2]) ? 1 : 0);
          const s1 = side([face.u[0] * su, face.u[1] * su, face.u[2] * su]);
          const s2 = side([face.v[0] * sv, face.v[1] * sv, face.v[2] * sv]);
          const c = side([
            face.u[0] * su + face.v[0] * sv,
            face.u[1] * su + face.v[1] * sv,
            face.u[2] * su + face.v[2] * sv,
          ]);
          ao.push(AO[s1 && s2 ? 0 : 3 - s1 - s2 - c]);
        }
        out.push({
          corners,
          ao,
          normal: norm(rotate(face.n)),
          color: tint(cell.color, jitter),
          glow: cell.glow,
        });
      }
    }
  }
  return out;
}

function basis(yaw, pitch) {
  const toCamera = [
    Math.sin(yaw) * Math.cos(pitch),
    Math.sin(pitch),
    Math.cos(yaw) * Math.cos(pitch),
  ];
  const forward = toCamera.map((v) => -v);
  const right = norm(cross(forward, [0, 1, 0]));
  const up = cross(right, forward);
  return { forward, right, up };
}

function triangles(quad, emit) {
  const [a, b, c, d] = [0, 1, 2, 3];
  emit(quad, [a, b, c], [
    [0, 0],
    [1, 0],
    [1, 1],
  ]);
  emit(quad, [a, c, d], [
    [0, 0],
    [1, 1],
    [0, 1],
  ]);
}

function raster(width, height, points, visit) {
  const [p0, p1, p2] = points;
  const area = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p1[1] - p0[1]) * (p2[0] - p0[0]);
  if (Math.abs(area) < 1e-9) return;
  const minX = Math.max(0, Math.floor(Math.min(p0[0], p1[0], p2[0])));
  const maxX = Math.min(width - 1, Math.ceil(Math.max(p0[0], p1[0], p2[0])));
  const minY = Math.max(0, Math.floor(Math.min(p0[1], p1[1], p2[1])));
  const maxY = Math.min(height - 1, Math.ceil(Math.max(p0[1], p1[1], p2[1])));
  for (let y = minY; y <= maxY; y++) {
    const py = y + 0.5;
    for (let x = minX; x <= maxX; x++) {
      const px = x + 0.5;
      const w0 = ((p1[0] - px) * (p2[1] - py) - (p1[1] - py) * (p2[0] - px)) / area;
      const w1 = ((p2[0] - px) * (p0[1] - py) - (p2[1] - py) * (p0[0] - px)) / area;
      const w2 = 1 - w0 - w1;
      if (w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6) continue;
      visit(x, y, w0, w1, w2);
    }
  }
}

function shadowMap(faces, light) {
  const { right, up, forward } = basis(light.yaw, light.pitch);
  let [minX, minY, maxX, maxY] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const q of faces)
    for (const p of q.corners) {
      const sx = dot(p, right);
      const sy = -dot(p, up);
      minX = Math.min(minX, sx);
      maxX = Math.max(maxX, sx);
      minY = Math.min(minY, sy);
      maxY = Math.max(maxY, sy);
    }
  const scale = 6;
  const width = Math.ceil((maxX - minX) * scale) + 8;
  const height = Math.ceil((maxY - minY) * scale) + 8;
  const depth = new Float32Array(width * height).fill(Infinity);
  const project = (p) => [
    (dot(p, right) - minX) * scale + 4,
    (-dot(p, up) - minY) * scale + 4,
    dot(p, forward),
  ];
  for (const q of faces) {
    const pts = q.corners.map(project);
    for (const tri of [
      [0, 1, 2],
      [0, 2, 3],
    ]) {
      const t = tri.map((i) => pts[i]);
      raster(width, height, t, (x, y, w0, w1, w2) => {
        const d = w0 * t[0][2] + w1 * t[1][2] + w2 * t[2][2];
        const i = y * width + x;
        if (d < depth[i]) depth[i] = d;
      });
    }
  }
  return (p) => {
    const [sx, sy, d] = project(p);
    let lit = 0;
    let total = 0;
    for (let oy = -2; oy <= 2; oy++)
      for (let ox = -2; ox <= 2; ox++) {
        const x = Math.round(sx + ox);
        const y = Math.round(sy + oy);
        total++;
        if (x < 0 || y < 0 || x >= width || y >= height) {
          lit++;
          continue;
        }
        if (d <= depth[y * width + x] + 0.8) lit++;
      }
    return lit / total;
  };
}

function render(scene) {
  const ss = scene.ss ?? 2;
  const width = scene.width * ss;
  const height = scene.height * ss;
  const faces = quads(scene.models);
  const { right, up, forward } = basis(scene.camera.yaw, scene.camera.pitch);
  let [minX, minY, maxX, maxY] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const q of faces)
    for (const p of q.corners) {
      minX = Math.min(minX, dot(p, right));
      maxX = Math.max(maxX, dot(p, right));
      minY = Math.min(minY, -dot(p, up));
      maxY = Math.max(maxY, -dot(p, up));
    }
  const [fx0, fy0, fx1, fy1] = scene.fit;
  const boxW = (fx1 - fx0) * width;
  const boxH = (fy1 - fy0) * height;
  const scale = Math.min(boxW / (maxX - minX), boxH / (maxY - minY));
  const offX = fx0 * width + (boxW - (maxX - minX) * scale) / 2 - minX * scale;
  const offY = fy0 * height + (boxH - (maxY - minY) * scale) / 2 - minY * scale;
  const project = (p) => [dot(p, right) * scale + offX, -dot(p, up) * scale + offY, dot(p, forward)];

  const light = scene.light ?? { yaw: -0.7, pitch: 0.85 };
  const lightDir = norm([
    Math.sin(light.yaw) * Math.cos(light.pitch),
    Math.sin(light.pitch),
    Math.cos(light.yaw) * Math.cos(light.pitch),
  ]);
  const rimDir = norm(scene.rimDir ?? [0.9, 0.25, -0.6]);
  const rim = hex(scene.rim ?? "#7fb2ff");
  const rim2 = hex(scene.rim2 ?? "#d98bff");
  const sky = hex("#b9c8ff");
  const ground = hex("#5a3f8c");
  const sun = hex("#fff1de");
  const shadow = shadowMap(faces, light);

  const depth = new Float32Array(width * height).fill(Infinity);
  const color = new Float32Array(width * height * 3);
  const glow = new Float32Array(width * height);
  for (const q of faces) {
    const facing = dot(q.normal, forward);
    if (facing >= 0) continue;
    const pts = q.corners.map(project);
    triangles(q, (quad, tri, uv) => {
      const t = tri.map((i) => pts[i]);
      const world = tri.map((i) => quad.corners[i]);
      raster(width, height, t, (x, y, w0, w1, w2) => {
        const d = w0 * t[0][2] + w1 * t[1][2] + w2 * t[2][2];
        const i = y * width + x;
        if (d >= depth[i]) return;
        depth[i] = d;
        const u = w0 * uv[0][0] + w1 * uv[1][0] + w2 * uv[2][0];
        const v = w0 * uv[0][1] + w1 * uv[1][1] + w2 * uv[2][1];
        const occ = mix(mix(quad.ao[0], quad.ao[1], u), mix(quad.ao[3], quad.ao[2], u), v);
        const edge = Math.min(u, 1 - u, v, 1 - v);
        const bevel = 0.92 + 0.08 * smooth(0, 0.12, edge);
        const n = quad.normal;
        const p = [0, 1, 2].map(
          (k) => w0 * world[0][k] + w1 * world[1][k] + w2 * world[2][k] + n[k] * 0.3,
        );
        const lit = Math.max(0, dot(n, lightDir)) * shadow(p);
        const hemi = (n[1] + 1) / 2;
        const back = Math.max(0, dot(n, rimDir));
        const side = Math.max(0, dot(n, [-rimDir[0], rimDir[1], rimDir[2]]));
        for (let k = 0; k < 3; k++) {
          const ambient = mix(ground[k], sky[k], hemi) * 0.42;
          let c = quad.color[k] * (ambient * occ + sun[k] * lit * 0.85 * mix(0.75, 1, occ));
          c += rim[k] * back * 0.55 * occ + rim2[k] * side * 0.22 * occ;
          c = c * bevel;
          if (quad.glow) c = mix(c, quad.color[k] * 1.25, quad.glow);
          color[i * 3 + k] = c;
        }
        glow[i] = quad.glow;
      });
    });
  }

  const rimScreen = [dot(rimDir, right), -dot(rimDir, up)];
  const rimLen = Math.hypot(rimScreen[0], rimScreen[1]) || 1;
  const rx = rimScreen[0] / rimLen;
  const ry = rimScreen[1] / rimLen;
  const reach = 3 * ss;
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) {
      const i = y * width + x;
      if (depth[i] === Infinity) continue;
      let open = 0;
      for (let s = 1; s <= reach; s++) {
        const sx = Math.round(x + rx * s);
        const sy = Math.round(y + ry * s);
        const j = sy * width + sx;
        if (sx < 0 || sy < 0 || sx >= width || sy >= height || depth[j] - depth[i] > 4) {
          open = 1 - (s - 1) / reach;
          break;
        }
      }
      if (!open) continue;
      for (let k = 0; k < 3; k++) color[i * 3 + k] += rim[k] * open * 0.6;
    }

  const out = scene.width * scene.height;
  const rgba = new Float32Array(out * 4);
  const bloom = new Float32Array(out);
  for (let y = 0; y < scene.height; y++)
    for (let x = 0; x < scene.width; x++) {
      const o = y * scene.width + x;
      for (let sy = 0; sy < ss; sy++)
        for (let sx = 0; sx < ss; sx++) {
          const i = (y * ss + sy) * width + x * ss + sx;
          if (depth[i] === Infinity) continue;
          rgba[o * 4] += color[i * 3];
          rgba[o * 4 + 1] += color[i * 3 + 1];
          rgba[o * 4 + 2] += color[i * 3 + 2];
          rgba[o * 4 + 3] += 1;
          bloom[o] += glow[i];
        }
      const n = ss * ss;
      for (let k = 0; k < 4; k++) rgba[o * 4 + k] /= n;
      bloom[o] /= n;
    }
  return { width: scene.width, height: scene.height, rgba, bloom, halo: hex(scene.halo ?? "#3b82f6") };
}

function blur(src, width, height, radius, passes = 3) {
  let a = Float32Array.from(src);
  let b = new Float32Array(src.length);
  const r = Math.max(1, Math.round(radius));
  for (let pass = 0; pass < passes; pass++) {
    for (let y = 0; y < height; y++) {
      let sum = 0;
      for (let x = -r; x <= r; x++) sum += a[y * width + clamp(x, 0, width - 1)];
      for (let x = 0; x < width; x++) {
        b[y * width + x] = sum / (2 * r + 1);
        sum += a[y * width + Math.min(width - 1, x + r + 1)] - a[y * width + Math.max(0, x - r)];
      }
    }
    for (let x = 0; x < width; x++) {
      let sum = 0;
      for (let y = -r; y <= r; y++) sum += b[clamp(y, 0, height - 1) * width + x];
      for (let y = 0; y < height; y++) {
        a[y * width + x] = sum / (2 * r + 1);
        sum += b[Math.min(height - 1, y + r + 1) * width + x] - b[Math.max(0, y - r) * width + x];
      }
    }
  }
  return a;
}

function withGlow(art) {
  const { width, height, rgba, bloom, halo } = art;
  const alpha = new Float32Array(width * height);
  for (let i = 0; i < alpha.length; i++) alpha[i] = rgba[i * 4 + 3];
  const soft = blur(alpha, width, height, Math.max(width, height) / 40);
  const warm = blur(bloom, width, height, Math.max(width, height) / 70);
  const out = new Float32Array(width * height * 4);
  for (let i = 0; i < alpha.length; i++) {
    const a = alpha[i];
    const g = soft[i] * 0.42;
    const e = Math.min(1, warm[i] * 2.2);
    let r = rgba[i * 4] + halo[0] * g * (1 - a);
    let gg = rgba[i * 4 + 1] + halo[1] * g * (1 - a);
    let b = rgba[i * 4 + 2] + halo[2] * g * (1 - a);
    r += 1.0 * e;
    gg += 0.72 * e;
    b += 0.38 * e;
    const cover = Math.min(1, a + g * (1 - a) + e * (1 - a) * 0.6);
    out[i * 4] = r;
    out[i * 4 + 1] = gg;
    out[i * 4 + 2] = b;
    out[i * 4 + 3] = cover;
  }
  return { width, height, rgba: out };
}

function space(width, height, seed, options = {}) {
  const top = hex(options.top ?? "#070a1f");
  const bottom = hex(options.bottom ?? "#1a0e3d");
  const clouds = options.clouds ?? [
    { x: 0.18, y: 0.35, r: 0.45, color: "#2f5bff", power: 0.85 },
    { x: 0.85, y: 0.7, r: 0.4, color: "#a43dff", power: 0.8 },
    { x: 0.62, y: 0.1, r: 0.3, color: "#ff4fb8", power: 0.35 },
  ];
  const calm = options.calm ?? 0.5;
  const rgba = new Float32Array(width * height * 4);
  const aspect = width / height;
  const nscale = 3.2 / height;
  const pals = clouds.map((c) => ({ ...c, rgb: hex(c.color) }));
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 4;
      const t = clamp(y / height * 0.7 + x / width * 0.3);
      let r = mix(top[0], bottom[0], t);
      let g = mix(top[1], bottom[1], t);
      let b = mix(top[2], bottom[2], t);
      const wx = fbm(x * nscale, y * nscale, seed, 4);
      const wy = fbm(x * nscale + 5.2, y * nscale + 1.3, seed + 7, 4);
      const cloud = fbm(x * nscale * 1.6 + wx * 2.2, y * nscale * 1.6 + wy * 2.2, seed + 13, 6);
      const wisps = Math.pow(clamp((cloud - 0.38) * 2.2), 1.6);
      const cx = x / width;
      const cy = y / height;
      for (const c of pals) {
        const dx = (cx - c.x) * aspect;
        const dy = cy - c.y;
        const fall = Math.exp(-(dx * dx + dy * dy) / (c.r * c.r));
        const k = fall * c.power * (0.25 + wisps * 0.95);
        r += c.rgb[0] * k * 0.55;
        g += c.rgb[1] * k * 0.55;
        b += c.rgb[2] * k * 0.55;
      }
      const dx = (cx - 0.5) * aspect;
      const dy = cy - 0.55;
      const centre = Math.exp(-(dx * dx * 0.6 + dy * dy) / 0.18) * calm;
      r *= 1 - centre * 0.35;
      g *= 1 - centre * 0.35;
      b *= 1 - centre * 0.3;
      const vx = cx - 0.5;
      const vy = cy - 0.5;
      const vignette = 1 - clamp((vx * vx + vy * vy) * 0.9);
      rgba[i] = r * vignette;
      rgba[i + 1] = g * vignette;
      rgba[i + 2] = b * vignette;
      rgba[i + 3] = 1;
    }
  const rand = random(seed * 977 + 3);
  const count = Math.round((width * height) / (options.density ?? 1700));
  for (let s = 0; s < count; s++) {
    const sx = rand() * width;
    const sy = rand() * height;
    const bright = Math.pow(rand(), 3.2) * 0.95 + 0.08;
    const size = 0.5 + Math.pow(rand(), 4) * 1.4 * (height / 400);
    const hue = rand();
    const starColor = hue < 0.2 ? [0.75, 0.85, 1] : hue > 0.85 ? [1, 0.85, 0.95] : [1, 1, 1];
    star(rgba, width, height, sx, sy, size, bright, starColor, bright > 0.7 && rand() < 0.5);
  }
  return { width, height, rgba };
}

function star(rgba, width, height, sx, sy, size, bright, c, sparkle) {
  const reach = Math.ceil(size * 3 + (sparkle ? size * 7 : 0));
  for (let y = Math.floor(sy - reach); y <= sy + reach; y++)
    for (let x = Math.floor(sx - reach); x <= sx + reach; x++) {
      if (x < 0 || y < 0 || x >= width || y >= height) continue;
      const dx = x + 0.5 - sx;
      const dy = y + 0.5 - sy;
      let k = Math.exp(-(dx * dx + dy * dy) / (size * size)) * bright;
      if (sparkle) {
        const arm = size * 8;
        k += Math.exp(-(dy * dy) / (0.3 * size * size)) * Math.max(0, 1 - Math.abs(dx) / arm) * bright * 0.5;
        k += Math.exp(-(dx * dx) / (0.3 * size * size)) * Math.max(0, 1 - Math.abs(dy) / arm) * bright * 0.5;
      }
      const i = (y * width + x) * 4;
      rgba[i] += c[0] * k;
      rgba[i + 1] += c[1] * k;
      rgba[i + 2] += c[2] * k;
    }
}

function over(base, top) {
  for (let i = 0; i < base.width * base.height; i++) {
    const a = top.rgba[i * 4 + 3];
    for (let k = 0; k < 3; k++) base.rgba[i * 4 + k] = base.rgba[i * 4 + k] * (1 - a) + top.rgba[i * 4 + k];
  }
  return base;
}

function tone(v) {
  const x = Math.max(0, v);
  const t = x < 0.8 ? x : 0.8 + (1 - Math.exp(-(x - 0.8) * 3)) * 0.2;
  return Math.round(Math.pow(clamp(t), 1 / 1.05) * 255);
}

const CRC = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(buffer) {
  let c = 0xffffffff;
  for (const byte of buffer) c = CRC[(c ^ byte) & 255] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const head = Buffer.alloc(8);
  head.writeUInt32BE(data.length, 0);
  head.write(type, 4, "ascii");
  const tail = Buffer.alloc(4);
  tail.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])), 0);
  return Buffer.concat([head, data, tail]);
}

function png(art, name, { transparent = false } = {}) {
  const { width, height, rgba } = art;
  const channels = transparent ? 4 : 3;
  const stride = width * channels;
  const raw = Buffer.alloc((stride + 1) * height);
  const line = Buffer.alloc(stride);
  const prev = Buffer.alloc(stride);
  const rand = random(width * 31 + height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 4;
      const a = transparent ? clamp(rgba[i + 3]) : 1;
      const dither = (rand() - 0.5) / 255;
      for (let k = 0; k < 3; k++) {
        const v = a > 0 ? rgba[i + k] / a : 0;
        line[x * channels + k] = tone(v + dither);
      }
      if (transparent) line[x * channels + 3] = Math.round(a * 255);
    }
    let best = null;
    let bestScore = Infinity;
    for (let filter = 0; filter < 5; filter++) {
      const row = Buffer.alloc(stride + 1);
      row[0] = filter;
      let score = 0;
      for (let x = 0; x < stride; x++) {
        const left = x >= channels ? line[x - channels] : 0;
        const above = y > 0 ? prev[x] : 0;
        const corner = y > 0 && x >= channels ? prev[x - channels] : 0;
        let predict = 0;
        if (filter === 1) predict = left;
        else if (filter === 2) predict = above;
        else if (filter === 3) predict = (left + above) >> 1;
        else if (filter === 4) {
          const p = left + above - corner;
          const pa = Math.abs(p - left);
          const pb = Math.abs(p - above);
          const pc = Math.abs(p - corner);
          predict = pa <= pb && pa <= pc ? left : pb <= pc ? above : corner;
        }
        const value = (line[x] - predict) & 255;
        row[x + 1] = value;
        score += value < 128 ? value : 256 - value;
      }
      if (score < bestScore) {
        bestScore = score;
        best = row;
      }
    }
    best.copy(raw, y * (stride + 1));
    line.copy(prev);
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  header[9] = transparent ? 6 : 2;
  const file = Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
  mkdirSync(outputDir, { recursive: true });
  writeFileSync(join(outputDir, name), file);
  console.log(`${name} ${width}x${height} ${(file.length / 1024).toFixed(0)} KiB`);
}

const BLUE = hex("#3b82f6");
const BLUE_DARK = hex("#1d4ed8");
const BLUE_DEEP = hex("#1e3a8a");
const BLUE_LIGHT = hex("#60a5fa");
const WHITE = hex("#eef4fa");
const INK = hex("#0b1220");

function shark() {
  const m = new Model();
  const L = 36;
  const R = 7.5;
  const centre = (x) => {
    const t = 1 - x / L;
    return t > 0.62 ? (t - 0.62) * 9 : 0;
  };
  const radius = (x) => {
    const t = 1 - x / L;
    if (t < 0) return 0;
    if (t < 0.28) return R * Math.sqrt(1 - Math.pow((0.28 - t) / 0.3, 2));
    return R * (1 - 0.78 * Math.pow((t - 0.28) / 0.72, 1.3));
  };
  m.fill(
    [0, -12, -10, L, 12, 10],
    (x, y, z) => {
      const r = radius(x + 0.5);
      if (r <= 0.6) return false;
      const dy = (y + 0.5 - centre(x + 0.5)) / r;
      const dz = (z + 0.5) / (r * 0.82);
      return dy * dy + dz * dz <= 1;
    },
    (x, y) => {
      const r = radius(x + 0.5);
      const rel = (y + 0.5 - centre(x + 0.5)) / r;
      if (rel < -0.3 && x > L * 0.2) return WHITE;
      if (rel > 0.6) return BLUE_DARK;
      return BLUE;
    },
  );
  const side = (x, y, dir) => {
    let z = dir * 10;
    while (z !== 0 && !m.has(x, y, z)) z -= dir;
    return m.has(x, y, z) ? z : null;
  };
  const baseY = Math.round(centre(L * 0.5) + radius(L * 0.5)) - 1;
  const finFront = Math.round(L * 0.62);
  const finBack = Math.round(L * 0.4);
  const finH = 9;
  for (let y = 0; y <= finH; y++) {
    const k = y / finH;
    const front = Math.round(finFront - (finFront - finBack + 1) * k);
    const back = Math.min(front, Math.round(finBack - 2 * Math.sin(k * Math.PI) - k));
    for (let x = back; x <= front; x++) {
      const c = y > finH - 2 ? BLUE_DEEP : BLUE_DARK;
      m.set(x, baseY + y, 0, c);
      if (y < 3) {
        m.set(x, baseY + y, 1, c);
        m.set(x, baseY + y, -1, c);
      }
    }
  }
  const tailY = Math.round(centre(0.5));
  for (let v = -6; v <= 11; v++) {
    const k = v >= 0 ? v / 11 : -v / 6;
    const tip = Math.round(-1 - (v >= 0 ? 7 : 4) * k);
    const root = Math.min(-1, Math.round(tip + (v >= 0 ? 4 : 3) * (1 - k * 0.7)));
    for (let x = Math.min(tip, root); x <= root; x++) {
      const c = k > 0.8 ? BLUE_DEEP : BLUE_DARK;
      m.set(x, tailY + v, 0, c);
      if (k < 0.3) {
        m.set(x, tailY + v, 1, c);
        m.set(x, tailY + v, -1, c);
      }
    }
  }
  for (const dir of [1, -1]) {
    const rootY = Math.round(-R * 0.35);
    for (let s = 0; s <= 6; s++) {
      const z = dir * (Math.round(R * 0.7) + s);
      const y = rootY - Math.round(s * 0.75);
      const shift = Math.round(s * 0.9);
      const length = Math.max(1, 6 - s);
      for (let x = Math.round(L * 0.66) - shift - length; x <= Math.round(L * 0.66) - shift; x++)
        m.set(x, y, z, s > 4 ? BLUE_DEEP : BLUE_DARK);
    }
    const ex = Math.round(L * 0.8);
    for (const [x, y, c] of [
      [ex, 1, INK],
      [ex + 1, 1, INK],
      [ex, 2, INK],
      [ex + 1, 2, WHITE],
    ]) {
      const z = side(x, y, dir);
      if (z !== null) m.paint(x, y, z, c);
    }
    for (let g = 0; g < 3; g++) {
      const gx = Math.round(L * 0.66) - g * 2;
      for (let gy = -1; gy <= 3; gy++) {
        const z = side(gx, gy, dir);
        if (z !== null && m.get(gx, gy, z).color !== WHITE) m.paint(gx, gy, z, BLUE_DEEP);
      }
    }
    for (let x = Math.round(L * 0.78); x <= Math.round(L * 0.93); x++) {
      const y = -3 + Math.round(Math.pow((x - L * 0.86) / 3, 2));
      const z = side(x, y, dir);
      if (z !== null) m.paint(x, y, z, INK);
    }
  }
  return m;
}

function rocket() {
  const m = new Model();
  const body = hex("#f4f6fb");
  const shade = hex("#c9d2e3");
  const nose = hex("#3b82f6");
  const fin = hex("#ff5d8f");
  const glass = hex("#7dd3fc");
  const rimGlass = hex("#334155");
  const radius = (y) => {
    if (y < 2) return 3.2;
    if (y < 16) return 4.2;
    return 4.2 * Math.sqrt(Math.max(0, 1 - Math.pow((y - 16) / 9, 2)));
  };
  m.fill(
    [-6, 0, -6, 6, 26, 6],
    (x, y, z) => {
      const r = radius(y + 0.5);
      return (x + 0.5) ** 2 + (z + 0.5) ** 2 <= r * r;
    },
    (x, y) => (y >= 18 ? nose : y < 2 ? shade : y === 7 ? fin : body),
  );
  for (const [dx, dz] of [
    [1, 0],
    [-1, 0],
    [0, 1],
    [0, -1],
  ])
    for (let h = 0; h < 7; h++)
      for (let o = 4; o <= 7 - Math.floor(h * 0.6); o++) {
        if (h > 5 && o > 5) continue;
        m.set(dx * o + (dx < 0 ? -1 : 0), h, dz * o + (dz < 0 ? -1 : 0), fin);
      }
  for (let y = 10; y <= 14; y++)
    for (let x = -2; x <= 2; x++) {
      const d = Math.hypot(x + 0.5 - 0, y + 0.5 - 12.5);
      if (d > 2.6) continue;
      let z = 6;
      while (z > 0 && !m.has(x, y, z)) z--;
      m.paint(x, y, z, d > 1.7 ? rimGlass : glass);
    }
  const flame = [hex("#fff3b0"), hex("#ffb547"), hex("#ff6a3d")];
  for (let y = -1; y >= -9; y--) {
    const r = 2.8 * (1 + y / 11);
    for (let x = -3; x <= 3; x++)
      for (let z = -3; z <= 3; z++) {
        const d = Math.hypot(x + 0.5, z + 0.5);
        if (d > r) continue;
        const level = clamp(-y / 9 + d / 6);
        const c = level < 0.35 ? flame[0] : level < 0.65 ? flame[1] : flame[2];
        m.set(x, y, z, c, 1);
      }
  }
  return m;
}

function planet() {
  const m = new Model();
  const R = 11;
  const bands = [hex("#8b5cf6"), hex("#a78bfa"), hex("#f472b6"), hex("#7c3aed"), hex("#c084fc")];
  m.fill(
    [-R, -R, -R, R, R, R],
    (x, y, z) => (x + 0.5) ** 2 + (y + 0.5) ** 2 + (z + 0.5) ** 2 <= R * R,
    (x, y, z) => {
      const wobble = noise(x * 0.35, z * 0.35, 9) * 3;
      const band = Math.floor((y + R + wobble) / 3.2);
      const c = bands[((band % bands.length) + bands.length) % bands.length];
      return hash(x, y, z) > 0.93 ? tint(c, 0.85) : c;
    },
  );
  const ring = hex("#fcd9a8");
  const ringDark = hex("#e9a97a");
  for (let x = -21; x <= 21; x++)
    for (let z = -21; z <= 21; z++) {
      const d = Math.hypot(x + 0.5, z + 0.5);
      if (d < 14.5 || d > 20) continue;
      const y = Math.round((x + 0.5) * 0.28);
      if ((x + 0.5) ** 2 + (y + 0.5) ** 2 + (z + 0.5) ** 2 <= R * R + 4) continue;
      m.set(x, y, z, d > 17.5 && d < 18.5 ? ringDark : ring);
    }
  return m;
}

function trophy() {
  const m = new Model();
  const gold = hex("#fbbf24");
  const deep = hex("#d97706");
  const light = hex("#fde68a");
  const plinth = hex("#334155");
  const plinthTop = hex("#475569");
  const radius = (y) => {
    if (y < 3) return 6.5;
    if (y < 4) return 4.5;
    if (y < 9) return 1.8;
    if (y < 11) return 3;
    return 3.2 + Math.sqrt(y - 11) * 1.55;
  };
  m.fill(
    [-11, 0, -11, 11, 21, 11],
    (x, y, z) => Math.hypot(x + 0.5, z + 0.5) <= radius(y + 0.5),
    (x, y) =>
      y < 2 ? plinth : y === 2 ? plinthTop : y === 21 ? light : y === 3 || y === 10 ? deep : gold,
  );
  for (let x = -8; x <= 8; x++)
    for (let z = -8; z <= 8; z++)
      if (Math.hypot(x + 0.5, z + 0.5) < radius(21.5) - 1.5) {
        m.cells.delete(m.key(x, 21, z));
        m.paint(x, 20, z, deep);
      }
  for (const dir of [1, -1])
    for (let a = 0; a <= 16; a++) {
      const t = (a / 16) * Math.PI;
      const x = Math.round(dir * (radius(17) - 1 + Math.sin(t) * 3.6)) + (dir < 0 ? -1 : 0);
      const y = Math.round(16 + Math.cos(t) * 3.6);
      m.set(x, y, 0, gold);
      m.set(x, y, -1, gold);
    }
  for (let y = 13; y <= 19; y++)
    for (let x = -3; x <= 2; x++) {
      const dx = Math.abs(x + 0.5);
      const dy = Math.abs(y - 16);
      if (dx + dy * 0.7 > 2.4 && !(dy === 0 && dx < 3)) continue;
      let z = 12;
      while (z > 0 && !m.has(x, y, z)) z--;
      m.paint(x, y, z, light);
    }
  return m;
}

function confetti(seed, count, spread) {
  const m = new Model();
  const colors = ["#f472b6", "#60a5fa", "#fbbf24", "#34d399", "#a78bfa"].map(hex);
  const rand = random(seed);
  for (let i = 0; i < count; i++) {
    const x = Math.round((rand() - 0.5) * spread[0]);
    const y = Math.round(rand() * spread[1]);
    const z = Math.round((rand() - 0.5) * spread[2]);
    m.set(x, y, z, colors[i % colors.length], 0.35);
  }
  return m;
}

function chunkUnder(m, top, radius, seed, palette) {
  const [grass, dirt, rock, rockDark] = palette;
  for (let x = -radius; x <= radius; x++)
    for (let z = -radius; z <= radius; z++) {
      const d = Math.hypot(x + 0.5, z + 0.5);
      const edge = radius - noise(x * 0.4, z * 0.4, seed) * 2.2;
      if (d > edge) continue;
      const depth = Math.round((1 - d / radius) * radius * 1.15 + noise(x * 0.5, z * 0.5, seed + 4) * 4) + 2;
      for (let y = top - depth; y <= top; y++) {
        const c = y === top ? grass : y > top - 3 ? dirt : (x * 3 + y * 5 + z) % 4 === 0 ? rockDark : rock;
        m.set(x, y, z, c);
      }
    }
}

function mountain() {
  const m = new Model();
  const palette = [hex("#4ade80"), hex("#a16207"), hex("#64748b"), hex("#475569")];
  chunkUnder(m, 0, 15, 21, palette);
  const stone = hex("#94a3b8");
  const stoneDark = hex("#64748b");
  const snow = hex("#f8fafc");
  const peaks = [
    { x: 1, z: -1, h: 22, r: 11 },
    { x: -7, z: 4, h: 13, r: 7 },
    { x: 8, z: 5, h: 10, r: 6 },
  ];
  for (let x = -14; x <= 14; x++)
    for (let z = -14; z <= 14; z++) {
      let height = 0;
      for (const p of peaks) {
        const d = Math.hypot(x + 0.5 - p.x, z + 0.5 - p.z) / p.r;
        height = Math.max(height, p.h * (1 - d) + noise(x * 0.6, z * 0.6, 31) * 2 - 1);
      }
      const h = Math.round(height);
      for (let y = 1; y <= h; y++) {
        const frac = y / 22;
        let c = frac > 0.6 || (y === h && frac > 0.42) ? snow : (x + y * 2 + z) % 5 === 0 ? stoneDark : stone;
        if (y <= 4 && y >= h - 1) c = y === h ? palette[0] : hex("#22c55e");
        m.set(x, y, z, c);
      }
    }
  let peakTop = 0;
  while (m.has(1, peakTop + 1, -1)) peakTop++;
  const pole = hex("#e2e8f0");
  const cloth = hex("#2d4fd8");
  const clothLight = hex("#3b82f6");
  for (let y = 1; y <= 9; y++) m.set(1, peakTop + y, -1, pole);
  for (let u = 1; u <= 7; u++)
    for (let v = 0; v < 4; v++) {
      const wave = Math.round(Math.sin(u * 0.9) * 0.8);
      m.set(1 + u, peakTop + 9 - v + wave, -1, (u + v) % 2 ? cloth : clothLight);
    }
  return m;
}

function island() {
  const m = new Model();
  const palette = [hex("#34d399"), hex("#b45309"), hex("#78716c"), hex("#57534e")];
  chunkUnder(m, 0, 14, 7, palette);
  const trunk = hex("#7c4a1e");
  const blossom = [hex("#f9a8d4"), hex("#f472b6"), hex("#fbcfe8")];
  for (let y = 1; y <= 8; y++) m.box(-5, y, -3, -4, y, -2, trunk);
  m.fill(
    [-13, 7, -11, 4, 17, 6],
    (x, y, z) => {
      const d = Math.hypot((x + 4.5) / 7, (y - 11.5) / 4.6, (z + 2.5) / 7);
      return d <= 1 - noise(x * 0.5, z * 0.5 + y, 3) * 0.18;
    },
    (x, y, z) => blossom[Math.floor(hash(x, y, z) * 3)],
  );
  const water = hex("#38bdf8");
  const foam = hex("#e0f2fe");
  for (let x = 3; x <= 9; x++)
    for (let z = 2; z <= 7; z++) if (Math.hypot(x - 6, z - 4.5) < 3.3) m.set(x, 0, z, water);
  for (let y = 0; y >= -13; y--) m.box(9, y, 4, 10, y, 5, y % 3 === 0 ? foam : water);
  const flowers = ["#fde047", "#f87171", "#c084fc", "#60a5fa"].map(hex);
  const rand = random(44);
  for (let i = 0; i < 14; i++) {
    const x = Math.round((rand() - 0.5) * 20);
    const z = Math.round((rand() - 0.5) * 20);
    if (m.has(x, 0, z) && !m.has(x, 1, z) && Math.hypot(x, z) < 11) m.set(x, 1, z, flowers[i % 4]);
  }
  for (const [x, y, z, s] of [
    [-16, -4, 8, 2],
    [15, 6, -6, 1],
    [12, -10, 10, 1],
  ])
    m.box(x, y, z, x + s, y + s, z + s, palette[2]);
  return m;
}

const scenes = [];

scenes.push(() => {
  const art = space(2400, 900, 5, {
    calm: 0.75,
    clouds: [
      { x: 0.12, y: 0.45, r: 0.5, color: "#2f5bff", power: 0.95 },
      { x: 0.9, y: 0.55, r: 0.5, color: "#a43dff", power: 0.9 },
      { x: 0.55, y: 0.05, r: 0.28, color: "#ff4fb8", power: 0.3 },
      { x: 0.35, y: 1.0, r: 0.3, color: "#4f46e5", power: 0.4 },
    ],
  });
  png(art, "hero-space.png");
});

scenes.push(() => {
  const art = withGlow(
    render({
      width: 1100,
      height: 900,
      camera: { yaw: 0.55, pitch: 0.32 },
      fit: [0.08, 0.1, 0.92, 0.9],
      models: [{ model: shark(), turn: [0, 0, 0.22] }],
      halo: "#3b82f6",
    }),
  );
  png(art, "hero-shark.png", { transparent: true });
});

scenes.push(() => {
  const art = withGlow(
    render({
      width: 1100,
      height: 900,
      camera: { yaw: -0.5, pitch: 0.3 },
      fit: [0.06, 0.08, 0.94, 0.92],
      models: [
        { model: planet(), at: [8, -4, 0], turn: [0.3, -0.45, 0.3] },
        { model: rocket(), at: [-24, 8, 10], turn: [0, 0, 0.55], size: 0.9 },
      ],
      halo: "#a855f7",
      rim: "#c4a2ff",
      rim2: "#7fb2ff",
      rimDir: [-0.9, 0.3, -0.6],
    }),
  );
  png(art, "hero-planet.png", { transparent: true });
});

function card(name, seed, clouds, models, options) {
  const base = space(800, 450, seed, { clouds, calm: 0, density: 1200 });
  const top = withGlow(
    render({
      width: 800,
      height: 450,
      fit: options.fit ?? [0.4, 0.04, 0.96, 0.7],
      ...options,
      models,
    }),
  );
  png(over(base, top), name);
}

scenes.push(() =>
  card(
    "news-release.png",
    11,
    [
      { x: 0.25, y: 0.4, r: 0.5, color: "#2f5bff", power: 0.9 },
      { x: 0.85, y: 0.3, r: 0.4, color: "#f59e0b", power: 0.35 },
    ],
    [
      { model: trophy(), at: [10, 0, 0] },
      { model: shark(), at: [-26, 8, 4], turn: [0, 0, 0.3], size: 0.55 },
      { model: confetti(3, 26, [46, 30, 16]), at: [-6, 4, 0] },
    ],
    { camera: { yaw: 0.45, pitch: 0.3 }, halo: "#fbbf24", rim: "#ffd27f" },
  ),
);

scenes.push(() =>
  card(
    "news-mods.png",
    23,
    [
      { x: 0.7, y: 0.3, r: 0.5, color: "#2d4fd8", power: 0.95 },
      { x: 0.15, y: 0.8, r: 0.4, color: "#22d3ee", power: 0.4 },
    ],
    [{ model: mountain() }],
    { camera: { yaw: 0.6, pitch: 0.38 }, halo: "#60a5fa", rim: "#9cc6ff" },
  ),
);

scenes.push(() =>
  card(
    "news-packs.png",
    37,
    [
      { x: 0.3, y: 0.3, r: 0.45, color: "#db2777", power: 0.6 },
      { x: 0.8, y: 0.7, r: 0.45, color: "#7c3aed", power: 0.9 },
    ],
    [{ model: island() }],
    { camera: { yaw: -0.55, pitch: 0.36 }, halo: "#f472b6", rim: "#ffc2e6", rimDir: [-0.9, 0.25, -0.6] },
  ),
);

const only = process.argv[3];
for (const [index, scene] of scenes.entries()) if (only === undefined || Number(only) === index) scene();
