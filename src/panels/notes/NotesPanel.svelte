<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import {
    notchRequestFocus,
    notesAddItem,
    notesCreate,
    notesDelete,
    notesDeleteItem,
    notesList,
    notesSave,
    notesToggleItem,
    type NoteItem,
  } from "../../lib/types";

  let notes = $state<NoteItem[]>([]);
  let selectedId = $state<number | null>(null);
  let draftTitle = $state<string>("");
  let draftBody = $state<string>("");
  let newItemText = $state<string>("");
  let loading = $state<boolean>(true);
  let errorMsg = $state<string>("");
  let saveTimer: ReturnType<typeof setTimeout> | null = null;

  function syncDraft(note: NoteItem | undefined) {
    if (!note) {
      draftTitle = "";
      draftBody = "";
      return;
    }
    draftTitle = note.title;
    draftBody = note.body;
  }

  async function reload(preferId?: number | null) {
    errorMsg = "";
    try {
      notes = await notesList();
      if (notes.length === 0) {
        const id = await notesCreate("Quick note");
        notes = await notesList();
        selectedId = id;
      } else {
        const targetId = preferId ?? selectedId;
        selectedId = notes.some((n) => n.id === targetId) ? targetId : notes[0].id;
      }
      syncDraft(notes.find((n) => n.id === selectedId));
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  function scheduleSave() {
    if (selectedId === null) return;
    const id = selectedId;
    if (saveTimer !== null) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      saveTimer = null;
      void notesSave(id, draftTitle, draftBody);
    }, 250);
  }

  function selectNote(id: number) {
    if (saveTimer !== null && selectedId !== null) {
      clearTimeout(saveTimer);
      saveTimer = null;
      void notesSave(selectedId, draftTitle, draftBody);
    }
    selectedId = id;
    syncDraft(notes.find((n) => n.id === id));
  }

  async function addNewNote() {
    const id = await notesCreate("Untitled");
    await reload(id);
  }

  async function removeCurrentNote() {
    if (selectedId === null) return;
    await notesDelete(selectedId);
    await reload(null);
  }

  async function addItem() {
    if (selectedId === null || !newItemText.trim()) return;
    await notesAddItem(selectedId, newItemText);
    newItemText = "";
    await reload(selectedId);
  }

  onMount(() => {
    void reload();
  });

  onDestroy(() => {
    if (saveTimer !== null && selectedId !== null) {
      clearTimeout(saveTimer);
      void notesSave(selectedId, draftTitle, draftBody);
    }
  });

  let activeNote = $derived(notes.find((n) => n.id === selectedId));
</script>

<div class="panel">
  <div class="sidebar">
    <div class="side-actions">
      <button type="button" onclick={() => void addNewNote()}>New note</button>
      {#if selectedId !== null}
        <button type="button" onclick={() => void removeCurrentNote()}>Delete</button>
      {/if}
    </div>
    <ul class="note-list">
      {#each notes as note (note.id)}
        <li>
          <button
            type="button"
            class="note-tab"
            class:selected={note.id === selectedId}
            onclick={() => selectNote(note.id)}
          >
            {note.title || "Untitled"}
          </button>
        </li>
      {/each}
    </ul>
  </div>

  <div class="editor">
    {#if errorMsg}
      <div class="muted error" role="alert">{errorMsg}</div>
    {:else if loading}
      <div class="muted">Loading notes...</div>
    {:else if activeNote}
      <input
        type="text"
        class="title-input"
        placeholder="Note title"
        bind:value={draftTitle}
        onfocus={() => void notchRequestFocus()}
        oninput={scheduleSave}
        aria-label="Note title"
      />
      <textarea
        class="body-input"
        placeholder="Write a note (auto-saved)..."
        bind:value={draftBody}
        onfocus={() => void notchRequestFocus()}
        oninput={scheduleSave}
        aria-label="Note body"
      ></textarea>

      <div class="checklist">
        <div class="add-item">
          <input
            type="text"
            placeholder="Add checklist item..."
            bind:value={newItemText}
            onfocus={() => void notchRequestFocus()}
            onkeydown={(e) => {
              if (e.key === "Enter") void addItem();
            }}
            aria-label="New checklist item"
          />
          <button type="button" onclick={() => void addItem()}>Add</button>
        </div>
        {#if activeNote.items.length > 0}
          <ul class="items">
            {#each activeNote.items as item (item.id)}
              <li class="check-row">
                <label>
                  <input
                    type="checkbox"
                    checked={item.done}
                    onchange={() => void notesToggleItem(item.id).then(() => reload(selectedId))}
                  />
                  <span class:done={item.done}>{item.text}</span>
                </label>
                <button
                  type="button"
                  class="del-item"
                  aria-label="Delete item"
                  onclick={() => void notesDeleteItem(item.id).then(() => reload(selectedId))}
                >
                  ×
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .panel {
    display: flex;
    gap: var(--space-2);
    height: 100%;
    min-height: 0;
  }

  .sidebar {
    width: 140px;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    border-right: 1px solid var(--border);
    padding-right: var(--space-2);
  }

  .side-actions {
    display: flex;
    gap: var(--space-1);
  }

  button {
    min-height: 28px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-muted);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .note-list {
    list-style: none;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .note-tab {
    width: 100%;
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .note-tab.selected {
    border-color: var(--accent);
    color: var(--text);
  }

  .editor {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  .title-input,
  .body-input,
  .add-item input {
    width: 100%;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-family: inherit;
    font-size: var(--text-xs);
    padding: var(--space-1) var(--space-2);
  }

  .title-input {
    font-size: var(--text-sm);
    font-weight: 600;
  }

  .body-input {
    flex: 1;
    resize: none;
    min-height: 60px;
  }

  .checklist {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    max-height: 110px;
  }

  .add-item {
    display: flex;
    gap: var(--space-1);
  }

  .items {
    list-style: none;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .check-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: var(--text-xs);
  }

  .check-row label {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    cursor: pointer;
  }

  .done {
    text-decoration: line-through;
    color: var(--text-muted);
  }

  .del-item {
    min-height: 22px;
    padding: 0 6px;
  }

  .muted {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }

  .error {
    color: var(--danger);
  }
</style>
