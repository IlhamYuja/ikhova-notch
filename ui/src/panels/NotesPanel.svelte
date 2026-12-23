<script lang="ts">
  import { onMount } from 'svelte';
  import { debouncedSaver, load, newId } from '../modules/store';

  interface Note {
    id: string;
    title: string;
    body: string;
    pinned: boolean;
    updated: number;
  }
  interface Todo {
    id: string;
    text: string;
    done: boolean;
  }

  let notes = $state<Note[]>([]);
  let todos = $state<Todo[]>([]);
  let openId = $state<string | null>(null);
  let newTodo = $state('');

  const saveNotes = debouncedSaver<Note[]>('notes');
  const saveTodos = debouncedSaver<Todo[]>('todos');

  const sorted = $derived(
    [...notes].sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.updated - a.updated),
  );
  const open = $derived(notes.find((n) => n.id === openId) ?? null);
  const doneCount = $derived(todos.filter((t) => t.done).length);

  function addNote() {
    const note: Note = { id: newId(), title: '', body: '', pinned: false, updated: Date.now() };
    notes.push(note);
    openId = note.id;
    saveNotes(notes);
  }

  function touch() {
    if (open) open.updated = Date.now();
    saveNotes(notes);
  }

  function closeNote() {
    // Catatan kosong tidak disimpan.
    if (open && !open.title.trim() && !open.body.trim()) notes = notes.filter((n) => n.id !== open.id);
    openId = null;
    saveNotes(notes);
  }

  function deleteNote() {
    notes = notes.filter((n) => n.id !== openId);
    openId = null;
    saveNotes(notes);
  }

  function togglePin() {
    if (open) open.pinned = !open.pinned;
    saveNotes(notes);
  }

  function addTodo(e: SubmitEvent) {
    e.preventDefault();
    const text = newTodo.trim();
    if (!text) return;
    todos.push({ id: newId(), text, done: false });
    newTodo = '';
    saveTodos(todos);
  }

  function toggleTodo(t: Todo) {
    t.done = !t.done;
    saveTodos(todos);
  }

  function removeTodo(id: string) {
    todos = todos.filter((t) => t.id !== id);
    saveTodos(todos);
  }

  const titleOf = (n: Note) => n.title.trim() || n.body.trim().split('\n')[0] || 'Catatan baru';
  const snippetOf = (n: Note) => (n.title.trim() ? n.body.trim().split('\n')[0] : '') || ' ';

  onMount(async () => {
    notes = await load<Note[]>('notes', []);
    todos = await load<Todo[]>('todos', []);
  });
</script>

