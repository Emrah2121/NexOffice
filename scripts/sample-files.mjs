// Makes documents of a known size for measurements and tests, without another program.
import { crc32, deflateRawSync } from 'node:zlib';

/** Packs files into a ZIP. */
export function zip(files) {
  const parts = [];
  const list = [];
  let at = 0;
  for (const [name, content] of Object.entries(files)) {
    const data = Buffer.from(content);
    const packed = deflateRawSync(data);
    const path = Buffer.from(name);
    const head = Buffer.alloc(26);
    head.writeUInt16LE(20, 0);
    head.writeUInt16LE(0x800, 2);
    head.writeUInt16LE(8, 4);
    head.writeUInt16LE(0x5a21, 8);
    head.writeUInt32LE(crc32(data), 10);
    head.writeUInt32LE(packed.length, 14);
    head.writeUInt32LE(data.length, 18);
    head.writeUInt16LE(path.length, 22);
    parts.push(Buffer.from('PK\x03\x04'), head, path, packed);
    const more = Buffer.alloc(14);
    more.writeUInt32LE(at, 10);
    list.push(Buffer.from('PK\x01\x02'), Buffer.from([20, 0]), head, more, path);
    at += 30 + path.length + packed.length;
  }
  const directory = Buffer.concat(list);
  const count = Object.keys(files).length;
  const end = Buffer.alloc(22);
  end.write('PK\x05\x06');
  end.writeUInt16LE(count, 8);
  end.writeUInt16LE(count, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(at, 16);
  return Buffer.concat([...parts, directory, end]);
}

const XML = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>';
const REL = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships';
const relations = (items) =>
  `${XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${items
    .map(([id, kind, target]) => `<Relationship Id="${id}" Type="${REL}/${kind}" Target="${target}"/>`)
    .join('')}</Relationships>`;
const types = (items) =>
  `${XML}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>${items
    .map(([part, type]) => `<Override PartName="${part}" ContentType="${type}"/>`)
    .join('')}</Types>`;

const SENTENCE = 'The quick brown fox jumps over the lazy dog while the office quietly saves its work. ';

/** A text document. Twelve paragraphs of this kind fill about one page. */
export function docx(paragraphs) {
  let body = '';
  for (let i = 0; i < paragraphs; i++) {
    const bold = i % 3 === 0 ? '<w:rPr><w:b/></w:rPr>' : '';
    body += `<w:p><w:r>${bold}<w:t xml:space="preserve">${i + 1}. ${SENTENCE}</w:t></w:r><w:r><w:t>${SENTENCE.repeat(2).trim()}</w:t></w:r></w:p>`;
  }
  const word = 'application/vnd.openxmlformats-officedocument.wordprocessingml';
  return zip({
    '[Content_Types].xml': types([['/word/document.xml', `${word}.document.main+xml`]]),
    '_rels/.rels': relations([['rId1', 'officeDocument', 'word/document.xml']]),
    'word/document.xml': `${XML}<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>${body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>`,
  });
}

/** A workbook with numbers and, in the last column, a sum for each row. */
export function xlsx(rows, columns) {
  const name = (i) =>
    (i < 26 ? '' : String.fromCharCode(64 + Math.floor(i / 26))) + String.fromCharCode(65 + (i % 26));
  let data = '';
  for (let r = 1; r <= rows; r++) {
    data += `<row r="${r}">`;
    let sum = 0;
    for (let c = 0; c < columns - 1; c++) {
      const value = (r * 7 + c * 13) % 1000;
      sum += value;
      data += `<c r="${name(c)}${r}"><v>${value}</v></c>`;
    }
    data += `<c r="${name(columns - 1)}${r}"><f>SUM(A${r}:${name(columns - 2)}${r})</f><v>${sum}</v></c></row>`;
  }
  const main = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main';
  const kind = 'application/vnd.openxmlformats-officedocument.spreadsheetml';
  return zip({
    '[Content_Types].xml': types([
      ['/xl/workbook.xml', `${kind}.sheet.main+xml`],
      ['/xl/worksheets/sheet1.xml', `${kind}.worksheet+xml`],
    ]),
    '_rels/.rels': relations([['rId1', 'officeDocument', 'xl/workbook.xml']]),
    'xl/workbook.xml': `${XML}<workbook xmlns="${main}" xmlns:r="${REL}"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>`,
    'xl/_rels/workbook.xml.rels': relations([['rId1', 'worksheet', 'worksheets/sheet1.xml']]),
    'xl/worksheets/sheet1.xml': `${XML}<worksheet xmlns="${main}"><sheetData>${data}</sheetData></worksheet>`,
  });
}
