// Makes the icon files of Speed Tasks from one set of shapes. The app draws the same ones, in tools.rs.
// Run: node brand/build-brand.mjs   (needs nothing installed except Node)
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { crc32, deflateSync } from 'node:zlib';

const here = dirname(fileURLToPath(import.meta.url));
const save = (name, data) => writeFileSync(join(here, name), data);

const YELLOW = '#FFC61A';
const BLUE = '#1466F0';

// ---------- The key, on a 512 square. ----------
// Straight edges sit on multiples of 32, so they land on whole pixels at 16 px.
// Each corner is x, y, roundness.
const KEY = [[32, 32, 52], [480, 32, 52], [480, 480, 52], [128, 480, 52], [128, 256, 32], [32, 256, 52]];
const PULSE = [[176, 232], [252, 232], [292, 128], [348, 352], [380, 280], [436, 280], [436, 326], [410, 326], [342, 440], [286, 256], [280, 278], [176, 278]];

const corners = KEY.map(([x, y, r], i) => {
  const [px, py] = KEY.at(i - 1);
  const [nx, ny] = KEY[(i + 1) % KEY.length];
  const dirIn = [Math.sign(x - px), Math.sign(y - py)];
  const dirOut = [Math.sign(nx - x), Math.sign(ny - y)];
  const start = [x - dirIn[0] * r, y - dirIn[1] * r];
  const end = [x + dirOut[0] * r, y + dirOut[1] * r];
  const centre = [start[0] + dirOut[0] * r, start[1] + dirOut[1] * r];
  const sweep = dirIn[0] * dirOut[1] - dirIn[1] * dirOut[0] > 0 ? 1 : 0;
  return { r, dirIn, dirOut, start, end, centre, sweep };
});

const keyPath = corners.map((c, i) => `${i ? 'L' : 'M'}${c.start.join(' ')}A${c.r} ${c.r} 0 0 ${c.sweep} ${c.end.join(' ')}`).join('') + 'Z';
const pulsePath = 'M' + PULSE.map((p) => p.join(' ')).join('L') + 'Z';

const icon = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" role="img" aria-label="Speed Tasks"><path fill="${YELLOW}" d="${keyPath}"/><path fill="${BLUE}" d="${pulsePath}"/></svg>\n`;

// ---------- Turn the icon into pixels ----------
const keyPoints = corners.flatMap((c) => Array.from({ length: 17 }, (_, i) => {
  const a = (i / 16) * Math.PI / 2;
  return [0, 1].map((k) => c.centre[k] - c.dirOut[k] * c.r * Math.cos(a) + c.dirIn[k] * c.r * Math.sin(a));
}));

// How much of each pixel a shape fills (0 to 1). Works row by row: find where the
// shape's edges cross the row, then fill between each pair of crossings.
function coverage(points, size) {
  const rows = 16; // thin rows checked inside every pixel row
  const fill = new Float64Array(size * size);
  for (let r = 0; r < size * rows; r++) {
    const y = ((r + 0.5) / rows) * (512 / size);
    const cross = [];
    for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
      const [ax, ay] = points[i];
      const [bx, by] = points[j];
      if (ay > y !== by > y) cross.push((((bx - ax) * (y - ay)) / (by - ay) + ax) * (size / 512));
    }
    cross.sort((p, q) => p - q);
    const start = Math.floor(r / rows) * size;
    for (let c = 0; c < cross.length; c += 2) {
      const [from, to] = [cross[c], cross[c + 1]];
      for (let x = Math.floor(from); x < Math.min(size, Math.ceil(to)); x++) {
        fill[start + x] += (Math.min(to, x + 1) - Math.max(from, x)) / rows;
      }
    }
  }
  return fill;
}
function chunk(type, data) {
  const body = Buffer.concat([Buffer.from(type, 'latin1'), data]);
  const b = Buffer.alloc(body.length + 8);
  b.writeUInt32BE(data.length, 0);
  body.copy(b, 4);
  b.writeUInt32BE(crc32(body), body.length + 4);
  return b;
}

function png(size) {
  const key = coverage(keyPoints, size);
  const pulse = coverage(PULSE, size);
  const [under, over] = [YELLOW, BLUE].map((c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)));
  const rows = Buffer.alloc(size * (size * 4 + 1));
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const p = y * size + x;
      const at = p * 4 + y + 1;
      const part = key[p] ? Math.min(1, pulse[p] / key[p]) : 0;
      under.forEach((v, i) => { rows[at + i] = Math.round(v + (over[i] - v) * part); });
      rows[at + 3] = Math.round(Math.min(1, key[p]) * 255);
    }
  }
  const head = Buffer.alloc(13);
  head.writeUInt32BE(size, 0);
  head.writeUInt32BE(size, 4);
  head.set([8, 6, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', deflateSync(rows, { level: 9 })), chunk('IEND', Buffer.alloc(0))]);
}

function ico(images) {
  const head = Buffer.alloc(6 + images.length * 16);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(images.length, 4);
  let offset = head.length;
  images.forEach(({ size, data }, i) => {
    const at = 6 + i * 16;
    head[at] = head[at + 1] = size === 256 ? 0 : size;
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(data.length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += data.length;
  });
  return Buffer.concat([head, ...images.map((i) => i.data)]);
}

const images = [16, 20, 24, 32, 40, 48, 64, 128, 256].map((size) => ({ size, data: png(size) }));
save('icon.svg', icon);
save('icon.ico', ico(images));
save('icon-256.png', png(256));
console.log('Made icon.svg, icon.ico, icon-256.png');
