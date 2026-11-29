import { deflateSync, inflateSync } from 'node:zlib';

const pngSignature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const crcTable = Uint32Array.from({ length: 256 }, (_, index) => {
  let value = index;
  for (let bit = 0; bit < 8; bit += 1) {
    value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
  }
  return value >>> 0;
});

function crc32(bytes) {
  let value = 0xffffffff;
  for (const byte of bytes) value = crcTable[(value ^ byte) & 0xff] ^ (value >>> 8);
  return (value ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data = Buffer.alloc(0)) {
  const name = Buffer.from(type, 'ascii');
  const checksumInput = Buffer.concat([name, data]);
  const chunk = Buffer.alloc(12 + data.length);
  chunk.writeUInt32BE(data.length, 0);
  name.copy(chunk, 4);
  data.copy(chunk, 8);
  chunk.writeUInt32BE(crc32(checksumInput), 8 + data.length);
  return chunk;
}

function pngHeader(width, height) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  header[9] = 6;
  return header;
}

export function createKnownPreviewPng(width, height, colors) {
  if (!Number.isSafeInteger(width) || width < 2 || width % 2 !== 0) {
    throw new Error('Known preview PNG width must be a positive even integer');
  }
  if (!Number.isSafeInteger(height) || height < 2 || height % 2 !== 0) {
    throw new Error('Known preview PNG height must be a positive even integer');
  }
  const quadrants = [colors.topLeft, colors.topRight, colors.bottomLeft, colors.bottomRight];
  if (quadrants.some((color) => !Array.isArray(color) || color.length !== 4)) {
    throw new Error('Known preview PNG colors must each have four RGBA channels');
  }

  const rowLength = 1 + width * 4;
  const pixels = Buffer.alloc(rowLength * height);
  for (let y = 0; y < height; y += 1) {
    const rowOffset = y * rowLength;
    const colorRow = y < height / 2 ? 0 : 2;
    for (let x = 0; x < width; x += 1) {
      const color = quadrants[colorRow + (x < width / 2 ? 0 : 1)];
      const offset = rowOffset + 1 + x * 4;
      pixels[offset] = color[0];
      pixels[offset + 1] = color[1];
      pixels[offset + 2] = color[2];
      pixels[offset + 3] = color[3];
    }
  }

  return Buffer.concat([
    pngSignature,
    pngChunk('IHDR', pngHeader(width, height)),
    pngChunk('IDAT', deflateSync(pixels)),
    pngChunk('IEND'),
  ]);
}

export function createOversizedPreviewPng(width, height) {
  return createKnownPreviewPng(width, height, {
    topLeft: [255, 0, 0, 255],
    topRight: [0, 255, 0, 255],
    bottomLeft: [0, 0, 255, 255],
    bottomRight: [255, 255, 0, 255],
  });
}

function paethPredictor(left, above, upperLeft) {
  const estimate = left + above - upperLeft;
  const leftDistance = Math.abs(estimate - left);
  const aboveDistance = Math.abs(estimate - above);
  const upperLeftDistance = Math.abs(estimate - upperLeft);
  if (leftDistance <= aboveDistance && leftDistance <= upperLeftDistance) return left;
  return aboveDistance <= upperLeftDistance ? above : upperLeft;
}

export function decodeRgbaPng(bytes) {
  if (!Buffer.isBuffer(bytes) || !bytes.subarray(0, pngSignature.length).equals(pngSignature)) {
    throw new Error('Screenshot is not a PNG');
  }
  let width;
  let height;
  let bitDepth;
  let colorType;
  let interlace;
  const compressed = [];
  for (let offset = pngSignature.length; offset + 12 <= bytes.length; ) {
    const length = bytes.readUInt32BE(offset);
    const type = bytes.toString('ascii', offset + 4, offset + 8);
    const dataStart = offset + 8;
    const dataEnd = dataStart + length;
    if (dataEnd + 4 > bytes.length) throw new Error(`PNG ${type} chunk is truncated`);
    const data = bytes.subarray(dataStart, dataEnd);
    if (type === 'IHDR') {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      bitDepth = data[8];
      colorType = data[9];
      interlace = data[12];
    } else if (type === 'IDAT') {
      compressed.push(data);
    } else if (type === 'IEND') {
      break;
    }
    offset = dataEnd + 4;
  }
  if (!width || !height || bitDepth !== 8 || ![2, 6].includes(colorType) || interlace !== 0) {
    throw new Error('Screenshot PNG uses an unsupported pixel format');
  }
  const channels = colorType === 6 ? 4 : 3;
  const stride = width * channels;
  const filtered = inflateSync(Buffer.concat(compressed));
  if (filtered.length !== (stride + 1) * height) {
    throw new Error('Screenshot PNG pixel data has an unexpected size');
  }
  const raw = Buffer.alloc(stride * height);
  let inputOffset = 0;
  for (let y = 0; y < height; y += 1) {
    const filter = filtered[inputOffset];
    inputOffset += 1;
    const rowOffset = y * stride;
    const aboveOffset = rowOffset - stride;
    for (let x = 0; x < stride; x += 1) {
      const source = filtered[inputOffset + x];
      const left = x >= channels ? raw[rowOffset + x - channels] : 0;
      const above = y > 0 ? raw[aboveOffset + x] : 0;
      const upperLeft = y > 0 && x >= channels ? raw[aboveOffset + x - channels] : 0;
      const predictor =
        filter === 0
          ? 0
          : filter === 1
            ? left
            : filter === 2
              ? above
              : filter === 3
                ? Math.floor((left + above) / 2)
                : filter === 4
                  ? paethPredictor(left, above, upperLeft)
                  : null;
      if (predictor === null) throw new Error(`Screenshot PNG uses unknown row filter ${filter}`);
      raw[rowOffset + x] = (source + predictor) & 0xff;
    }
    inputOffset += stride;
  }

  if (channels === 4) return { width, height, rgba: raw };
  const rgba = Buffer.alloc(width * height * 4);
  for (let source = 0, target = 0; source < raw.length; source += 3, target += 4) {
    rgba[target] = raw[source];
    rgba[target + 1] = raw[source + 1];
    rgba[target + 2] = raw[source + 2];
    rgba[target + 3] = 255;
  }
  return { width, height, rgba };
}

export function rgbaPixelAt(image, x, y) {
  if (!Number.isInteger(x) || !Number.isInteger(y) || x < 0 || y < 0) {
    throw new Error('PNG sample coordinates must be nonnegative integers');
  }
  if (x >= image.width || y >= image.height) {
    throw new Error(`PNG sample (${x}, ${y}) is outside ${image.width} × ${image.height}`);
  }
  const offset = (y * image.width + x) * 4;
  return [...image.rgba.subarray(offset, offset + 4)];
}
