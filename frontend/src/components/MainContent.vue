<script setup lang="ts">
import { useGlobalStore } from '@/store';
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';

import { openPath } from '@tauri-apps/plugin-opener';

import type { FileListItem, ItemFilter, TranslationItem, WorkspaceInfo } from '@/types';

import ContextViewerDialog from '@/components/modals/ContextViewerDialog.vue';
import { useWorkspace } from '@/composables/useWorkspace';
import { TranslationStatus } from '@/types';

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
/** Human-readable names for known XUI language codes */
const LANG_NAMES: Record<string, string> = {
  az: 'Azərbaycanca',
  da: 'Dansk',
  de: 'Deutsch',
  es: 'Español',
  fr: 'Français',
  it: 'Italiano',
  ja: '日本語',
  ko: '한국어',
  pl: 'Polski',
  pt: 'Português',
  ru: 'Русский',
  tr: 'Türkçe',
  zt: '繁體中文'
};
const targetLang = ref<string | null>(null);
const availableLangs = ref<string[]>([]);

/** v-select items: code + display label */
const langItems = computed(() =>
  availableLangs.value.map(code => ({
    value: code,
    title: LANG_NAMES[code] ? `${LANG_NAMES[code]} (${code})` : code
  }))
);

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

function fileBasename(path: string): string {
  return path.split('/').pop() ?? path;
}

function fileProgressColor(f: FileListItem): string {
  if (f.translated >= f.total && f.total > 0) return 'success';
  if (f.translated > 0) return 'warning';
  return 'grey';
}

/**
 * Build the absolute path to a file in a XUI language directory.
 * `enDirPath` is e.g. `.../xui/en`, `relPath` is e.g. `floater_about.xml`.
 */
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
const totalItems = ref(0);

// ── Editing ───────────────────────────────────────────────────────────────────
const editingId = ref<number | null>(null);
const editingTargetText = ref('');
const editingStatus = ref<number>(TranslationStatus.Unprocessed);

// ── Context viewer ────────────────────────────────────────────────────────────
const contextDialog = ref(false);
const contextXml = ref('');
const contextLine = ref(0);

// ── Snackbar ──────────────────────────────────────────────────────────────────
const snack = ref(false);
const snackText = ref('');
const snackColor = ref('success');

function notify(msg: string, color = 'success') {
  snackText.value = msg;
  snackColor.value = color;
  snack.value = true;
}

// ── Status helpers ────────────────────────────────────────────────────────────
const STATUS_OPTIONS = [
  { value: null, title: t('translation.all') },
  { value: TranslationStatus.Unprocessed, title: t('translation.unprocessed') },
  { value: TranslationStatus.Translated, title: t('translation.translated') },
  { value: TranslationStatus.Skip, title: t('translation.skip') },
  { value: TranslationStatus.Review, title: t('translation.review') }
];

const STATUS_COLORS: Record<number, string> = {
  [TranslationStatus.Unprocessed]: 'grey',
  [TranslationStatus.Translated]: 'success',
  [TranslationStatus.Skip]: 'warning',
  [TranslationStatus.Review]: 'error'
};

function statusLabel(s: number): string {
  return STATUS_OPTIONS.find(o => o.value === s)?.title ?? t('translation.unprocessed');
}

// ── Element name colorizer ──────────────────────────────────────────────────────
type ParsedElement = { tag: string; sep: '@' | '#' | null; attr: string };

function parseElementName(name: string): ParsedElement {
  const atIdx = name.indexOf('@');
  const hashIdx = name.indexOf('#');
  if (atIdx !== -1) return { tag: name.slice(0, atIdx), sep: '@', attr: name.slice(atIdx + 1) };
  if (hashIdx !== -1)
    return { tag: name.slice(0, hashIdx), sep: '#', attr: name.slice(hashIdx + 1) };
  return { tag: name, sep: null, attr: '' };
}

// ── Table headers ─────────────────────────────────────────────────────────────
const headers = computed(() => {
  const base = [
    { title: t('translation.element'), key: 'element_name', width: 180, sortable: true },
    { title: t('translation.enText'), key: 'en_text', sortable: false },
    { title: t('translation.targetText'), key: 'target_text', sortable: false },
    { title: t('translation.status'), key: 'status', width: 120, sortable: true },
    { title: '', key: 'actions', width: 80, sortable: false }
  ];
  // ファイルが未選択（全件表示）の場合のみ file_path 列を先頭に追加
  if (!selectedFile.value) {
    base.unshift({ title: t('translation.file'), key: 'file_path', width: 160, sortable: true });
  }
  return base;
});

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
  totalItems.value = workspaceInfo.value?.item_count ?? 0;
}

