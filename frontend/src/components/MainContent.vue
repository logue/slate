<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';

import ContextViewerDialog from '@/components/modals/ContextViewerDialog.vue';
import { useWorkspace } from '@/composables/useWorkspace';
import { useGlobalStore } from '@/store';
import { TranslationStatus } from '@/types';
import type { ItemFilter, TranslationItem, WorkspaceInfo } from '@/types';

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
    await loadItems();
    notify(t('import.langApplied', { count, lang: targetLang.value }));
  } catch (e) {
    notify(String(e), 'error');
  } finally {
    globalStore.setLoading(false);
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

// ── Table headers ─────────────────────────────────────────────────────────────
const headers = computed(() => [
  { title: t('translation.file'), key: 'file_path', width: 160, sortable: true },
  { title: t('translation.element'), key: 'element_name', width: 160, sortable: true },
  { title: t('translation.enText'), key: 'en_text', sortable: false },
  { title: t('translation.targetText'), key: 'target_text', sortable: false },
  { title: t('translation.status'), key: 'status', width: 120, sortable: true },
  { title: '', key: 'actions', width: 80, sortable: false }
]);

// ── Actions ───────────────────────────────────────────────────────────────────

/**
 * "Open en Directory" — the primary entry point.
 * 1. User picks the XUI en directory (e.g. .../xui/en)
 * 2. A workspace path is derived automatically (~/Documents/slate/...)
 * 3. The workspace is opened/created
 * 4. If the workspace is brand-new (empty), the directory is imported immediately
 */
async function openXuiDirectory() {
  const dir = await ws.pickXuiDirectory();
  if (!dir) return;

  enDirPath.value = dir;
  await detectLangs(dir); // detect sibling language dirs
  globalStore.setLoading(true);
  try {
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
  <v-container fluid class="pa-4">
    <!-- Toolbar -->
    <v-row dense class="mb-3" align="center">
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
        <v-tooltip location="bottom" :text="t('import.reimport')">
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
        <v-tooltip location="bottom" :text="t('export.button')">
          <template #activator="{ props: tp }">
            <v-btn
              v-bind="tp"
              prepend-icon="mdi-database-export"
              color="success"
              variant="tonal"
              :disabled="!workspaceInfo || !enDirPath"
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
        <v-tooltip location="bottom" :text="t('import.applyLang')">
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

      <v-col v-if="workspaceInfo" cols="auto">
        <v-chip prepend-icon="mdi-database" size="small" color="info" variant="tonal">
          {{ t('workspace.items', { count: workspaceInfo.item_count }) }}
        </v-chip>
      </v-col>

      <v-col v-if="workspaceInfo" cols="auto">
        <v-tooltip location="bottom" :text="t('workspace.close')">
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

    <!-- Filters -->
    <v-row v-if="workspaceInfo" dense class="mb-2" align="center">
      <v-col cols="12" sm="4">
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

      <v-col cols="12" sm="3">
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
        <v-tooltip location="bottom" :text="t('button.refresh')">
          <template #activator="{ props: tp }">
            <v-btn v-bind="tp" icon="mdi-refresh" variant="text" @click="applyFilters" />
          </template>
        </v-tooltip>
      </v-col>
    </v-row>

    <!-- Translation grid -->
    <v-data-table
      v-if="workspaceInfo"
      :headers="headers"
      :items="items"
      :items-per-page="-1"
      density="compact"
      class="elevation-1"
      fixed-header
      height="calc(100vh - 280px)"
    >
      <!-- File path: basename only -->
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
          <span class="text-body-2 cursor-pointer" @dblclick="startEdit(item)">
            {{ item.target_text || '—' }}
          </span>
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
            hide-details
            style="min-width: 110px"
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
          <v-tooltip location="bottom" :text="t('button.save')">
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
          <v-tooltip location="bottom" :text="t('button.cancel')">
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
          <v-tooltip location="bottom" :text="t('translation.edit')">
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
          <v-tooltip location="bottom" :text="t('translation.context')">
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
    <v-row v-if="workspaceInfo && items.length > 0" class="mt-2" justify="end">
      <v-col cols="auto" class="d-flex align-center ga-2">
        <v-tooltip location="bottom" :text="t('translation.prevPage')">
          <template #activator="{ props: tp }">
            <v-btn
              v-bind="tp"
              icon="mdi-chevron-left"
              size="small"
              :disabled="currentPage === 0"
              @click="prevPage"
            />
          </template>
        </v-tooltip>
        <span class="text-body-2">{{ t('translation.page') }} {{ currentPage + 1 }}</span>
        <v-tooltip location="bottom" :text="t('translation.nextPage')">
          <template #activator="{ props: tp }">
            <v-btn
              v-bind="tp"
              icon="mdi-chevron-right"
              size="small"
              :disabled="items.length < perPage"
              @click="nextPage"
            />
          </template>
        </v-tooltip>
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
