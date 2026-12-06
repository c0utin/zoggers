import zlib from 'node:zlib';

// Precomputed CRC32 table for PNG chunk checksums
const CRC_TABLE = new Uint32Array(256);
for (let n = 0; n < 256; n++) {
  let c = n;
  for (let k = 0; k < 8; k++) {
    c = (c & 1) ? (0xedb88320 ^ (c >>> 1)) : (c >>> 1);
  }
  CRC_TABLE[n] = c >>> 0;
}

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

function makeChunk(type, data) {
  const typeBuf = Buffer.from(type, 'ascii');
  const lenBuf = Buffer.alloc(4);
  lenBuf.writeUInt32BE(data.length, 0);
  const body = Buffer.concat([typeBuf, data]);
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(body), 0);
  return Buffer.concat([lenBuf, body, crcBuf]);
}

/**
 * Encode an RGBA Uint8Array/Buffer (width * height * 4) into a valid 8-bit RGBA PNG Buffer.
 */
export function encodePNG(width, height, rgba) {
  if (rgba.length !== width * height * 4) {
    throw new Error(`Expected ${width * height * 4} RGBA bytes, got ${rgba.length}`);
  }
  const signature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);

  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // color type: RGBA
  ihdr[10] = 0; // compression
  ihdr[11] = 0; // filter
  ihdr[12] = 0; // interlace

  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    const rowStart = y * (stride + 1);
    raw[rowStart] = 0; // filter type 0 (None)
    const srcStart = y * stride;
    for (let i = 0; i < stride; i++) {
      raw[rowStart + 1 + i] = rgba[srcStart + i];
    }
  }

  const compressed = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([
    signature,
    makeChunk('IHDR', ihdr),
    makeChunk('IDAT', compressed),
    makeChunk('IEND', Buffer.alloc(0)),
  ]);
}

/**
 * Decode an 8-bit RGBA or RGB PNG Buffer (supports filter types 0-4).
 */
export function decodePNG(buffer) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  if (!buffer.subarray(0, 8).equals(sig)) {
    throw new Error('Invalid PNG signature');
  }
  let offset = 8;
  let width = 0;
  let height = 0;
  let bitDepth = 0;
  let colorType = 0;
  const idatChunks = [];

  while (offset < buffer.length) {
    const len = buffer.readUInt32BE(offset);
    const type = buffer.toString('ascii', offset + 4, offset + 8);
    const data = buffer.subarray(offset + 8, offset + 8 + len);
    offset += 12 + len;

    if (type === 'IHDR') {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      bitDepth = data[8];
      colorType = data[9];
    } else if (type === 'IDAT') {
      idatChunks.push(data);
    } else if (type === 'IEND') {
      break;
    }
  }

  if (bitDepth !== 8 || (colorType !== 6 && colorType !== 2)) {
    throw new Error(`Unsupported PNG format: bitDepth=${bitDepth}, colorType=${colorType}`);
  }
  const bpp = colorType === 6 ? 4 : 3;
  const stride = width * bpp;
  const inflated = zlib.inflateSync(Buffer.concat(idatChunks));
  const recon = new Uint8Array(height * stride);

  const paeth = (a, b, c) => {
    const p = a + b - c;
    const pa = Math.abs(p - a);
    const pb = Math.abs(p - b);
    const pc = Math.abs(p - c);
    return pa <= pb && pa <= pc ? a : (pb <= pc ? b : c);
  };

  for (let y = 0; y < height; y++) {
    const filter = inflated[y * (stride + 1)];
    const rowIn = y * (stride + 1) + 1;
    const rowOut = y * stride;
    for (let x = 0; x < stride; x++) {
      const rawVal = inflated[rowIn + x];
      const left = x >= bpp ? recon[rowOut + x - bpp] : 0;
      const up = y > 0 ? recon[rowOut - stride + x] : 0;
      const upLeft = (x >= bpp && y > 0) ? recon[rowOut - stride + x - bpp] : 0;
      let val = rawVal;
      if (filter === 1) val = (rawVal + left) & 0xff;
      else if (filter === 2) val = (rawVal + up) & 0xff;
      else if (filter === 3) val = (rawVal + ((left + up) >> 1)) & 0xff;
      else if (filter === 4) val = (rawVal + paeth(left, up, upLeft)) & 0xff;
      recon[rowOut + x] = val;
    }
  }

  if (colorType === 6) {
    return { width, height, rgba: recon };
  }
  const rgba = new Uint8Array(width * height * 4);
  for (let i = 0, j = 0; i < recon.length; i += 3, j += 4) {
    rgba[j] = recon[i];
    rgba[j + 1] = recon[i + 1];
    rgba[j + 2] = recon[i + 2];
    rgba[j + 3] = 255;
  }
  return { width, height, rgba };
}

