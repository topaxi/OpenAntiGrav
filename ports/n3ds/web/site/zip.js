// A ZIP with every entry stored as it is, built from Blobs so the browser may keep it on disk.

const table = new Uint32Array(256).map((_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

export function crc32(bytes) {
  let c = 0xffffffff;
  for (let i = 0; i < bytes.length; i++) c = table[(c ^ bytes[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function header(length, fields) {
  const out = new Uint8Array(length);
  const view = new DataView(out.buffer);
  for (const [at, size, value] of fields) {
    if (size === 2) view.setUint16(at, value, true);
    else view.setUint32(at, value, true);
  }
  return out;
}

export class Zip {
  constructor() {
    this.parts = [];
    this.central = [];
    this.offset = 0;
    this.entries = new Set();
  }

  // `name` ends in "/" for a folder, which then holds no bytes. A file written twice is kept once.
  add(name, bytes = new Uint8Array(0)) {
    if (this.entries.has(name)) return;
    this.entries.add(name);
    const label = new TextEncoder().encode(name);
    const crc = crc32(bytes);
    // 0x800: the name is UTF-8. The date is 1980-01-01, so a folder zips the same every time.
    const local = header(30, [[0, 4, 0x04034b50], [4, 2, 20], [6, 2, 0x800], [12, 2, 0x21],
      [14, 4, crc], [18, 4, bytes.length], [22, 4, bytes.length], [26, 2, label.length]]);
    const central = header(46, [[0, 4, 0x02014b50], [4, 2, 20], [6, 2, 20], [8, 2, 0x800],
      [14, 2, 0x21], [16, 4, crc], [20, 4, bytes.length], [24, 4, bytes.length],
      [28, 2, label.length], [38, 4, name.endsWith("/") ? 0x10 : 0], [42, 4, this.offset]]);
    this.parts.push(new Blob([local, label, bytes]));
    this.central.push(central, label);
    this.offset += local.length + label.length + bytes.length;
  }

  blob() {
    const size = this.central.reduce((sum, part) => sum + part.length, 0);
    const end = header(22, [[0, 4, 0x06054b50], [8, 2, this.entries.size], [10, 2, this.entries.size],
      [12, 4, size], [16, 4, this.offset]]);
    return new Blob([...this.parts, ...this.central, end], { type: "application/zip" });
  }
}
