<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';

import type { TranslationItem } from '@/types';

import ContextViewerDialog from '@/components/modals/ContextViewerDialog.vue';
import { useWorkspace } from '@/composables/useWorkspace';
import { TranslationStatus } from '@/types';

const { t } = useI18n();
const ws = useWorkspace();

const props = defineProps<{
  items: TranslationItem[];
  selectedFile: string | null;
  currentPage: number;
  perPage: number;
}>();

const emit = defineEmits<{
  notify: [msg: string, color?: string];
  saved: [];
  'prev-page': [];
  'next-page': [];
}>();

// ── Editing state ─────────────────────────────────────────────────────────────
const editingId = ref<number | null>(null);
const editingTargetText = ref('');
const editingStatus = ref<number>(TranslationStatus.Unprocessed);

// ── Context viewer ────────────────────────────────────────────────────────────
const contextDialog = ref(false);
const contextXml = ref('');
const contextLine = ref(0);

// ── Status helpers ────────────────────────────────────────────────────────────
const STATUS_OPTIONS = [
  { value: null, title: t('translation.all') },
  { value: TranslationStatus.Unprocessed, title: t('translation.unprocessed') },
  { value: TranslationStatus.Translated, title: t('translation.translated') },
  { value: TranslationStatus.Skip, title: t('translation.skip') },
  { value: TranslationStatus.Review, title: t('translation.review') }
];

const STATUS_EDIT_OPTIONS = STATUS_OPTIONS.filter(o => o.value !== null);

const STATUS_COLORS: Record<number, string> = {
  [TranslationStatus.Unprocessed]: 'grey',
  [TranslationStatus.Translated]: 'success',
  [TranslationStatus.Skip]: 'warning',
  [TranslationStatus.Review]: 'error'
};

function statusLabel(s: number): string {
  return STATUS_OPTIONS.find(o => o.value === s)?.title ?? t('translation.unprocessed');
}

// ── Element name colorizer ────────────────────────────────────────────────────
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
  if (!props.selectedFile) {
    base.unshift({ title: t('translation.file'), key: 'file_path', width: 160, sortable: true });
  }
  return base;
});

// ── Edit actions ──────────────────────────────────────────────────────────────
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
    emit('saved');
    emit('notify', t('message.saved'));
  } catch (e) {
    emit('notify', String(e), 'error');
  }
}

async function showContext(item: TranslationItem) {
  try {
    const ctx = await ws.getRawXml(item.id);
    contextXml.value = ctx.xml;
    contextLine.value = ctx.line_number;
    contextDialog.value = true;
  } catch (e) {
    emit('notify', String(e), 'error');
  }
}
</script>

<template>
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
          @keyup.enter="saveEdit(item)"
          @keyup.esc="cancelEdit"
        />
      </template>
      <template v-else>
        <v-tooltip :text="t('translation.dblclickToEdit')" location="bottom">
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
          :items="STATUS_EDIT_OPTIONS"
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

    <!-- Bottom pagination slot -->
    <template v-if="items.length > 0" #bottom>
      <div class="d-flex justify-end align-center ga-2 pa-2">
        <v-tooltip :text="t('translation.prevPage')" location="bottom">
          <template #activator="{ props: tp }">
            <v-btn
              v-bind="tp"
              :disabled="currentPage === 0"
              icon="mdi-chevron-left"
              size="small"
              @click="emit('prev-page')"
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
              @click="emit('next-page')"
            />
          </template>
        </v-tooltip>
      </div>
    </template>
  </v-data-table>

  <!-- Context viewer dialog -->
  <ContextViewerDialog
    v-model="contextDialog"
    :xml-content="contextXml"
    :line-number="contextLine"
  />
</template>