/**
 * Nearest-neighbor integer upscale for crisp pixel-art previews.
 */
export function upscaleNearest(width, height, rgba, scale) {
  const s = Math.max(1, Math.floor(scale));
  const outW = width * s;
  const outH = height * s;
  const out = new Uint8Array(outW * outH * 4);
  for (let y = 0; y < outH; y++) {
    const sy = Math.floor(y / s);
    for (let x = 0; x < outW; x++) {
      const sx = Math.floor(x / s);
      const srcIdx = (sy * width + sx) * 4;
      const dstIdx = (y * outW + x) * 4;
      out[dstIdx] = rgba[srcIdx];
      out[dstIdx + 1] = rgba[srcIdx + 1];
      out[dstIdx + 2] = rgba[srcIdx + 2];
      out[dstIdx + 3] = rgba[srcIdx + 3];
    }
  }
  return { width: outW, height: outH, rgba: out };
}

/**
 * Pack an array of equal-sized RGBA frames into a spritesheet grid + AutoSprite-style JSON atlas.
 */
export function packSpritesheet(frames, { cols = frames.length, name = 'sprite', fps = 8, loop = true } = {}) {
  if (!frames.length) throw new Error('At least one frame is required');
  const fw = frames[0].width;
  const fh = frames[0].height;
  const actualCols = Math.max(1, Math.min(cols, frames.length));
  const rows = Math.ceil(frames.length / actualCols);
  const sheetW = actualCols * fw;
  const sheetH = rows * fh;
  const rgba = new Uint8Array(sheetW * sheetH * 4);

  const frameMeta = [];
  frames.forEach((frame, idx) => {
    const col = idx % actualCols;
    const row = Math.floor(idx / actualCols);
    const ox = col * fw;
    const oy = row * fh;
    for (let y = 0; y < fh; y++) {
      for (let x = 0; x < fw; x++) {
        const sIdx = (y * fw + x) * 4;
        const dIdx = ((oy + y) * sheetW + (ox + x)) * 4;
        rgba[dIdx] = frame.rgba[sIdx];
        rgba[dIdx + 1] = frame.rgba[sIdx + 1];
        rgba[dIdx + 2] = frame.rgba[sIdx + 2];
        rgba[dIdx + 3] = frame.rgba[sIdx + 3];
      }
    }
    frameMeta.push({
      index: idx,
      name: `${name}_${String(idx).padStart(2, '0')}`,
      x: ox,
      y: oy,
      w: fw,
      h: fh,
      durationMs: Math.round(1000 / fps),
    });
  });

  return {
    width: sheetW,
    height: sheetH,
    rgba,
    png: encodePNG(sheetW, sheetH, rgba),
    atlas: {
      name,
      frameWidth: fw,
      frameHeight: fh,
      columns: actualCols,
      rows,
      frameCount: frames.length,
      fps,
      loop,
      origin: { x: Math.floor(fw / 2), y: fh },
      frames: frameMeta,
    },
  };
}
