import { gzipSync } from 'node:zlib';

export const ARCHIVE_PREVIEW_BASIC_ENTRIES = [
  { name: 'empty folder/', directory: true },
  { name: 'Project/', directory: true },
  { name: 'Project/nested Ω.txt', contents: 'nested archive payload Ω\n' },
  { name: 'Read Me # 17%.txt', contents: 'outer archive payload\n' },
];
export const ARCHIVE_PREVIEW_SECOND_ENTRIES = [
  { name: 'second-only.txt', contents: 'second archive bytes\n' },
];
export const ARCHIVE_PREVIEW_COMPOUND_ENTRIES = [
  { name: 'Compound Folder/', directory: true },
  { name: 'Compound Folder/compound.txt', contents: 'compound archive bytes\n' },
];
export const ARCHIVE_PREVIEW_WATCH_BEFORE = [
  { name: 'before-refresh.txt', contents: 'before watcher refresh\n' },
];
export const ARCHIVE_PREVIEW_WATCH_AFTER = [
  { name: 'after-refresh.txt', contents: 'after watcher refresh Ω\n' },
];

export function archivePreviewManyEntries() {
  return Array.from({ length: 105 }, (_, index) => ({
    name: `member-${String(index).padStart(3, '0')}.txt`,
    contents: `payload-${String(index).padStart(3, '0')}\n`,
  }));
}

const CRC_TABLE = Uint32Array.from({ length: 256 }, (_, value) => {
  let crc = value;
  for (let bit = 0; bit < 8; bit += 1) {
    crc = crc & 1 ? (crc >>> 1) ^ 0xedb88320 : crc >>> 1;
  }
  return crc >>> 0;
});

function crc32(bytes) {
  let crc = 0xffffffff;
  for (const byte of bytes) crc = CRC_TABLE[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

function archiveEntryBytes(entry) {
  const name = Buffer.from(entry.name, 'utf8');
  const directory = entry.directory === true || entry.name.endsWith('/');
  const bytes = directory ? Buffer.alloc(0) : Buffer.from(entry.contents ?? '');
  if (name.length === 0 || name.length > 0xffff) {
    throw new Error(`Archive fixture entry name has invalid UTF-8 length: ${entry.name}`);
  }
  return { name, bytes, directory, crc: crc32(bytes) };
}

export function createStoredZip(entries) {
  const localRecords = [];
  const centralRecords = [];
  let offset = 0;
  for (const source of entries) {
    const entry = archiveEntryBytes(source);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0x0800, 6);
    local.writeUInt16LE(0, 8);
    local.writeUInt16LE(0, 10);
    local.writeUInt16LE(0x0021, 12);
    local.writeUInt32LE(entry.crc, 14);
    local.writeUInt32LE(entry.bytes.length, 18);
    local.writeUInt32LE(entry.bytes.length, 22);
    local.writeUInt16LE(entry.name.length, 26);
    local.writeUInt16LE(0, 28);
    localRecords.push(local, entry.name, entry.bytes);

    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50, 0);
    central.writeUInt16LE(20, 4);
    central.writeUInt16LE(20, 6);
    central.writeUInt16LE(0x0800, 8);
    central.writeUInt16LE(0, 10);
    central.writeUInt16LE(0, 12);
    central.writeUInt16LE(0x0021, 14);
    central.writeUInt32LE(entry.crc, 16);
    central.writeUInt32LE(entry.bytes.length, 20);
    central.writeUInt32LE(entry.bytes.length, 24);
    central.writeUInt16LE(entry.name.length, 28);
    central.writeUInt16LE(0, 30);
    central.writeUInt16LE(0, 32);
    central.writeUInt16LE(0, 34);
    central.writeUInt16LE(0, 36);
    central.writeUInt32LE(entry.directory ? 0x10 : 0, 38);
    central.writeUInt32LE(offset, 42);
    centralRecords.push(central, entry.name);
    offset += local.length + entry.name.length + entry.bytes.length;
  }

  const centralDirectory = Buffer.concat(centralRecords);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(0, 4);
  end.writeUInt16LE(0, 6);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(centralDirectory.length, 12);
  end.writeUInt32LE(offset, 16);
  end.writeUInt16LE(0, 20);
  return Buffer.concat([...localRecords, centralDirectory, end]);
}

function tarOctal(header, offset, length, value) {
  const encoded = value.toString(8).padStart(length - 1, '0');
  if (encoded.length > length - 1) throw new Error('Tar fixture field is too large');
  header.write(`${encoded}\0`, offset, length, 'ascii');
}

function tarHeader(entry) {
  const name = entry.name.replace(/\/$/, '');
  const nameBytes = Buffer.from(name, 'utf8');
  if (nameBytes.length === 0 || nameBytes.length > 100) {
    throw new Error(`Tar fixture entry name must fit the USTAR name field: ${entry.name}`);
  }
  const directory = entry.directory === true || entry.name.endsWith('/');
  const bytes = directory ? Buffer.alloc(0) : Buffer.from(entry.contents ?? '');
  const header = Buffer.alloc(512);
  nameBytes.copy(header, 0);
  tarOctal(header, 100, 8, directory ? 0o755 : 0o644);
  tarOctal(header, 108, 8, 0);
  tarOctal(header, 116, 8, 0);
  tarOctal(header, 124, 12, bytes.length);
  tarOctal(header, 136, 12, 0);
  header.fill(0x20, 148, 156);
  header[156] = directory ? 0x35 : 0x30;
  header.write('ustar\0', 257, 6, 'ascii');
  header.write('00', 263, 2, 'ascii');
  const checksum = header.reduce((sum, byte) => sum + byte, 0);
  header.write(`${checksum.toString(8).padStart(6, '0')}\0 `, 148, 8, 'ascii');
  return { header, bytes };
}

export function createTarGzip(entries) {
  const records = [];
  for (const entry of entries) {
    const { header, bytes } = tarHeader(entry);
    records.push(header, bytes);
    const padding = (512 - (bytes.length % 512)) % 512;
    if (padding > 0) records.push(Buffer.alloc(padding));
  }
  records.push(Buffer.alloc(1024));
  return gzipSync(Buffer.concat(records), { level: 9, mtime: 0 });
}