function startEdit(item: TranslationItem) {
  editingId.value = item.id;
  editingTargetText.value = item.target_text ?? '';
  editingStatus.value = item.status;
}

function cancelEdit() {
  editingId.value = null;
}

async function saveEdit(item: TranslationItem) {
  try {
    await ws.updateItem(item.id, editingTargetText.value, editingStatus.value);
    item.target_text = editingTargetText.value;
    item.status = editingStatus.value;
    editingId.value = null;
    await loadFileList();
    notify(t('message.saved'));
  } catch (e) {
    notify(String(e), 'error');
  }
}

async function showContext(item: TranslationItem) {
  try {
    const ctx = await ws.getRawXml(item.id);
    contextXml.value = ctx.xml;
    contextLine.value = ctx.line_number;
    contextDialog.value = true;
  } catch (e) {
    notify(String(e), 'error');
  }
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
    fluid
    style="height: calc(100vh - var(--v-layout-top))"
  >
    <!-- Toolbar -->
    <v-row class="mb-3" align="center" dense>
      <v-col cols="auto">
        <v-tooltip location="bottom">
          <template #activator="{ props: tooltipProps }">
            <v-btn
              v-bind="tooltipProps"
              prepend-icon="mdi-folder-open"
              color="primary"
              variant="tonal"
              @click="openXuiDirectory"
            >
              {{ t('workspace.open') }}
            </v-btn>
          </template>
          {{ t('workspace.openHint') }}
        </v-tooltip>
      </v-col>

      <v-col v-if="workspaceInfo && enDirPath" cols="auto">
        <v-tooltip :text="t('import.reimport')" location="bottom">
          <template #activator="{ props: tp }">
            <v-btn
              v-bind="tp"
              prepend-icon="mdi-refresh"
              color="secondary"
              variant="tonal"
              @click="reimportDirectory"
            >
              {{ t('import.reimport') }}
            </v-btn>
          </template>
        </v-tooltip>
      </v-col>

      <v-col cols="auto">
        <v-tooltip :text="t('export.button')" location="bottom">
          <template #activator="{ props: tp }">
            <v-btn
              v-bind="tp"
              :disabled="!workspaceInfo || !enDirPath"
              prepend-icon="mdi-database-export"
              color="success"
              variant="tonal"
              @click="exportTranslations"
            >
              {{ t('export.button') }}
            </v-btn>
          </template>
        </v-tooltip>
      </v-col>

      <v-spacer />

      <!-- Language selector -->
      <v-col v-if="availableLangs.length > 0" cols="auto" style="min-width: 190px">
        <v-select
          v-model="targetLang"
          :items="langItems"
          :label="t('import.targetLang')"
          item-title="title"
          item-value="value"
          density="compact"
          variant="outlined"
          hide-details
          clearable
        />
      </v-col>

      <v-col v-if="workspaceInfo && targetLang" cols="auto">
        <v-tooltip :text="t('import.applyLang')" location="bottom">
          <template #activator="{ props: tp }">
            <v-btn
              v-bind="tp"
              icon="mdi-translate"
              color="secondary"
              variant="tonal"
              size="small"
              @click="applyLang"
            />
          </template>
        </v-tooltip>
      </v-col>

      <!-- Open source / target XML buttons (visible when a file is selected) -->
      <template v-if="workspaceInfo && selectedFile">
        <v-col cols="auto">
          <v-tooltip :text="t('sidebar.openSource')" location="bottom">
            <template #activator="{ props: tp }">
              <v-btn
                v-bind="tp"
                prepend-icon="mdi-file-code"
                size="small"
                variant="tonal"
                @click="openSourceFile(selectedFile)"
              >
                {{ t('sidebar.openSourceShort') }}
              </v-btn>
            </template>
          </v-tooltip>
        </v-col>
        <v-col v-if="targetLang" cols="auto">
          <v-tooltip :text="t('sidebar.openTarget', { lang: targetLang })" location="bottom">
            <template #activator="{ props: tp }">
              <v-btn
                v-bind="tp"
                prepend-icon="mdi-file-code-outline"
                size="small"
                color="secondary"
                variant="tonal"
                @click="openTargetFile(selectedFile)"
              >
                {{ t('sidebar.openTargetShort', { lang: targetLang }) }}
              </v-btn>
            </template>
          </v-tooltip>
        </v-col>
      </template>

      <v-col v-if="workspaceInfo" cols="auto">
        <v-chip prepend-icon="mdi-database" size="small" color="info" variant="tonal">
          {{ t('workspace.items', { count: workspaceInfo.item_count }) }}
        </v-chip>
      </v-col>

      <v-col v-if="workspaceInfo" cols="auto">
        <v-tooltip :text="t('workspace.close')" location="bottom">
          <template #activator="{ props: tp }">
            <v-btn
              v-bind="tp"
              icon="mdi-close"
              size="small"
              variant="text"
              color="error"
              @click="closeWorkspace"
            />
          </template>
        </v-tooltip>
      </v-col>
    </v-row>

    <!-- No workspace banner -->
    <v-alert v-if="!workspaceInfo" type="info" variant="tonal" icon="mdi-information" class="mb-4">
      {{ t('workspace.openFirst') }}
    </v-alert>

    <!-- Main area: file sidebar + translation grid -->
    <v-row v-if="workspaceInfo" class="flex-grow-1" style="min-height: 0" no-gutters>
      <!-- ─── File list sidebar ─────────────────────────────────────────── -->
      <v-col cols="auto" style="width: 220px; min-width: 220px; overflow: hidden">
        <v-card variant="outlined" height="100%" class="d-flex flex-column">
          <v-card-subtitle class="py-2 px-3 text-caption font-weight-bold">
            {{ t('translation.files') }}
          </v-card-subtitle>
          <v-divider />
          <v-list density="compact" class="overflow-y-auto flex-grow-1 py-1" nav>
            <!-- All files -->
            <v-list-item
              :active="selectedFile === null"
              :title="t('translation.allFiles')"
              active-color="primary"
              prepend-icon="mdi-file-multiple-outline"
              rounded="lg"
              @click="selectFile(null)"
            >
              <template #append>
                <v-chip size="x-small" color="info" variant="tonal">
                  {{ workspaceInfo.item_count }}
                </v-chip>
              </template>
            </v-list-item>

            <v-divider class="my-1" />

            <!-- Individual files -->
            <v-list-item
              v-for="f in fileList"
              :key="f.file_path"
              :active="selectedFile === f.file_path"
              :title="fileBasename(f.file_path)"
              active-color="primary"
              rounded="lg"
              @click="selectFile(f.file_path)"
            >
              <template #append>
                <v-chip :color="fileProgressColor(f)" size="x-small" variant="tonal">
                  {{ `${f.translated}/${f.total}` }}
                </v-chip>
              </template>
            </v-list-item>
          </v-list>
        </v-card>
      </v-col>

      <!-- ─── Filters + grid + pagination ─────────────────────────────── -->
      <v-col class="pl-3 d-flex flex-column" style="min-width: 0">
        <!-- Filters -->
        <v-row class="mb-2 flex-grow-0" align="center" dense>
          <v-col cols="12" sm="5">
            <v-text-field
              v-model="searchText"
              :label="t('translation.search')"
              prepend-inner-icon="mdi-magnify"
              density="compact"
              variant="outlined"
              clearable
              hide-details
              @keyup.enter="applyFilters"
              @click:clear="applyFilters"
            />
          </v-col>

          <v-col cols="12" sm="4">
            <v-select
              v-model="filterStatus"
              :label="t('translation.filterStatus')"
              :items="STATUS_OPTIONS"
              item-title="title"
              item-value="value"
              density="compact"
              variant="outlined"
              hide-details
              clearable
              @update:model-value="applyFilters"
            />
          </v-col>

          <v-col cols="auto">
            <v-tooltip :text="t('button.refresh')" location="bottom">
              <template #activator="{ props: tp }">
                <v-btn v-bind="tp" icon="mdi-refresh" variant="text" @click="applyFilters" />
              </template>
            </v-tooltip>
          </v-col>
        </v-row>

        <!-- Translation grid -->
        <v-data-table
          :headers="headers"
          :items="items"
          :items-per-page="-1"
          density="compact"
          class="elevation-1 flex-grow-1"
          height="100%"
          fixed-header
        >
          <!-- element_name: colorized (tag / @attr / #text) -->
          <template #[`item.element_name`]="{ item }">
            <span class="text-body-2 text-no-wrap">
              <span>{{ parseElementName(item.element_name).tag }}</span>
              <template v-if="parseElementName(item.element_name).sep === '@'">
                <span class="text-deep-orange-darken-1 font-weight-bold">@</span>
                <span class="text-indigo-darken-1">
                  {{ parseElementName(item.element_name).attr }}
                </span>
              </template>
              <template v-else-if="parseElementName(item.element_name).sep === '#'">
                <span class="text-green-darken-2 font-weight-bold">#</span>
                <span class="text-teal-darken-1">
                  {{ parseElementName(item.element_name).attr }}
                </span>
              </template>
            </span>
          </template>

          <!-- File path: basename only (shown only in "All" mode) -->
          <template #[`item.file_path`]="{ item }">
            <span class="text-caption text-truncate" style="max-width: 150px; display: block">
              {{ item.file_path.split('/').pop() ?? item.file_path }}
            </span>
          </template>

          <!-- en_text -->
          <template #[`item.en_text`]="{ item }">
            <span class="text-body-2">{{ item.en_text }}</span>
          </template>

          <!-- target_text: editable inline -->
          <template #[`item.target_text`]="{ item }">
            <template v-if="editingId === item.id">
              <v-text-field
                v-model="editingTargetText"
                density="compact"
                variant="underlined"
                hide-details
                autofocus
                @keyup.enter="saveEdit(item)"
                @keyup.esc="cancelEdit"
              />
            </template>
            <template v-else>
              <v-tooltip location="bottom" :text="t('translation.dblclickToEdit')">
                <template #activator="{ props: tp }">
                  <v-btn
                    v-bind="tp"
                    :text="item.target_text || '—'"
                    variant="text"
                    class="text-body-2 text-left"
                    style="padding: 0; width: 100%"
                    @dblclick="startEdit(item)"
                  />
                </template>
              </v-tooltip>
            </template>
          </template>

          <!-- Status chip -->
          <template #[`item.status`]="{ item }">
            <template v-if="editingId === item.id">
              <v-select
                v-model="editingStatus"
                :items="STATUS_OPTIONS.filter(o => o.value !== null)"
                item-title="title"
                item-value="value"
                density="compact"
                variant="underlined"
                style="min-width: 110px"
                hide-details
              />
            </template>
            <template v-else>
              <v-chip :color="STATUS_COLORS[item.status] ?? 'grey'" size="x-small" variant="tonal">
                {{ statusLabel(item.status) }}
              </v-chip>
            </template>
          </template>

          <!-- Actions -->
          <template #[`item.actions`]="{ item }">
            <template v-if="editingId === item.id">
              <v-tooltip :text="t('button.save')" location="bottom">
                <template #activator="{ props: tp }">
                  <v-btn
                    v-bind="tp"
                    icon="mdi-check"
                    size="x-small"
                    color="success"
                    variant="text"
                    @click="saveEdit(item)"
                  />
                </template>
              </v-tooltip>
              <v-tooltip :text="t('button.cancel')" location="bottom">
                <template #activator="{ props: tp }">
                  <v-btn
                    v-bind="tp"
                    icon="mdi-close"
                    size="x-small"
                    color="error"
                    variant="text"
                    @click="cancelEdit"
                  />
                </template>
              </v-tooltip>
            </template>
            <template v-else>
              <v-tooltip :text="t('translation.edit')" location="bottom">
                <template #activator="{ props: tp }">
                  <v-btn
                    v-bind="tp"
                    icon="mdi-pencil"
                    size="x-small"
                    variant="text"
                    @click="startEdit(item)"
                  />
                </template>
              </v-tooltip>
              <v-tooltip :text="t('translation.context')" location="bottom">
                <template #activator="{ props: tp }">
                  <v-btn
                    v-bind="tp"
                    icon="mdi-code-braces"
                    size="x-small"
                    variant="text"
                    @click="showContext(item)"
                  />
                </template>
              </v-tooltip>
            </template>
          </template>
        </v-data-table>

        <!-- Pagination -->
        <v-row v-if="items.length > 0" class="mt-2 flex-grow-0" justify="end">
          <v-col cols="auto" class="d-flex align-center ga-2">
            <v-tooltip :text="t('translation.prevPage')" location="bottom">
              <template #activator="{ props: tp }">
                <v-btn
                  v-bind="tp"
                  :disabled="currentPage === 0"
                  icon="mdi-chevron-left"
                  size="small"
                  @click="prevPage"
                />
              </template>
            </v-tooltip>
            <span class="text-body-2">{{ t('translation.page') }} {{ currentPage + 1 }}</span>
            <v-tooltip :text="t('translation.nextPage')" location="bottom">
              <template #activator="{ props: tp }">
                <v-btn
                  v-bind="tp"
                  :disabled="items.length < perPage"
                  icon="mdi-chevron-right"
                  size="small"
                  @click="nextPage"
                />
              </template>
            </v-tooltip>
          </v-col>
        </v-row>
      </v-col>
    </v-row>

    <!-- Context viewer dialog -->
    <ContextViewerDialog
      v-model="contextDialog"
      :xml-content="contextXml"
      :line-number="contextLine"
    />

    <!-- Snackbar -->
    <v-snackbar v-model="snack" :color="snackColor" timeout="3000" location="bottom end">
      {{ snackText }}
      <template #actions>
        <v-btn variant="text" icon="mdi-close" @click="snack = false" />
      </template>
    </v-snackbar>
  </v-container>
</template>
