import { createHash } from 'node:crypto';

/** RC4, which old protected files use. Node's own version is switched off. */
function rc4(key, data) {
  const s = Uint8Array.from({ length: 256 }, (_, i) => i);
  for (let i = 0, j = 0; i < 256; i++) {
    j = (j + s[i] + key[i % key.length]) & 255;
    [s[i], s[j]] = [s[j], s[i]];
  }
  let i = 0;
  let j = 0;
  return Buffer.from(data).map((byte) => {
    i = (i + 1) & 255;
    j = (j + s[i]) & 255;
    [s[i], s[j]] = [s[j], s[i]];
    return byte ^ s[(s[i] + s[j]) & 255];
  });
}
const md5 = (...parts) => createHash('md5').update(Buffer.concat(parts)).digest();
const PAD = Buffer.from('28BF4E5E4E758A4164004E56FFFA01082E2E00B6D0683E802F0CA9FE6453697A', 'hex');

/**
 * Makes a PDF. Each page has `text`, and may have `size`, `rotate`, `link` (a web address) and
 * `jump` (a page number). `scan` is a JPEG that fills every page, stored once for each. Headings point to the pages with the same place in the list.
 */
export function makePdf({ pages, headings = [], password, filler = 0, scan }) {
  const objects = [];
  const add = (body, stream) => objects.push({ body, stream });
  const kids = pages.map((_, i) => `${4 + i * 2} 0 R`);
  const outline = 4 + pages.length * 2;
  add(`<</Type/Catalog/Pages 2 0 R${headings.length ? `/Outlines ${outline} 0 R` : ''}>>`);
  // Many pages hang on a tree, as in real files; a flat list would make readers visit each of them.
  const GROUP = 25;
  const groups = pages.length > GROUP ? Math.ceil(pages.length / GROUP) : 0;
  const groupAt = outline + (headings.length ? headings.length + 1 : 0);
  const scanAt = groupAt + groups;
  const top = groups ? Array.from({ length: groups }, (_, i) => `${groupAt + i} 0 R`) : kids;
  add(`<</Type/Pages/Kids[${top.join(' ')}]/Count ${pages.length}>>`);
  add('<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>');
  pages.forEach((page, i) => {
    const [w, h] = page.size ?? [595, 842];
    const notes = [];
    const box = '/Rect[60 700 300 740]/Border[0 0 0]';
    if (page.link) notes.push(`<</Type/Annot/Subtype/Link${box}/A<</S/URI/URI(${page.link})>>>>`);
    if (page.jump) notes.push(`<</Type/Annot/Subtype/Link${box}/Dest[${kids[page.jump - 1]}/Fit]>>`);
    add(
      `<</Type/Page/Parent ${groups ? groupAt + Math.floor(i / GROUP) : 2} 0 R/MediaBox[0 0 ${w} ${h}]/Rotate ${page.rotate ?? 0}/Contents ${5 + i * 2} 0 R` +
        `/Resources<</Font<</F 3 0 R>>${scan ? `/XObject<</I ${scanAt + i} 0 R>>` : ''}>>/Annots[${notes.join('')}]>>`,
    );
    const lines = page.text.split('\n').map((line) => `(${line}) Tj T*`);
    const picture = scan ? `q ${w} 0 0 ${h} 0 0 cm /I Do Q ` : '';
    add(
      '',
      Buffer.from(
        `${picture}BT /F 24 Tf 30 TL 60 ${h - 132} Td ${lines.join(' ')} ET\n${' '.repeat(filler)}`,
      ),
    );
  });
  if (headings.length) {
    const at = (i) => `${outline + 1 + i} 0 R`;
    add(`<</First ${at(0)}/Last ${at(headings.length - 1)}/Count ${headings.length}>>`);
    headings.forEach((title, i) =>
      add(
        `<</Title(${title})/Parent ${outline} 0 R/Dest[${kids[i]}/Fit]` +
          `${i ? `/Prev ${at(i - 1)}` : ''}${i < headings.length - 1 ? `/Next ${at(i + 1)}` : ''}>>`,
      ),
    );
  }
  for (let i = 0; i < groups; i++) {
    const part = kids.slice(i * GROUP, (i + 1) * GROUP);
    add(`<</Type/Pages/Parent 2 0 R/Kids[${part.join(' ')}]/Count ${part.length}>>`);
  }
  if (scan) {
    const { width, height, data } = scan;
    const kind = `/Type/XObject/Subtype/Image/Width ${width}/Height ${height}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode`;
    pages.forEach(() => add(kind, data));
  }
  let trailer = '';
  let encrypt = (data) => data;
  if (password) {
    const id = md5(Buffer.from('test'));
    const padded = Buffer.concat([Buffer.from(password), PAD]).subarray(0, 32);
    const owner = rc4(md5(padded).subarray(0, 5), padded);
    const rights = Buffer.from([0xfc, 0xff, 0xff, 0xff]);
    const key = md5(padded, owner, rights, id).subarray(0, 5);
    const user = rc4(key, PAD);
    encrypt = (data, number) => rc4(md5(key, Buffer.from([number, 0, 0, 0, 0])).subarray(0, 10), data);
    add(`<</Filter/Standard/V 1/R 2/P -4/O<${owner.toString('hex')}>/U<${user.toString('hex')}>>>`);
    trailer = `/Encrypt ${objects.length} 0 R/ID[<${id.toString('hex')}><${id.toString('hex')}>]`;
  }
  const out = [Buffer.from('%PDF-1.4\n')];
  let length = out[0].length;
  const push = (data) => {
    out.push(data);
    length += data.length;
  };
  const places = objects.map(({ body, stream }, i) => {
    const place = length;
    push(Buffer.from(`${i + 1} 0 obj\n`));
    if (stream) {
      push(Buffer.from(`<<${body}/Length ${stream.length}>>\nstream\n`));
      push(encrypt(stream, i + 1));
      push(Buffer.from('\nendstream'));
    } else push(Buffer.from(body));
    push(Buffer.from('\nendobj\n'));
    return place;
  });
  const start = length;
  push(
    Buffer.from(
      `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n` +
        places.map((p) => `${String(p).padStart(10, '0')} 00000 n \n`).join('') +
        `trailer\n<</Size ${objects.length + 1}/Root 1 0 R${trailer}>>\nstartxref\n${start}\n%%EOF\n`,
    ),
  );
  return Buffer.concat(out);
}