<div class={['grid', open && 'editing']}>
  <section>
    {#if open}
      <div class="head">
        <button class="back" onclick={closeNote}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m15 18-6-6 6-6" /></svg>
          Catatan
        </button>
        <span class="actions">
          <button class={['icon-btn', open.pinned && 'on']} aria-pressed={open.pinned} aria-label={open.pinned ? 'Lepas sematan' : 'Sematkan'} title={open.pinned ? 'Lepas sematan' : 'Sematkan'} onclick={togglePin}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill={open.pinned ? 'currentColor' : 'none'} stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true"><path d="M12 17v5M8 3h8l-1 2v5l3 4v3H6v-3l3-4V5z" /></svg>
          </button>
          <button class="icon-btn danger" aria-label="Hapus catatan" title="Hapus catatan" onclick={deleteNote}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3" /></svg>
          </button>
        </span>
      </div>
      <div class="editor">
        <input class="title-input" placeholder="Judul catatan" aria-label="Judul catatan" bind:value={open.title} oninput={touch} />
        <textarea class="body-input" placeholder="Mulai menulis…" aria-label="Isi catatan" bind:value={open.body} oninput={touch}></textarea>
        <div class="editor-foot">
          <span>Tersimpan otomatis</span>
          <span>{open.body.length} karakter</span>
        </div>
      </div>
    {:else}
      <div class="head">
        <span class="h">Catatan</span>
        <button class="pill" onclick={addNote}>
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
          Baru
        </button>
      </div>
      <div class="list">
        {#each sorted as note (note.id)}
          <button class="note" onclick={() => (openId = note.id)}>
            <span class="note-title">{#if note.pinned}<span class="pin" aria-label="Disematkan">●</span>{/if}{titleOf(note)}</span>
            <span class="muted ellipsis">{snippetOf(note)}</span>
          </button>
        {:else}
          <button class="empty-card" onclick={addNote}>
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z" /></svg>
            <span>Belum ada catatan</span>
            <span class="muted">Ketuk untuk menulis yang pertama</span>
          </button>
        {/each}
      </div>
    {/if}
  </section>

  {#if !open}
    <section>
      <div class="head">
        <span class="h">To-do</span>
        {#if todos.length > 0}<span class="count">{doneCount}/{todos.length}</span>{/if}
      </div>
      {#if todos.length > 0}
        <span class="meter" aria-hidden="true"><span style:width="{(doneCount / todos.length) * 100}%"></span></span>
      {/if}
      <div class="list">
        {#each todos as todo (todo.id)}
          <div class="todo">
            <button class="check" role="checkbox" aria-checked={todo.done} aria-label={todo.text} onclick={() => toggleTodo(todo)}>
              <span class={['box', todo.done && 'on']}>
                {#if todo.done}<svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="4" stroke-linecap="round" aria-hidden="true"><path d="m5 12 5 5 9-10" /></svg>{/if}
              </span>
              <span class={['todo-text', todo.done && 'done']}>{todo.text}</span>
            </button>
            <button class="remove" aria-label="Hapus {todo.text}" onclick={() => removeTodo(todo.id)}>
              <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
            </button>
          </div>
        {/each}
      </div>
      <form class="add-row" onsubmit={addTodo}>
        <svg class="add-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
        <input class="add" placeholder="Tambah tugas, lalu Enter" aria-label="Tambah tugas" bind:value={newTodo} />
        {#if newTodo.trim()}<button class="add-btn" type="submit">Tambah</button>{/if}
      </form>
    </section>
  {/if}
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }
  .grid.editing {
    grid-template-columns: minmax(0, 1fr);
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 30px;
  }
  .actions {
    display: flex;
    gap: 4px;
  }
  .h {
    font-size: 14px;
    font-weight: 600;
  }
  .count {
    font-size: 12px;
    font-weight: 600;
    color: var(--tint, #60cdff);
    font-variant-numeric: tabular-nums;
  }
  .muted {
    color: var(--fg-2, #aeb3bb);
    font-size: 12px;
  }
  .ellipsis {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 12px;
    border-radius: 14px;
    background: var(--tint, #60cdff);
    color: #000;
    font-size: 12px;
    font-weight: 600;
  }
  .pill:hover {
    filter: brightness(1.08);
  }
  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 28px;
    padding: 0 10px 0 6px;
    border-radius: 14px;
    font-size: 13px;
    font-weight: 600;
    color: var(--tint, #60cdff);
  }
  .back:hover {
    background: rgba(96, 205, 255, 0.12);
  }
  .icon-btn {
    width: 32px;
    height: 32px;
    border-radius: 16px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-2, #aeb3bb);
  }
  .icon-btn:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    color: var(--fg, #fff);
  }
  .icon-btn.on {
    color: var(--tint, #60cdff);
  }
  .icon-btn.danger:hover {
    color: #ff6961;
    background: rgba(255, 105, 97, 0.12);
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 220px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: rgba(var(--fg-rgb, 255, 255, 255), 0.25) transparent;
  }
  .note {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 10px 12px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.07);
    border: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.06);
    min-width: 0;
    text-align: left;
    transition: background 0.15s;
  }
  .note:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
  }
  .note-title {
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pin {
    color: var(--tint, #60cdff);
    font-size: 9px;
    margin-right: 6px;
    vertical-align: middle;
  }
  .empty-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 18px 12px;
    border-radius: 16px;
    border: 1.5px dashed rgba(var(--fg-rgb, 255, 255, 255), 0.18);
    color: var(--fg-1, #d6d9de);
    font-size: 13px;
    font-weight: 600;
  }
  .empty-card:hover {
    border-color: rgba(96, 205, 255, 0.6);
    color: var(--fg, #fff);
  }

  /* ---- editor catatan */
  .editor {
    display: flex;
    flex-direction: column;
    border-radius: 18px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
    border: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    transition: border-color 0.2s, box-shadow 0.2s, background 0.2s;
  }
  .editor:focus-within {
    border-color: rgba(96, 205, 255, 0.7);
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    box-shadow: 0 0 0 4px rgba(96, 205, 255, 0.14);
  }
  .title-input,
  .body-input {
    all: unset;
    box-sizing: border-box;
    width: 100%;
    color: var(--fg, #fff);
  }
  .title-input {
    padding: 16px 18px 8px;
    font-size: 18px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .body-input {
    min-height: 180px;
    padding: 4px 18px 12px;
    font-size: 14px;
    line-height: 1.6;
    white-space: pre-wrap;
    resize: none;
    overflow-y: auto;
  }
  .title-input::placeholder,
  .body-input::placeholder,
  .add::placeholder {
    color: var(--fg-3, #7d838c);
  }
  .editor-foot {
    display: flex;
    justify-content: space-between;
    padding: 8px 18px 12px;
    border-top: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    font-size: 11px;
    color: var(--fg-3, #7d838c);
  }

  /* ---- to-do */
  .meter {
    height: 4px;
    border-radius: 2px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
    overflow: hidden;
  }
  .meter > span {
    display: block;
    height: 100%;
    background: var(--tint, #60cdff);
    transition: width 0.3s ease;
  }
  .todo {
    display: flex;
    align-items: center;
    border-radius: 12px;
  }
  .todo:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
  }
  .check {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
    min-width: 0;
    padding: 0 8px;
  }
  .box {
    flex: none;
    width: 20px;
    height: 20px;
    border-radius: 10px;
    box-sizing: border-box;
    border: 2px solid rgba(var(--fg-rgb, 255, 255, 255), 0.4);
    display: flex;
    align-items: center;
    justify-content: center;
    transition: background 0.15s, border-color 0.15s;
  }
  .box.on {
    border-color: var(--tint, #60cdff);
    background: var(--tint, #60cdff);
  }
  .todo-text {
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .todo-text.done {
    color: var(--fg-3, #7d838c);
    text-decoration: line-through;
  }
  .remove {
    width: 28px;
    height: 28px;
    margin-right: 4px;
    border-radius: 14px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-3, #8a9099);
    opacity: 0;
  }
  .todo:hover .remove,
  .remove:focus-visible {
    opacity: 1;
  }
  .remove:hover {
    color: #ff6961;
    background: rgba(255, 105, 97, 0.12);
  }
  .add-row {
    position: relative;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 42px;
    padding: 0 6px 0 36px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
    border: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    transition: border-color 0.2s, box-shadow 0.2s;
  }
  .add-row:focus-within {
    border-color: rgba(96, 205, 255, 0.7);
    box-shadow: 0 0 0 4px rgba(96, 205, 255, 0.14);
  }
  .add-icon {
    position: absolute;
    left: 13px;
    color: var(--tint, #60cdff);
  }
  .add {
    all: unset;
    flex: 1;
    min-width: 0;
    height: 100%;
    font-size: 13px;
    color: var(--fg, #fff);
  }
  .add-btn {
    height: 30px;
    padding: 0 12px;
    border-radius: 10px;
    background: var(--tint, #60cdff);
    color: #000;
    font-size: 12px;
    font-weight: 600;
  }
</style>
