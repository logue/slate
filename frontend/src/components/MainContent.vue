<script setup lang="ts">
import { useGlobalStore } from '@/store';
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';

import { openPath } from '@tauri-apps/plugin-opener';

import type { FileListItem, ItemFilter, TranslationItem, WorkspaceInfo } from '@/types';

import FileSidebar from '@/components/FileSidebar.vue';
import TranslationFilter from '@/components/TranslationFilter.vue';
import TranslationTable from '@/components/TranslationTable.vue';
import WorkspaceToolbar from '@/components/WorkspaceToolbar.vue';
import { useWorkspace } from '@/composables/useWorkspace';

const { t } = useI18n();
const globalStore = useGlobalStore();
const ws = useWorkspace();

// ── Workspace state ───────────────────────────────────────────────────────────
const workspaceInfo = ref<WorkspaceInfo | null>(null);
const workspacePath = ref('');
const enDirPath = ref('');
const outputDirPath = ref('');
const yamlPath = ref('');

// ── Language selection ────────────────────────────────────────────────────────
const targetLang = ref<string | null>(null);
const availableLangs = ref<string[]>([]);

/** Derive parent directory from the en dir path (strips last segment). */
function xuiParentDir(enDir: string): string {
  const sep = enDir.includes('/') ? '/' : '\\';
  return enDir.split(sep).slice(0, -1).join(sep);
}

async function detectLangs(enDir: string) {
  try {
    availableLangs.value = await ws.getAvailableLangs(xuiParentDir(enDir));
  } catch {
    availableLangs.value = [];
  }
}

async function applyLang() {
  if (!targetLang.value || !enDirPath.value) return;
  globalStore.setLoading(true);
  try {
    const count = await ws.loadLangToWorkspace(enDirPath.value, targetLang.value);
    workspaceInfo.value = await ws.openWorkspace(workspacePath.value);
    await loadFileList();
    await loadItems();
    notify(t('import.langApplied', { count, lang: targetLang.value }));
  } catch (e) {
    notify(String(e), 'error');
  } finally {
    globalStore.setLoading(false);
  }
}

// ── File list (sidebar) ───────────────────────────────────────────────────────
const fileList = ref<FileListItem[]>([]);
const selectedFile = ref<string | null>(null);

async function loadFileList() {
  try {
    fileList.value = await ws.getFileList();
  } catch {
    fileList.value = [];
  }
}

function selectFile(filePath: string | null) {
  selectedFile.value = filePath;
  filterFile.value = filePath;
  currentPage.value = 0;
  loadItems();
}

// ── Open XML files ────────────────────────────────────────────────────────────
function buildXuiFilePath(langDir: string, relPath: string): string {
  const sep = langDir.includes('/') ? '/' : '\\';
  return langDir + sep + relPath;
}

async function openSourceFile(relPath: string) {
  if (!enDirPath.value) return;
  try {
    await openPath(buildXuiFilePath(enDirPath.value, relPath));
  } catch (e) {
    notify(String(e), 'error');
  }
}

async function openTargetFile(relPath: string) {
  if (!enDirPath.value || !targetLang.value) return;
  const sep = enDirPath.value.includes('/') ? '/' : '\\';
  const langDir = xuiParentDir(enDirPath.value) + sep + targetLang.value;
  try {
    await openPath(buildXuiFilePath(langDir, relPath));
  } catch (e) {
    notify(String(e), 'error');
  }
}

// ── Filter & pagination ───────────────────────────────────────────────────────
const filterStatus = ref<number | null>(null);
const filterFile = ref<string | null>(null);
const searchText = ref('');
const currentPage = ref(0);
const perPage = ref(100);

// ── Items ─────────────────────────────────────────────────────────────────────
const items = ref<TranslationItem[]>([]);

// ── Snackbar ──────────────────────────────────────────────────────────────────
const snack = ref(false);
const snackText = ref('');
const snackColor = ref('success');

function notify(msg: string, color = 'success') {
  snackText.value = msg;
  snackColor.value = color;
  snack.value = true;
}

// ── Actions ───────────────────────────────────────────────────────────────────

/**
 * "Open en Directory" — the primary entry point.
 * 1. User picks the viewer project root (e.g. .../firestorm-src)
 * 2. The en directory is resolved automatically (indra/newview/skins/default/xui/en)
 * 3. A workspace path is derived automatically (~/Documents/slate/...)
 * 4. The workspace is opened/created
 * 5. If the workspace is brand-new (empty), the directory is imported immediately
 */
