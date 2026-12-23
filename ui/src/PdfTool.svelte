<script lang="ts">
  import { convertFileSrc, invoke } from '@tauri-apps/api/core';
  import * as pdfjs from 'pdfjs-dist';
  import workerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url';
  import { PDFDocument, degrees, rgb } from 'pdf-lib';
  import QRCode from 'qrcode';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { onMount } from 'svelte';
  import ColorPicker from './components/ColorPicker.svelte';

  pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

  type Kind = 'sign' | 'image' | 'qr' | 'text' | 'white' | 'mark' | 'edit';
  /** Kotak warna (tanpa gambar): penutup putih dan stabilo. */
  const RECT_KINDS: Kind[] = ['white', 'mark'];
  interface Item {
    id: number;
    page: number;
    kind: Kind;
    /** Posisi/ukuran dalam piksel tampilan relatif terhadap halaman. */
    x: number;
    y: number;
    w: number;
    h: number;
    src: string;
    /** Warna kotak (stabilo) atau teks (edit). */
    color?: string;
    /** Transparansi stabilo (0.1–0.9). */
    opacity?: number;
    /** Edit teks: area teks asli yang ditutup putih. */
    cover?: { w: number; h: number };
    text?: string;
    font?: { px: number; family: string; bold: boolean; italic: boolean };
    /** Ukuran gambar teks pengganti (piksel tampilan). */
    textW?: number;
    textH?: number;
    editing?: boolean;
  }
  /** Potongan teks asli PDF dalam piksel tampilan (dari pdf.js). */
  interface TextBox {
    str: string;
    x: number;
    y: number;
    w: number;
    h: number;
    px: number;
    family: string;
  }
  interface Page {
    width: number;
    height: number;
    /** Lebar halaman asli dalam point PDF. */
    pt: number;
  }

  const FONTS = ['Segoe UI', 'Arial', 'Calibri', 'Times New Roman', 'Georgia', 'Cambria', 'Verdana', 'Courier New', 'Segoe Script', 'Comic Sans MS'];
  let textFont = $state('Segoe UI');
  let textSize = $state(14);
  let textBold = $state(false);
  let textItalic = $state(false);
  let brush = $state(5);
  /** Palet tinta/teks dan stabilo; warna lain lewat pemilih warna kustom. */
  const PALETTE = ['#111111', '#4b5563', '#1a3fbf', '#0ea5e9', '#16a34a', '#b00020', '#ea580c', '#7c3aed', '#db2777', '#a16207'];
  const MARK_PALETTE = ['#ffe61a', '#86efac', '#f9a8d4', '#93c5fd', '#fdba74', '#c4b5fd'];
  let markColor = $state('#ffe61a');
  let markOpacity = $state(0.4);
  let textMap: TextBox[][] = [];

  // ---------------------------------------------------------- undo / redo
  interface Snapshot {
    items: Item[];
    bytes: ArrayBuffer | null;
  }
  let undoStack = $state<Snapshot[]>([]);
  let redoStack = $state<Snapshot[]>([]);

  function snapshot(): Snapshot {
    return { items: JSON.parse(JSON.stringify(items.map((i) => ({ ...i, editing: false })))), bytes };
  }

  /** Simpan keadaan sebelum perubahan agar bisa di-undo. */
  function remember() {
    undoStack = [...undoStack.slice(-49), snapshot()];
    redoStack = [];
  }

  async function restore(s: Snapshot) {
    const pagesChanged = s.bytes !== bytes;
    items = s.items;
    selected = null;
    if (pagesChanged) {
      bytes = s.bytes;
      await render();
    }
  }

  async function undo() {
    const prev = undoStack.at(-1);
    if (!prev) return;
    undoStack = undoStack.slice(0, -1);
    redoStack = [...redoStack, snapshot()];
    await restore(prev);
  }

  async function redo() {
    const next = redoStack.at(-1);
    if (!next) return;
    redoStack = redoStack.slice(0, -1);
    undoStack = [...undoStack, snapshot()];
    await restore(next);
  }

  let path = $state<string | null>(null);
  let fileName = $state('');
  let bytes: ArrayBuffer | null = null;
  let pages = $state<Page[]>([]);
  let items = $state<Item[]>([]);
  let selected = $state<number | null>(null);
  let activePage = $state(0);
  let busy = $state('');
  let message = $state('');
  let modal = $state<null | 'sign' | 'qr' | 'text'>(null);
  let qrText = $state('');
  let noteText = $state('');
  let inkColor = $state('#111111');
  let canvases: HTMLCanvasElement[] = $state([]);
  let pad = $state<HTMLCanvasElement | null>(null);
  let nextId = 1;
  const DISPLAY_WIDTH = 760;

  // ------------------------------------------------------------ buka & tampilkan

  async function openPdf() {
    const picked = await invoke<string | null>('pdf_pick', { kind: 'pdf' }).catch((e) => ((message = String(e)), null));
    if (picked) await loadPdf(picked);
  }

  let dragging = $state(false);

  onMount(() => {
    const un = getCurrentWebview().onDragDropEvent(async (e) => {
      const t = e.payload.type;
      if (t === 'enter' || t === 'over') dragging = true;
      else if (t === 'leave') dragging = false;
      else if (t === 'drop') {
        dragging = false;
        const file = e.payload.paths.find((p) => p.toLowerCase().endsWith('.pdf'));
        if (!file) return void (message = 'Gagal: hanya file PDF');
        const ok = await invoke('pdf_allow', { path: file }).then(() => true).catch((err) => ((message = `Gagal: ${err}`), false));
        if (ok) await loadPdf(file);
      }
    });
    return () => void un.then((f) => f());
  });

  async function loadPdf(picked: string) {
    busy = 'Membuka…';
    message = '';
    try {
      const res = await fetch(convertFileSrc(picked));
      bytes = await res.arrayBuffer();
      path = picked;
      fileName = picked.split(/[\\/]/).pop() ?? 'dokumen.pdf';
      items = [];
      selected = null;
      activePage = 0;
      undoStack = [];
      redoStack = [];
      await render();
    } catch (e) {
      message = `Gagal: ${e}`;
    } finally {
      busy = '';
    }
  }

  /** Gambar ulang semua halaman dari `bytes` (setelah membuka atau mengatur halaman). */
  async function render() {
    if (!bytes) return;
    {
      const doc = await pdfjs.getDocument({ data: bytes.slice(0) }).promise;
      const list: Page[] = [];
      for (let i = 1; i <= doc.numPages; i++) {
        const page = await doc.getPage(i);
        const vp = page.getViewport({ scale: 1 });
        const scale = DISPLAY_WIDTH / vp.width;
        list.push({ width: DISPLAY_WIDTH, height: vp.height * scale, pt: vp.width });
      }
      pages = list;
      // Tunggu kanvas dirender, lalu gambar halaman.
      await new Promise((r) => requestAnimationFrame(r));
      for (let i = 1; i <= doc.numPages; i++) {
        const page = await doc.getPage(i);
        const vp1 = page.getViewport({ scale: 1 });
        const ratio = window.devicePixelRatio || 1;
        const vp = page.getViewport({ scale: (DISPLAY_WIDTH / vp1.width) * ratio });
        const canvas = canvases[i - 1];
        if (!canvas) continue;
        canvas.width = vp.width;
        canvas.height = vp.height;
        await page.render({ canvas, canvasContext: canvas.getContext('2d')!, viewport: vp }).promise;
        // Posisi teks asli untuk edit dengan klik dua kali.
        const dvp = page.getViewport({ scale: DISPLAY_WIDTH / vp1.width });
        const content = await page.getTextContent();
        const boxes: TextBox[] = [];
        for (const raw of content.items) {
          if (!('str' in raw) || !raw.str.trim()) continue;
          const t = pdfjs.Util.transform(dvp.transform, raw.transform);
          const px = Math.hypot(t[2], t[3]);
          if (px < 2) continue;
          const family = content.styles[raw.fontName]?.fontFamily ?? 'sans-serif';
          boxes.push({
            str: raw.str,
            x: t[4],
            y: t[5] - px * 0.88,
            w: Math.max(raw.width * dvp.scale, px * 0.5),
            h: px * 1.18,
            px,
            family: family.includes('serif') && !family.includes('sans') ? 'Times New Roman' : family.includes('mono') ? 'Courier New' : 'Arial',
          });
        }
        textMap[i - 1] = boxes;
      }
      // Elemen yang keluar dari halaman (mis. setelah diputar) digeser masuk kembali.
      for (const it of items) {
        const pg = pages[it.page];
        if (!pg) continue;
        it.x = Math.max(0, Math.min(it.x, pg.width - it.w));
        it.y = Math.max(0, Math.min(it.y, pg.height - it.h));
      }
    }
  }

  // ------------------------------------------------------------ atur halaman

  async function editPages(label: string, fn: (doc: PDFDocument) => Promise<void> | void) {
    if (!bytes) return;
    remember();
    edited = true;
    busy = label;
    try {
      const doc = await PDFDocument.load(bytes.slice(0));
      await fn(doc);
      const out = await doc.save();
      bytes = out.buffer.slice(out.byteOffset, out.byteOffset + out.byteLength) as ArrayBuffer;
      await render();
    } catch (e) {
      message = `Gagal: ${e}`;
    } finally {
      busy = '';
    }
  }

  function rotatePage(i: number) {
    editPages('Memutar…', (doc) => {
      const p = doc.getPage(i);
      p.setRotation(degrees((p.getRotation().angle + 90) % 360));
    });
  }

  function deletePage(i: number) {
    if (pages.length <= 1) return;
    remember();
    undoStack = undoStack.slice(0, -1); // editPages mencatat sendiri
    items = items.filter((it) => it.page !== i).map((it) => (it.page > i ? { ...it, page: it.page - 1 } : it));
    activePage = Math.min(activePage, pages.length - 2);
    editPages('Menghapus halaman…', (doc) => doc.removePage(i));
  }

  function movePage(i: number, dir: -1 | 1) {
    const j = i + dir;
    if (j < 0 || j >= pages.length) return;
    remember();
    undoStack = undoStack.slice(0, -1);
    items = items.map((it) => (it.page === i ? { ...it, page: j } : it.page === j ? { ...it, page: i } : it));
    activePage = j;
    editPages('Memindahkan…', async (doc) => {
      const [copy] = await doc.copyPages(doc, [i]);
      doc.removePage(i);
      doc.insertPage(j, copy);
    });
  }

  async function mergePdf() {
    const picked = await invoke<string | null>('pdf_pick', { kind: 'pdf' }).catch(() => null);
    if (!picked) return;
    const other = await (await fetch(convertFileSrc(picked))).arrayBuffer();
    editPages('Menggabungkan…', async (doc) => {
      const src = await PDFDocument.load(other);
      const copied = await doc.copyPages(src, src.getPageIndices());
      copied.forEach((p) => doc.addPage(p));
    });
  }

  // ------------------------------------------------------------ elemen yang ditempel

  function place(kind: Kind, src: string, aspect: number, width?: number) {
    if (!pages.length) return;
    remember();
    const page = pages[activePage] ?? pages[0];
    const w = width ?? (kind === 'qr' ? 120 : kind === 'text' ? 220 : 200);
    const h = w / aspect;
    const item: Item = { id: nextId++, page: activePage, kind, src, w, h, x: (page.width - w) / 2, y: page.height * 0.7 - h / 2 };
    items = [...items, item];
    selected = item.id;
  }

  function imageAspect(src: string): Promise<number> {
    return new Promise((resolve) => {
      const img = new Image();
      img.onload = () => resolve(img.naturalWidth / Math.max(1, img.naturalHeight));
      img.onerror = () => resolve(1);
      img.src = src;
    });
  }

  async function addImage() {
    const picked = await invoke<string | null>('pdf_pick', { kind: 'image' }).catch(() => null);
    if (!picked) return;
    const blob = await (await fetch(convertFileSrc(picked))).blob();
    const src = await new Promise<string>((resolve) => {
      const r = new FileReader();
      r.onload = () => resolve(String(r.result));
      r.readAsDataURL(blob);
    });
    place('image', src, await imageAspect(src));
  }

  async function addQr(e: SubmitEvent) {
    e.preventDefault();
    if (!qrText.trim()) return;
    const src = await QRCode.toDataURL(qrText.trim(), { margin: 1, width: 600 });
    place('qr', src, 1);
    modal = null;
    qrText = '';
  }

  /** Teks dirender ke gambar PNG agar huruf apa pun (termasuk aksara non-Latin) tersimpan rapi. */
  const fontCss = $derived(`${textItalic ? 'italic ' : ''}${textBold ? '700' : '400'}`);

  function addText(e: SubmitEvent) {
    e.preventDefault();
    const text = noteText.trim();
    if (!text) return;
    // Digambar 4× ukuran lalu diperkecil agar tetap tajam saat dicetak.
    const SCALE = 4;
    const px = textSize * SCALE;
    const font = `${fontCss} ${px}px "${textFont}", sans-serif`;
    const c = document.createElement('canvas');
    const ctx = c.getContext('2d')!;
    ctx.font = font;
    const lines = text.split('\n');
    const pad = px * 0.1;
    c.width = Math.ceil(Math.max(...lines.map((l) => ctx.measureText(l).width)) + pad * 2);
    c.height = Math.ceil(lines.length * px * 1.25 + pad * 2);
    ctx.font = font;
    ctx.fillStyle = inkColor;
    ctx.textBaseline = 'top';
    lines.forEach((l, i) => ctx.fillText(l, pad, pad + i * px * 1.25));
    // Ukuran di halaman sesuai ukuran font (point PDF → piksel tampilan).
    const page = pages[activePage] ?? pages[0];
    const pxPerPt = page.width / page.pt;
    place('text', c.toDataURL('image/png'), c.width / c.height, (c.width / SCALE) * pxPerPt);
    modal = null;
    noteText = '';
  }

  /** Kotak putih untuk menutup teks lama, atau stabilo kuning transparan. */
  function addRect(kind: 'white' | 'mark') {
    if (!pages.length) return;
    remember();
    const page = pages[activePage] ?? pages[0];
    const w = 180;
    const h = kind === 'white' ? 36 : 22;
    const item: Item = { id: nextId++, page: activePage, kind, src: '', w, h, x: (page.width - w) / 2, y: page.height * 0.3, color: kind === 'mark' ? markColor : undefined, opacity: kind === 'mark' ? markOpacity : undefined };
    items = [...items, item];
    selected = item.id;
  }

  // ---------------------------------------------------------- edit teks asli (klik dua kali)

  function editAt(e: MouseEvent, pageIndex: number) {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    const hits = (textMap[pageIndex] ?? []).filter((b) => x >= b.x - 2 && x <= b.x + b.w + 2 && y >= b.y - 2 && y <= b.y + b.h + 2);
    if (!hits.length) {
      message = 'Klik dua kali tepat di atas tulisan';
      return;
    }
    const b = hits.sort((a, c) => a.w * a.h - c.w * c.h)[0];
    remember();
    const pad = 1.5;
    const item: Item = {
      id: nextId++,
      page: pageIndex,
      kind: 'edit',
      src: '',
      x: b.x - pad,
      y: b.y - pad,
      w: b.w + pad * 2,
      h: b.h + pad * 2,
      cover: { w: b.w + pad * 2, h: b.h + pad * 2 },
      text: b.str,
      font: { px: b.px, family: b.family, bold: false, italic: false },
      color: '#111111',
      editing: true,
    };
    items = [...items, item];
    selected = item.id;
    activePage = pageIndex;
    message = '';
  }

  /** Ubah teks pengganti menjadi gambar tajam dan pasang di atas penutup putih. */
  function renderEdit(it: Item) {
    const text = (it.text ?? '').trim();
    const font = it.font!;
    if (!text) {
      it.src = '';
      it.textW = 0;
      it.textH = 0;
      it.w = it.cover!.w;
      return;
    }
    const SCALE = 4;
    const px = font.px * SCALE;
    const css = `${font.italic ? 'italic ' : ''}${font.bold ? 700 : 400} ${px}px "${font.family}", sans-serif`;
    const c = document.createElement('canvas');
    const ctx = c.getContext('2d')!;
    ctx.font = css;
    c.width = Math.ceil(ctx.measureText(text).width + px * 0.1);
    c.height = Math.ceil(px * 1.25);
    ctx.font = css;
    ctx.fillStyle = it.color ?? '#111111';
    ctx.textBaseline = 'top';
    ctx.fillText(text, px * 0.02, px * 0.08);
    it.src = c.toDataURL('image/png');
    it.textW = c.width / SCALE;
    it.textH = c.height / SCALE;
    it.w = Math.max(it.cover!.w, it.textW);
  }

  function finishEdit(it: Item) {
    if (!it.editing) return;
    it.editing = false;
    renderEdit(it);
  }

  function setItemColor(it: Item, color: string) {
    remember();
    it.color = color;
    if (it.kind === 'mark') markColor = color;
    if (it.kind === 'edit' && !it.editing) renderEdit(it);
  }

  function remove(id: number) {
    remember();
    items = items.filter((i) => i.id !== id);
    if (selected === id) selected = null;
  }

  // Seret dan ubah ukuran.
  function startDrag(e: PointerEvent, item: Item, mode: 'move' | 'resize') {
    e.preventDefault();
    e.stopPropagation();
    selected = item.id;
    if (item.editing) return;
    let moved = false;
    const start = { x: e.clientX, y: e.clientY, ix: item.x, iy: item.y, w: item.w, h: item.h };
    const page = pages[item.page];
    const move = (ev: PointerEvent) => {
      const dx = ev.clientX - start.x;
      const dy = ev.clientY - start.y;
      if (!moved && Math.abs(dx) + Math.abs(dy) > 2) {
        moved = true;
        remember();
      }
      if (mode === 'move') {
        item.x = Math.min(Math.max(0, start.ix + dx), page.width - item.w);
        item.y = Math.min(Math.max(0, start.iy + dy), page.height - item.h);
      } else if (RECT_KINDS.includes(item.kind)) {
        // Kotak bebas: lebar dan tinggi diatur terpisah.
        item.w = Math.min(Math.max(10, start.w + dx), page.width - item.x);
        item.h = Math.min(Math.max(6, start.h + dy), page.height - item.y);
      } else {
        const ratio = start.w / start.h;
        const w = Math.min(Math.max(30, start.w + dx), page.width - item.x);
        item.w = w;
        item.h = w / ratio;
      }
    };
    const up = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
  }

  // ------------------------------------------------------------ tanda tangan

  let drawing = false;
  let hasInk = $state(false);

  function padPoint(e: PointerEvent) {
    const r = pad!.getBoundingClientRect();
    return { x: ((e.clientX - r.left) / r.width) * pad!.width, y: ((e.clientY - r.top) / r.height) * pad!.height };
  }

  function padDown(e: PointerEvent) {
    if (!pad) return;
    drawing = true;
    pad.setPointerCapture(e.pointerId);
    const ctx = pad.getContext('2d')!;
    const p = padPoint(e);
    ctx.strokeStyle = inkColor;
    ctx.lineWidth = brush;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.beginPath();
    ctx.moveTo(p.x, p.y);
  }

  function padMove(e: PointerEvent) {
    if (!drawing || !pad) return;
    const ctx = pad.getContext('2d')!;
    const p = padPoint(e);
    ctx.lineTo(p.x, p.y);
    ctx.stroke();
    hasInk = true;
  }

  function padClear() {
    pad?.getContext('2d')!.clearRect(0, 0, pad.width, pad.height);
    hasInk = false;
  }

  /** Potong area kosong di sekitar coretan agar kotak tanda tangan pas. */
  function useSignature() {
    if (!pad || !hasInk) return;
    const ctx = pad.getContext('2d')!;
    const { width, height } = pad;
    const data = ctx.getImageData(0, 0, width, height).data;
    let [minX, minY, maxX, maxY] = [width, height, 0, 0];
    for (let y = 0; y < height; y++)
      for (let x = 0; x < width; x++)
        if (data[(y * width + x) * 4 + 3] > 0) {
          if (x < minX) minX = x;
          if (y < minY) minY = y;
          if (x > maxX) maxX = x;
          if (y > maxY) maxY = y;
        }
    const pad2 = 10;
    const w = Math.min(width, maxX - minX + pad2 * 2);
    const h = Math.min(height, maxY - minY + pad2 * 2);
    const out = document.createElement('canvas');
    out.width = w;
    out.height = h;
    out.getContext('2d')!.drawImage(pad, Math.max(0, minX - pad2), Math.max(0, minY - pad2), w, h, 0, 0, w, h);
    place('sign', out.toDataURL('image/png'), w / h);
    modal = null;
    padClear();
  }

  // ------------------------------------------------------------ simpan

  function dataUrlBytes(url: string): Uint8Array {
    const b64 = url.split(',')[1] ?? '';
    const bin = atob(b64);
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }

  function toBase64(data: Uint8Array): string {
    let s = '';
    const chunk = 0x8000;
    for (let i = 0; i < data.length; i += chunk) s += String.fromCharCode(...data.subarray(i, i + chunk));
    return btoa(s);
  }

  function hexRgb(hex: string) {
    const n = parseInt(hex.replace('#', ''), 16);
    return rgb(((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255);
  }

  /** PDF akhir: semua elemen digambar ke salinan dokumen (dipakai pratinjau dan simpan). */
  async function buildPdf(): Promise<Uint8Array> {
    for (const it of items) if (it.editing) finishEdit(it);
    const doc = await PDFDocument.load(bytes!.slice(0));
    for (const item of items) {
      const page = doc.getPage(item.page);
      const { width, height } = page.getSize();
      const f = width / pages[item.page].width;
      const at = (x: number, y: number, w: number, h: number) => ({ x: x * f, y: height - (y + h) * f, width: w * f, height: h * f });
      if (item.kind === 'white') {
        page.drawRectangle({ ...at(item.x, item.y, item.w, item.h), color: rgb(1, 1, 1) });
        continue;
      }
      if (item.kind === 'mark') {
        page.drawRectangle({ ...at(item.x, item.y, item.w, item.h), color: hexRgb(item.color ?? '#ffe61a'), opacity: item.opacity ?? 0.4 });
        continue;
      }
      if (item.kind === 'edit') {
        page.drawRectangle({ ...at(item.x, item.y, item.cover!.w, item.cover!.h), color: rgb(1, 1, 1) });
        if (item.src && item.textW && item.textH) {
          const img = await doc.embedPng(dataUrlBytes(item.src));
          const top = item.y + (item.cover!.h - item.textH) / 2;
          page.drawImage(img, at(item.x, top, item.textW, item.textH));
        }
        continue;
      }
      const raw = dataUrlBytes(item.src);
      const img = item.src.startsWith('data:image/jpeg') ? await doc.embedJpg(raw) : await doc.embedPng(raw);
      page.drawImage(img, at(item.x, item.y, item.w, item.h));
    }
    return doc.save();
  }

  async function saveBytes(out: Uint8Array) {
    const suggested = fileName.replace(/\.pdf$/i, '') + ' (diedit).pdf';
    const saved = await invoke<string | null>('pdf_save', { data: toBase64(out), suggested });
    if (saved) {
      message = `Tersimpan · ${saved.split(/[\\/]/).pop()}`;
      lastOutput = saved;
      preview = null;
    }
  }

  async function save() {
    if (!bytes || !path) return;
    busy = 'Menyimpan…';
    message = '';
    try {
      await saveBytes(preview ?? (await buildPdf()));
    } catch (e) {
      message = `Gagal: ${e}`;
    } finally {
      busy = '';
    }
  }

  // ---------------------------------------------------------- pratinjau

  let preview = $state<Uint8Array | null>(null);
  let previewPages = $state<{ w: number; h: number }[]>([]);
  let previewCanvases: HTMLCanvasElement[] = $state([]);

  async function openPreview() {
    if (!bytes) return;
    busy = 'Menyiapkan pratinjau…';
    try {
      const out = await buildPdf();
      preview = out;
      const doc = await pdfjs.getDocument({ data: out.slice(0) }).promise;
      const sizes: { w: number; h: number }[] = [];
      for (let i = 1; i <= doc.numPages; i++) {
        const vp = (await doc.getPage(i)).getViewport({ scale: 1 });
        sizes.push({ w: 640, h: (vp.height * 640) / vp.width });
      }
      previewPages = sizes;
      await new Promise((r) => requestAnimationFrame(r));
      const ratio = window.devicePixelRatio || 1;
      for (let i = 1; i <= doc.numPages; i++) {
        const page = await doc.getPage(i);
        const vp1 = page.getViewport({ scale: 1 });
        const vp = page.getViewport({ scale: (640 / vp1.width) * ratio });
        const canvas = previewCanvases[i - 1];
        if (!canvas) continue;
        canvas.width = vp.width;
        canvas.height = vp.height;
        await page.render({ canvas, canvasContext: canvas.getContext('2d')!, viewport: vp }).promise;
      }
    } catch (e) {
      message = `Gagal: ${e}`;
      preview = null;
    } finally {
      busy = '';
    }
  }

  // ------------------------------------------------------------ konversi

  async function convert(to: 'pdf' | 'docx') {
    const src = to === 'docx' && path ? path : await invoke<string | null>('pdf_pick', { kind: to === 'pdf' ? 'word' : 'pdf' }).catch(() => null);
    if (!src) return;
    busy = 'Mengonversi…';
    message = '';
    try {
      const out = await invoke<string>('pdf_convert', { path: src, to });
      message = `Selesai · ${out.split(/[\\/]/).pop()}`;
      lastOutput = out;
    } catch (e) {
      message = `Gagal: ${e}`;
    } finally {
      busy = '';
    }
  }

  let lastOutput = $state('');
  let edited = $state(false);

  function onKey(e: KeyboardEvent) {
    const typing = (e.target as HTMLElement)?.closest?.('input, textarea, select');
    if (e.ctrlKey && !typing && (e.key === 'z' || e.key === 'Z')) {
      e.preventDefault();
      if (e.shiftKey) redo();
      else undo();
      return;
    }
    if (e.ctrlKey && !typing && (e.key === 'y' || e.key === 'Y')) {
      e.preventDefault();
      redo();
      return;
    }
    if (typing) return;
    if ((e.key === 'Delete' || e.key === 'Backspace') && selected !== null && !modal) remove(selected);
    if (e.key === 'Escape') {
      modal = null;
      preview = null;
    }
  }
</script>

<svelte:window onkeydown={onKey} />

{#snippet icon(name: string, size = 18)}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    {#if name === 'open'}<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
    {:else if name === 'sign'}<path d="M3 17c3-3 5-9 7-9s-1 9 2 9 3-4 5-4 2 3 4 3" /><path d="M3 21h18" />
    {:else if name === 'image'}<rect x="3" y="4" width="18" height="16" rx="3" /><circle cx="9" cy="10" r="2" /><path d="m21 16-5-5-9 9" />
    {:else if name === 'qr'}<rect x="3" y="3" width="7" height="7" rx="1.5" /><rect x="14" y="3" width="7" height="7" rx="1.5" /><rect x="3" y="14" width="7" height="7" rx="1.5" /><path d="M14 14h3v3h-3zM20 14v.01M14 20h.01M17 20h4v-3" />
    {:else if name === 'text'}<path d="M5 6V4h14v2M12 4v16M9 20h6" />
    {:else if name === 'save'}<path d="M12 3v12M7 10l5 5 5-5" /><path d="M5 21h14" />
    {:else if name === 'toPdf'}<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" /><path d="M14 3v6h6" /><path d="M9 15h6M12 12v6" />
    {:else if name === 'toWord'}<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" /><path d="M14 3v6h6" /><path d="m8 13 1.5 5 2.5-4 2.5 4 1.5-5" />
    {:else if name === 'white'}<path d="m7 21-4-4L14 6l4 4L7 21zM14 6l2-2 4 4-2 2M3 21h18" />
    {:else if name === 'mark'}<path d="m9 11-6 6v3h9l3-3" /><path d="m22 12-4.6 4.6a2 2 0 0 1-2.8 0l-5.2-5.2a2 2 0 0 1 0-2.8L14 4" />
    {:else if name === 'merge'}<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" /><path d="M14 3v6h6M12 12v6M9 15h6" />
    {:else if name === 'undo'}<path d="M9 14 4 9l5-5" /><path d="M4 9h11a5 5 0 0 1 0 10h-3" />
    {:else if name === 'redo'}<path d="m15 14 5-5-5-5" /><path d="M20 9H9a5 5 0 0 0 0 10h3" />
    {:else if name === 'eye'}<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z" /><circle cx="12" cy="12" r="3" />
    {:else if name === 'rotate'}<path d="M21 12a9 9 0 1 1-3-6.7L21 8" /><path d="M21 3v5h-5" />
    {:else if name === 'up'}<path d="m6 15 6-6 6 6" />
    {:else if name === 'down'}<path d="m6 9 6 6 6-6" />
    {:else if name === 'trash'}<path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3" />
    {:else if name === 'doc'}<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" /><path d="M14 3v6h6" />
    {/if}
  </svg>
{/snippet}

{#snippet tool(name: string, label: string, action: () => void, disabled = false)}
  <button class="tool" aria-label={label} {disabled} onclick={action}>
    {@render icon(name)}
    <span class="tip">{label}</span>
  </button>
{/snippet}

<div class={['app', dragging && 'drag']}>
  <header class="bar">
    <div class="pill">
      {@render tool('open', 'Buka PDF', openPdf)}
      {#if pages.length}
        {@render tool('undo', 'Urungkan (Ctrl+Z)', undo, !undoStack.length)}
        {@render tool('redo', 'Ulangi (Ctrl+Y)', redo, !redoStack.length)}
        <span class="sep"></span>
        {@render tool('sign', 'Tanda tangan', () => (modal = 'sign'))}
        {@render tool('image', 'Gambar', addImage)}
        {@render tool('qr', 'Kode QR', () => (modal = 'qr'))}
        {@render tool('text', 'Teks', () => (modal = 'text'))}
        {@render tool('white', 'Kotak putih (atau klik dua kali tulisan untuk mengedit)', () => addRect('white'))}
        {@render tool('mark', 'Stabilo', () => addRect('mark'))}
        {@render tool('merge', 'Gabung PDF lain', mergePdf)}
        <span class="sep"></span>
        {@render tool('eye', 'Pratinjau', openPreview, (!items.length && !edited) || !!busy)}
        <button class="save" disabled={(!items.length && !edited) || !!busy} onclick={save}>
          {@render icon('save', 16)}Simpan
        </button>
      {/if}
    </div>
    {#if path}<span class="file" title={path}>{fileName}</span>{/if}
    <div class="pill small">
      {@render tool('toPdf', 'Word ke PDF', () => convert('pdf'))}
      {@render tool('toWord', 'PDF ke Word', () => convert('docx'))}
    </div>
  </header>

  <main class="pages" onpointerdown={() => (selected = null)}>
    {#if !pages.length}
      <button class="drop" onclick={openPdf}>
        <span class="drop-icon">{@render icon('doc', 30)}</span>
        <span class="drop-title">Buka PDF</span>
        <span class="drop-sub">atau seret file ke sini</span>
      </button>
    {/if}
    {#each pages as p, i (i)}
      <div
        class={['page', activePage === i && 'active']}
        style:width="{p.width}px"
        style:height="{p.height}px"
        role="presentation"
        onpointerdown={() => (activePage = i)}
        ondblclick={(e) => editAt(e, i)}
      >
        <canvas bind:this={canvases[i]} style:width="{p.width}px" style:height="{p.height}px"></canvas>
        <div class="page-tools" role="toolbar" aria-label="Halaman {i + 1}">
          <span class="pno">{i + 1}</span>
          <button aria-label="Putar halaman {i + 1}" title="Putar" onclick={(e) => (e.stopPropagation(), rotatePage(i))}>{@render icon('rotate', 14)}</button>
          <button aria-label="Pindah ke atas" title="Pindah ke atas" disabled={i === 0} onclick={(e) => (e.stopPropagation(), movePage(i, -1))}>{@render icon('up', 14)}</button>
          <button aria-label="Pindah ke bawah" title="Pindah ke bawah" disabled={i === pages.length - 1} onclick={(e) => (e.stopPropagation(), movePage(i, 1))}>{@render icon('down', 14)}</button>
          <button aria-label="Hapus halaman {i + 1}" title="Hapus halaman" disabled={pages.length <= 1} onclick={(e) => (e.stopPropagation(), deletePage(i))}>{@render icon('trash', 14)}</button>
        </div>
        {#each items.filter((it) => it.page === i) as it (it.id)}
          <div
            class={['item', selected === it.id && 'sel']}
            style:left="{it.x}px"
            style:top="{it.y}px"
            style:width="{it.w}px"
            style:height="{it.h}px"
            role="button"
            tabindex="0"
            aria-label="Elemen {it.kind}, seret untuk memindahkan"
            onpointerdown={(e) => startDrag(e, it, 'move')}
            ondblclick={(e) => {
              e.stopPropagation();
              if (it.kind === 'edit') {
                remember();
                it.editing = true;
              }
            }}
          >
            {#if it.kind === 'white'}
              <span class="rect white"></span>
            {:else if it.kind === 'mark'}
              <span class="rect mark" style:background={it.color ?? '#ffe61a'} style:opacity={it.opacity ?? 0.4}></span>
            {:else if it.kind === 'edit'}
              <span class="cover" style:width="{it.cover?.w}px" style:height="{it.cover?.h}px"></span>
              {#if it.editing}
                <!-- svelte-ignore a11y_autofocus -->
                <input
                  class="edit-input"
                  bind:value={it.text}
                  autofocus
                  spellcheck="false"
                  style:font-size="{it.font?.px}px"
                  style:font-family={`"${it.font?.family}", sans-serif`}
                  style:font-weight={it.font?.bold ? 700 : 400}
                  style:font-style={it.font?.italic ? 'italic' : 'normal'}
                  style:color={it.color}
                  style:height="{it.cover?.h}px"
                  style:min-width="{it.cover?.w}px"
                  style:width="{Math.max(it.cover?.w ?? 0, (it.text?.length ?? 0) * (it.font?.px ?? 10) * 0.56 + 8)}px"
                  onpointerdown={(e) => e.stopPropagation()}
                  onkeydown={(e) => (e.key === 'Enter' || e.key === 'Escape') && (e.preventDefault(), finishEdit(it))}
                  onblur={() => finishEdit(it)}
                />
              {:else if it.src}
                <img class="edit-img" src={it.src} alt="" draggable="false" style:width="{it.textW}px" style:height="{it.textH}px" style:top="{((it.cover?.h ?? 0) - (it.textH ?? 0)) / 2}px" />
              {/if}
            {:else}
              <img src={it.src} alt="" draggable="false" />
            {/if}
            {#if selected === it.id}
              <button class="del" aria-label="Hapus elemen" onpointerdown={(e) => (e.stopPropagation(), remove(it.id))}>
                <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
              </button>
              {#if it.kind !== 'edit'}
                <span class="handle" role="presentation" onpointerdown={(e) => startDrag(e, it, 'resize')}></span>
              {/if}
              {#if it.kind === 'mark' || it.kind === 'edit'}
                <span class="mini-palette" role="radiogroup" tabindex="-1" aria-label="Warna" onpointerdown={(e) => e.stopPropagation()}>
                  {#each it.kind === 'mark' ? MARK_PALETTE : PALETTE.slice(0, 6) as c (c)}
                    <button class={['mini', it.color === c && 'on']} role="radio" aria-checked={it.color === c} aria-label="Warna {c}" style:background={c} onclick={() => setItemColor(it, c)}></button>
                  {/each}
                  <ColorPicker value={it.color ?? '#ffe61a'} size={18} onchange={(hex) => setItemColor(it, hex)} />
                  {#if it.kind === 'mark'}
                    <input
                      class="opacity"
                      type="range"
                      min="10"
                      max="90"
                      value={Math.round((it.opacity ?? 0.4) * 100)}
                      title="Transparansi {Math.round((it.opacity ?? 0.4) * 100)}%"
                      aria-label="Transparansi stabilo"
                      onpointerdown={() => remember()}
                      oninput={(e) => {
                        it.opacity = Number(e.currentTarget.value) / 100;
                        markOpacity = it.opacity;
                      }}
                    />
                  {/if}
                </span>
              {/if}
            {/if}
          </div>
        {/each}
      </div>
    {/each}
  </main>

  {#if busy || message}
    <div class={['toast', message.startsWith('Gagal') && 'bad']} role="status">
      {#if busy}<span class="spinner" aria-hidden="true"></span>{/if}
      <span class="toast-text">{busy || message}</span>
      {#if !busy && lastOutput && (message.startsWith('Selesai') || message.startsWith('Tersimpan'))}
        <button onclick={() => invoke('shelf_open', { path: lastOutput })}>Buka</button>
        <button onclick={() => invoke('shelf_reveal', { path: lastOutput })}>Folder</button>
      {/if}
      {#if !busy}<button class="x" aria-label="Tutup" onclick={() => (message = '')}>×</button>{/if}
    </div>
  {/if}
</div>

{#if modal}
  <!-- Tidak menutup saat klik di luar: pemilih warna Windows dihitung "di luar" dialog
       sehingga dulu menutup dialog tanda tangan di tengah memilih warna. -->
  <div class="backdrop" role="presentation">
    <div class="dialog" role="dialog" aria-modal="true" aria-label={modal === 'sign' ? 'Tanda tangan' : modal === 'qr' ? 'Kode QR' : 'Teks'}>
      {#if modal === 'sign'}
        <canvas class="pad" width="900" height="320" bind:this={pad} onpointerdown={padDown} onpointermove={padMove} onpointerup={() => (drawing = false)}></canvas>
        <div class="row">
          {@render inks()}
          <label class="brush" title="Tebal kuas">
            <span class="dot" style:width="{Math.max(4, brush * 1.2)}px" style:height="{Math.max(4, brush * 1.2)}px" style:background={inkColor}></span>
            <input type="range" min="1" max="20" bind:value={brush} aria-label="Tebal kuas" />
          </label>
          <button class="ghost" onclick={() => (modal = null)}>Batal</button>
          <button class="ghost" onclick={padClear}>Ulangi</button>
          <button class="primary" disabled={!hasInk} onclick={useSignature}>Tempel</button>
        </div>
      {:else if modal === 'qr'}
        <form onsubmit={addQr}>
          <!-- svelte-ignore a11y_autofocus -->
          <textarea bind:value={qrText} rows="2" placeholder="Tautan atau teks" autofocus></textarea>
          <div class="row">
            <button type="button" class="ghost" onclick={() => (modal = null)}>Batal</button>
            <button class="primary" type="submit" disabled={!qrText.trim()}>Tempel</button>
          </div>
        </form>
      {:else}
        <form onsubmit={addText}>
          <!-- svelte-ignore a11y_autofocus -->
          <textarea
            bind:value={noteText}
            rows="2"
            placeholder="Tulis teks"
            autofocus
            style:font-family={`"${textFont}", sans-serif`}
            style:font-weight={textBold ? 700 : 400}
            style:font-style={textItalic ? 'italic' : 'normal'}
            style:color={inkColor === '#111111' ? '#fff' : inkColor}
            style:font-size="{Math.min(28, Math.max(13, textSize))}px"
          ></textarea>
          <div class="font-row">
            <select class="select" bind:value={textFont} aria-label="Font">
              {#each FONTS as f (f)}<option value={f} style:font-family={f}>{f}</option>{/each}
            </select>
            <span class="size">
              <button type="button" aria-label="Perkecil" onclick={() => (textSize = Math.max(6, textSize - 1))}>−</button>
              <input type="number" min="6" max="96" bind:value={textSize} aria-label="Ukuran font (pt)" />
              <span class="unit">pt</span>
              <button type="button" aria-label="Perbesar" onclick={() => (textSize = Math.min(96, textSize + 1))}>+</button>
            </span>
            <button type="button" class={['fmt', textBold && 'on']} aria-pressed={textBold} aria-label="Tebal" onclick={() => (textBold = !textBold)}><b>B</b></button>
            <button type="button" class={['fmt', textItalic && 'on']} aria-pressed={textItalic} aria-label="Miring" onclick={() => (textItalic = !textItalic)}><i>I</i></button>
          </div>
          <div class="row">
            {@render inks()}
            <button type="button" class="ghost" onclick={() => (modal = null)}>Batal</button>
            <button class="primary" type="submit" disabled={!noteText.trim()}>Tempel</button>
          </div>
        </form>
      {/if}
    </div>
  </div>
{/if}

{#snippet inks()}
  <span class="inks" role="radiogroup" aria-label="Warna">
    {#each PALETTE as c (c)}
      <button type="button" role="radio" aria-checked={inkColor === c} class={['ink', inkColor === c && 'on']} style:background={c} aria-label="Warna {c}" onclick={() => (inkColor = c)}></button>
    {/each}
    <ColorPicker value={inkColor} onchange={(hex) => (inkColor = hex)} />
  </span>
{/snippet}

{#if preview}
  <div class="preview" role="dialog" aria-modal="true" aria-label="Pratinjau">
    <div class="pv-bar">
      <span class="pv-title">Pratinjau</span>
      <button class="ghost" onclick={() => (preview = null)}>Kembali</button>
      <button class="primary" disabled={!!busy} onclick={save}>Simpan</button>
    </div>
    <div class="pv-pages">
      {#each previewPages as p, i (i)}
        <canvas bind:this={previewCanvases[i]} style:width="{p.w}px" style:height="{p.h}px"></canvas>
      {/each}
    </div>
  </div>
{/if}

<style>
  .app {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100vh;
    background: #0e0f12;
    color: #fff;
    font-family: 'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif;
  }
  .app.drag::after {
    content: '';
    position: absolute;
    inset: 10px;
    border-radius: 24px;
    border: 2px dashed rgba(96, 205, 255, 0.7);
    background: rgba(96, 205, 255, 0.06);
    pointer-events: none;
  }
  button {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.35;
    cursor: default;
  }
  button:focus-visible {
    outline: 2px solid #60cdff;
    outline-offset: 2px;
  }

  /* ---- toolbar kapsul, seperti island */
  .bar {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 14px 16px 6px;
  }
  .pill {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 5px;
    border-radius: 24px;
    background: rgba(10, 11, 14, 0.97);
    box-shadow:
      0 10px 28px rgba(0, 0, 0, 0.45),
      inset 0 0 0 1px rgba(255, 255, 255, 0.07);
  }
  .pill.small {
    position: absolute;
    right: 16px;
  }
  .sep {
    width: 1px;
    height: 20px;
    margin: 0 4px;
    background: rgba(255, 255, 255, 0.12);
  }
  .tool {
    position: relative;
    width: 38px;
    height: 38px;
    border-radius: 19px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: #d6d9de;
    transition: background 0.15s;
  }
  .tool:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.12);
    color: #fff;
  }
  .tip {
    position: absolute;
    top: 46px;
    left: 50%;
    transform: translateX(-50%) translateY(-4px);
    padding: 4px 8px;
    border-radius: 8px;
    background: #1c1e24;
    font-size: 11px;
    font-weight: 600;
    white-space: nowrap;
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.15s, transform 0.15s;
    z-index: 5;
  }
  .tool:hover .tip,
  .tool:focus-visible .tip {
    opacity: 1;
    transform: translateX(-50%);
  }
  .save {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 38px;
    padding: 0 16px 0 12px;
    border-radius: 19px;
    background: #60cdff;
    color: #04121c;
    font-size: 13px;
    font-weight: 700;
  }
  .save:hover:not(:disabled) {
    filter: brightness(1.08);
  }
  .file {
    max-width: 200px;
    font-size: 12px;
    color: #8b919a;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* ---- halaman */
  .pages {
    flex: 1;
    overflow: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 20px;
    padding: 20px 24px 80px;
  }
  .drop {
    margin: auto;
    width: 320px;
    padding: 36px 24px;
    border-radius: 28px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    background: rgba(255, 255, 255, 0.04);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.08);
    transition: background 0.2s;
  }
  .drop:hover {
    background: rgba(255, 255, 255, 0.07);
  }
  .drop-icon {
    width: 64px;
    height: 64px;
    margin-bottom: 8px;
    border-radius: 20px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(96, 205, 255, 0.14);
    color: #60cdff;
  }
  .drop-title {
    font-size: 16px;
    font-weight: 700;
  }
  .drop-sub {
    font-size: 12px;
    color: #8b919a;
  }
  .page {
    position: relative;
    flex: none;
    border-radius: 6px;
    overflow: visible;
    background: #fff;
    box-shadow: 0 8px 30px rgba(0, 0, 0, 0.5);
    outline: 2px solid transparent;
    outline-offset: 4px;
    transition: outline-color 0.2s;
  }
  .page.active {
    outline-color: rgba(96, 205, 255, 0.45);
  }
  .page canvas {
    display: block;
    border-radius: 6px;
  }
  .item {
    position: absolute;
    cursor: move;
    touch-action: none;
  }
  .item img {
    width: 100%;
    height: 100%;
    display: block;
    pointer-events: none;
  }
  .item.sel {
    outline: 1.5px solid #60cdff;
    outline-offset: 3px;
  }
  .del {
    position: absolute;
    top: -13px;
    right: -13px;
    width: 22px;
    height: 22px;
    border-radius: 11px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: #0e0f12;
    color: #fff;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.4);
  }
  .handle {
    position: absolute;
    right: -7px;
    bottom: -7px;
    width: 14px;
    height: 14px;
    border-radius: 7px;
    background: #60cdff;
    box-shadow: 0 0 0 2px #fff;
    cursor: nwse-resize;
  }

  /* ---- status: kapsul di bawah */
  .toast {
    position: absolute;
    left: 50%;
    bottom: 18px;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: 70%;
    padding: 8px 8px 8px 16px;
    border-radius: 22px;
    background: rgba(10, 11, 14, 0.97);
    box-shadow:
      0 10px 28px rgba(0, 0, 0, 0.5),
      inset 0 0 0 1px rgba(255, 255, 255, 0.08);
    font-size: 12px;
    animation: rise 0.35s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .toast.bad .toast-text {
    color: #ff8a80;
  }
  .toast-text {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .toast button {
    height: 26px;
    padding: 0 10px;
    border-radius: 13px;
    background: rgba(255, 255, 255, 0.1);
    font-size: 11px;
    font-weight: 700;
    display: flex;
    align-items: center;
  }
  .toast .x {
    width: 26px;
    padding: 0;
    justify-content: center;
    font-size: 15px;
    background: transparent;
    color: #8b919a;
  }
  .spinner {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: 2px solid rgba(255, 255, 255, 0.2);
    border-top-color: #60cdff;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateX(-50%) translateY(10px);
    }
  }

  /* ---- dialog */
  .backdrop {
    position: fixed;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.5);
    backdrop-filter: blur(2px);
  }
  .dialog {
    width: min(560px, 90vw);
    padding: 14px;
    border-radius: 28px;
    background: rgba(10, 11, 14, 0.98);
    box-shadow:
      0 24px 60px rgba(0, 0, 0, 0.6),
      inset 0 0 0 1px rgba(255, 255, 255, 0.08);
    animation: pop 0.35s cubic-bezier(0.2, 0.9, 0.3, 1.2);
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: scale(0.94);
    }
  }
  .pad {
    width: 100%;
    aspect-ratio: 900 / 320;
    border-radius: 18px;
    background: #fff;
    cursor: crosshair;
    touch-action: none;
    display: block;
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    padding: 12px 14px;
    border: none;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.07);
    color: #fff;
    font: inherit;
    font-size: 14px;
    resize: none;
    outline: none;
  }
  textarea:focus {
    box-shadow: 0 0 0 2px rgba(96, 205, 255, 0.6);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 12px;
  }
  .ghost,
  .primary {
    height: 36px;
    padding: 0 18px;
    border-radius: 18px;
    display: flex;
    align-items: center;
    font-size: 13px;
    font-weight: 700;
  }
  .ghost {
    background: rgba(255, 255, 255, 0.08);
    color: #d6d9de;
  }
  .primary {
    background: #60cdff;
    color: #04121c;
  }
  .rect {
    display: block;
    width: 100%;
    height: 100%;
  }
  .rect.white {
    background: #fff;
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.08);
  }
  .rect.mark {
    background: #ffe61a;
    opacity: 0.4;
  }
  .page-tools {
    position: absolute;
    top: 8px;
    right: -52px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 4px;
    border-radius: 18px;
    background: rgba(10, 11, 14, 0.97);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.07);
    opacity: 0;
    transition: opacity 0.15s;
  }
  .page:hover .page-tools,
  .page.active .page-tools {
    opacity: 1;
  }
  .page-tools button {
    width: 30px;
    height: 30px;
    border-radius: 15px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: #d6d9de;
  }
  .page-tools button:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.12);
  }
  .pno {
    padding: 4px 0 2px;
    font-size: 10px;
    font-weight: 700;
    color: #8b919a;
  }
  .font-row {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 10px;
  }
  .select {
    flex: 1;
    min-width: 0;
    height: 36px;
    padding: 0 10px;
    border: none;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.07);
    color: #fff;
    font: inherit;
    font-size: 13px;
    color-scheme: dark;
  }
  .size {
    display: flex;
    align-items: center;
    height: 36px;
    padding: 0 4px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.07);
  }
  .size button {
    width: 26px;
    height: 26px;
    border-radius: 8px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 15px;
    font-weight: 700;
  }
  .size button:hover {
    background: rgba(255, 255, 255, 0.1);
  }
  .size input {
    width: 34px;
    border: none;
    background: transparent;
    color: #fff;
    font: inherit;
    font-size: 13px;
    font-weight: 700;
    text-align: center;
    -moz-appearance: textfield;
    appearance: textfield;
  }
  .size input::-webkit-inner-spin-button {
    display: none;
  }
  .unit {
    font-size: 11px;
    color: #8b919a;
    margin-right: 2px;
  }
  .fmt {
    width: 36px;
    height: 36px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(255, 255, 255, 0.07);
    font-size: 14px;
  }
  .fmt.on {
    background: #60cdff;
    color: #04121c;
  }
  .brush {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-right: auto;
  }
  .brush .dot {
    display: block;
    border-radius: 50%;
    box-shadow: 0 0 0 1.5px rgba(255, 255, 255, 0.35);
  }
  .brush input {
    width: 110px;
    accent-color: #60cdff;
  }
  .cover {
    position: absolute;
    left: 0;
    top: 0;
    background: #fff;
  }
  .edit-input {
    all: unset;
    position: absolute;
    left: 0;
    top: 0;
    box-sizing: border-box;
    padding: 0 1px;
    background: #fff;
    line-height: 1;
    box-shadow: 0 0 0 1.5px #60cdff, 0 4px 14px rgba(0, 0, 0, 0.25);
    border-radius: 2px;
    cursor: text;
  }
  .edit-img {
    position: absolute;
    left: 0;
    display: block;
    pointer-events: none;
  }
  .opacity {
    width: 80px;
    margin-left: 4px;
    accent-color: #60cdff;
  }
  .mini-palette {
    position: absolute;
    left: 0;
    top: calc(100% + 10px);
    display: flex;
    gap: 4px;
    padding: 5px;
    border-radius: 14px;
    background: rgba(10, 11, 14, 0.97);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.4);
    z-index: 4;
    cursor: default;
  }
  .mini {
    position: relative;
    width: 18px;
    height: 18px;
    border-radius: 9px;
    box-shadow: inset 0 0 0 1.5px rgba(255, 255, 255, 0.2);
  }
  .mini.on {
    box-shadow: 0 0 0 2px #0a0b0e, 0 0 0 3.5px #60cdff;
  }
  .preview {
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
    background: rgba(8, 9, 11, 0.96);
    animation: pop 0.3s cubic-bezier(0.2, 0.9, 0.3, 1.1);
    z-index: 10;
  }
  .pv-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 14px 20px;
  }
  .pv-title {
    flex: 1;
    font-size: 15px;
    font-weight: 700;
  }
  .pv-pages {
    flex: 1;
    overflow: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    padding: 8px 20px 40px;
  }
  .pv-pages canvas {
    flex: none;
    border-radius: 6px;
    background: #fff;
    box-shadow: 0 8px 30px rgba(0, 0, 0, 0.5);
  }
  .inks {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-right: auto;
    padding-left: 4px;
  }
  .ink {
    width: 22px;
    height: 22px;
    border-radius: 11px;
    box-shadow: inset 0 0 0 1.5px rgba(255, 255, 255, 0.25);
  }
  .ink.on {
    box-shadow:
      0 0 0 2px #0a0b0e,
      0 0 0 4px #60cdff;
  }
</style>
