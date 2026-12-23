import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';
import Picker from './Picker.svelte';

// Jendela color picker memuat halaman yang sama dengan `?picker`.
const isPicker = new URLSearchParams(location.search).has('picker');
if (isPicker) {
  // Hanya jendela picker yang berlatar hitam; jendela island harus tetap transparan.
  for (const el of [document.documentElement, document.body]) {
    el.style.margin = '0';
    el.style.overflow = 'hidden';
    el.style.background = '#000';
  }
}
const target = document.getElementById('app')!;
// Jendela Alat PDF memuat pustaka PDF yang besar: hanya di-import saat jendela itu dibuka,
// agar jendela island tetap ringan.
if (new URLSearchParams(location.search).has('pdf')) {
  import('./PdfTool.svelte').then(({ default: PdfTool }) => mount(PdfTool, { target }));
} else {
  mount(isPicker ? Picker : App, { target });
}