async function openXuiDirectory() {
  const projectRoot = await ws.pickDirectory();
  if (!projectRoot) return;

  globalStore.setLoading(true);
  try {
    const dir = await ws.resolveXuiEnDir(projectRoot);
    enDirPath.value = dir;
    await detectLangs(dir); // detect sibling language dirs

    const wsPath = await ws.resolveWorkspacePath(dir);
    workspacePath.value = wsPath;
    const info = await ws.openWorkspace(wsPath);
    workspaceInfo.value = info;

    if (info.item_count === 0) {
      // New workspace — auto-import (with selected language if any)
      const summary = await ws.importDirectory(dir, yamlPath.value || undefined, targetLang.value);
      // Refresh count
      workspaceInfo.value = await ws.openWorkspace(wsPath);
      notify(
        t('import.done', {
          files: summary.files_scanned,
          imported: summary.items_imported,
          skipped: summary.items_skipped
        })
      );
    } else {
      notify(t('message.success'));
    }

    await loadFileList();
    await loadItems();
  } catch (e) {
    notify(String(e), 'error');
  } finally {
    globalStore.setLoading(false);
  }
}

async function closeWorkspace() {
  await ws.closeWorkspace();
  workspaceInfo.value = null;
  items.value = [];
  fileList.value = [];
  selectedFile.value = null;
  filterFile.value = null;
  enDirPath.value = '';
  availableLangs.value = [];
  targetLang.value = null;
}

/** Re-import from the already-known en directory (for when source files change). */
async function reimportDirectory() {
  if (!enDirPath.value) {
    notify(t('import.noDirSelected'), 'warning');
    return;
  }
  globalStore.setLoading(true);
  try {
    const summary = await ws.importDirectory(
      enDirPath.value,
      yamlPath.value || undefined,
      targetLang.value
    );
    workspaceInfo.value = await ws.openWorkspace(workspacePath.value);
    await loadFileList();
    await loadItems();
    notify(
      t('import.done', {
        files: summary.files_scanned,
        imported: summary.items_imported,
        skipped: summary.items_skipped
      })
    );
  } catch (e) {
    notify(String(e), 'error');
  } finally {
    globalStore.setLoading(false);
  }
}

async function loadItems() {
  const filter: ItemFilter = {
    status: filterStatus.value ?? undefined,
    file_path: filterFile.value ?? undefined,
    search: searchText.value || undefined,
    page: currentPage.value,
    per_page: perPage.value
  };
  items.value = await ws.getItems(filter);
}

async function exportTranslations() {
  const outDir = await ws.pickDirectory();
  if (!outDir) return;
  outputDirPath.value = outDir;

  globalStore.setLoading(true);
  try {
    const summary = await ws.exportTranslations(enDirPath.value, outDir);
    notify(
      t('export.done', {
        files: summary.files_written,
        items: summary.items_exported
      })
    );
  } catch (e) {
    notify(String(e), 'error');
  } finally {
    globalStore.setLoading(false);
  }
}

async function applyFilters() {
  currentPage.value = 0;
  await loadItems();
}

async function nextPage() {
  currentPage.value++;
  await loadItems();
}

async function prevPage() {
  if (currentPage.value > 0) {
    currentPage.value--;
    await loadItems();
  }
}
</script>

<template>
  <v-container
    class="pa-4 d-flex flex-column"
    style="height: calc(100vh - var(--v-layout-top))"
    fluid
  >
    <!-- Toolbar -->
    <workspace-toolbar
      v-model:target-lang="targetLang"
      :workspace-info="workspaceInfo"
      :en-dir-path="enDirPath"
      :available-langs="availableLangs"
      :selected-file="selectedFile"
      class="mb-1"
      @click:open="openXuiDirectory"
      @click:reimport="reimportDirectory"
      @click:export="exportTranslations"
      @click:close="closeWorkspace"
      @click:apply-lang="applyLang"
      @click:open-source="openSourceFile"
      @click:open-target="openTargetFile"
    />

    <!-- No workspace banner -->
    <v-alert v-if="!workspaceInfo" type="info" variant="tonal" icon="mdi-information" class="mb-4">
      {{ t('workspace.openFirst') }}
    </v-alert>

    <!-- Main area: file sidebar + translation grid -->
    <v-row v-if="workspaceInfo" class="flex-grow-1" style="min-height: 0" no-gutters>
      <!-- ─── File list sidebar ─────────────────────────────────────────── -->
      <v-col cols="auto" style="width: 220px; min-width: 220px; overflow: hidden">
        <file-sidebar
          :file-list="fileList"
          :selected-file="selectedFile"
          :workspace-info="workspaceInfo"
          @select="selectFile"
        />
      </v-col>

      <!-- ─── Filters + grid + pagination ─────────────────────────────── -->
      <v-col class="pl-3 d-flex flex-column" style="min-width: 0">
        <translation-filter
          v-model:search-text="searchText"
          v-model:filter-status="filterStatus"
          class="mb-2 flex-grow-0"
          @apply="applyFilters"
        />

        <translation-table
          :items="items"
          :selected-file="selectedFile"
          :current-page="currentPage"
          :per-page="perPage"
          @notify="notify"
          @saved="loadFileList"
          @prev-page="prevPage"
          @next-page="nextPage"
        />
      </v-col>
    </v-row>

    <!-- Snackbar -->
    <v-snackbar v-model="snack" :color="snackColor" timeout="3000" location="bottom end">
      {{ snackText }}
      <template #actions>
        <v-btn variant="text" icon="mdi-close" @click="snack = false" />
      </template>
    </v-snackbar>
  </v-container>
</template>
