import * as pdfjs from 'pdfjs-dist';
import workerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url';
import { mediaUrl } from '$lib/ipc';

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

const FIRST = 256 * 1024;
export const ASSETS = `${import.meta.env.BASE_URL}pdfjs/`;

export class ChangedError extends Error {}

/** Reads one part of the file. The core may answer with less than was asked for. */
async function part(url: string, begin: number, end: number, signal: AbortSignal) {
  const reply = await fetch(url, { headers: { Range: `bytes=${begin}-${end - 1}` }, signal });
  if (reply.status === 409) throw new ChangedError('Another program changed this file.');
  if (reply.status !== 206) throw new Error('This file can no longer be read.');
  const total = Number(reply.headers.get('Content-Range')?.split('/')[1]);
  return { bytes: new Uint8Array(await reply.arrayBuffer()), total };
}

export async function read(
  url: string,
  begin: number,
  end: number,
  signal: AbortSignal,
): Promise<Uint8Array<ArrayBuffer>> {
  const all = new Uint8Array(end - begin);
  for (let at = begin; at < end;) {
    const { bytes } = await part(url, at, end, signal);
    if (!bytes.length) throw new Error('This file ended too early.');
    all.set(bytes, at - begin);
    at += bytes.length;
  }
  return all;
}

/** Opens a PDF piece by piece, so that a large file is never held in memory as a whole. */
export async function openPdf(doc: string, onfail: (error: unknown) => void) {
  const url = mediaUrl(doc, 'file');
  const stop = new AbortController();
  const first = await part(url, 0, FIRST, stop.signal);
  const range = new pdfjs.PDFDataRangeTransport(first.total, first.bytes);
  range.requestDataRange = (begin, end) => {
    read(url, begin, Math.min(end, first.total), stop.signal).then(
      (bytes) => range.onDataRange(begin, bytes),
      (error) => {
        if (!stop.signal.aborted) onfail(error);
      },
    );
  };
  const task = pdfjs.getDocument({
    range,
    rangeChunkSize: 128 * 1024,
    disableAutoFetch: true,
    disableStream: true,
    enableXfa: false,
    maxImageSize: 100_000_000,
    // Both would hand pictures over as graphics memory, which piled up to several GB for scanned pages.
    isImageDecoderSupported: false,
    isOffscreenCanvasSupported: false,
    cMapUrl: `${ASSETS}cmaps/`,
    standardFontDataUrl: `${ASSETS}standard_fonts/`,
    wasmUrl: `${ASSETS}wasm/`,
    iccUrl: `${ASSETS}iccs/`,
    verbosity: pdfjs.VerbosityLevel.ERRORS,
  });
  return {
    task,
    close: () => {
      stop.abort();
      return task.destroy();
    },
  };
}
