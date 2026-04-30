<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';

import type { WorkspaceInfo } from '@/types';

const { t } = useI18n();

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

const props = defineProps<{
  workspaceInfo: WorkspaceInfo | null;
  enDirPath: string;
  availableLangs: string[];
  selectedFile: string | null;
}>();

const targetLang = defineModel<string | null>('targetLang', { default: null });

const emit = defineEmits<{
  'click:open': [];
  'click:reimport': [];
  'click:export': [];
  'click:close': [];
  'click:apply-lang': [];
  'click:open-source': [filePath: string];
  'click:open-target': [filePath: string];
}>();

const langItems = computed(() =>
  props.availableLangs.map(code => ({
    value: code,
    title: Object.hasOwn(LANG_NAMES, code) ? `${LANG_NAMES[code]} (${code})` : code
  }))
);
</script>

<template>
  <v-toolbar color="transparent" class="px-0" flat>
    <v-tooltip location="bottom">
      <template #activator="{ props: tp }">
        <v-btn
          v-bind="tp"
          prepend-icon="mdi-folder-open"
          color="primary"
          variant="tonal"
          @click="emit('click:open')"
        >
          {{ t('workspace.open') }}
        </v-btn>
      </template>
      {{ t('workspace.openHint') }}
    </v-tooltip>

    <v-tooltip v-if="workspaceInfo && enDirPath" :text="t('import.reimport')" location="bottom">
      <template #activator="{ props: tp }">
        <v-btn
          v-bind="tp"
          prepend-icon="mdi-refresh"
          color="secondary"
          variant="tonal"
          class="ml-2"
          @click="emit('click:reimport')"
        >
          {{ t('import.reimport') }}
        </v-btn>
      </template>
    </v-tooltip>

    <v-tooltip :text="t('export.button')" location="bottom">
      <template #activator="{ props: tp }">
        <v-btn
          v-bind="tp"
          :disabled="!workspaceInfo || !enDirPath"
          prepend-icon="mdi-database-export"
          color="success"
          variant="tonal"
          class="ml-2"
          @click="emit('click:export')"
        >
          {{ t('export.button') }}
        </v-btn>
      </template>
    </v-tooltip>

    <v-spacer />

    <div v-if="availableLangs.length > 0" style="width: 190px">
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
    </div>

    <v-tooltip v-if="workspaceInfo && targetLang" :text="t('import.applyLang')" location="bottom">
      <template #activator="{ props: tp }">
        <v-btn
          v-bind="tp"
          icon="mdi-translate"
          color="secondary"
          variant="tonal"
          size="small"
          class="ml-2"
          @click="emit('click:apply-lang')"
        />
      </template>
    </v-tooltip>

    <!-- Open source / target XML buttons (visible when a file is selected) -->
    <template v-if="workspaceInfo && selectedFile">
      <v-tooltip :text="t('sidebar.openSource')" location="bottom">
        <template #activator="{ props: tp }">
          <v-btn
            v-bind="tp"
            prepend-icon="mdi-file-code"
            size="small"
            variant="tonal"
            class="ml-2"
            @click="emit('click:open-source', selectedFile!)"
          >
            {{ t('sidebar.openSourceShort') }}
          </v-btn>
        </template>
      </v-tooltip>

      <v-tooltip
        v-if="targetLang"
        :text="t('sidebar.openTarget', { lang: targetLang })"
        location="bottom"
      >
        <template #activator="{ props: tp }">
          <v-btn
            v-bind="tp"
            prepend-icon="mdi-file-code-outline"
            size="small"
            color="secondary"
            variant="tonal"
            class="ml-2"
            @click="emit('click:open-target', selectedFile!)"
          >
            {{ t('sidebar.openTargetShort', { lang: targetLang }) }}
          </v-btn>
        </template>
      </v-tooltip>
    </template>

    <v-chip
      v-if="workspaceInfo"
      prepend-icon="mdi-database"
      size="small"
      color="info"
      variant="tonal"
      class="ml-2"
    >
      {{ t('workspace.items', { count: workspaceInfo.item_count }) }}
    </v-chip>

    <v-tooltip v-if="workspaceInfo" :text="t('workspace.close')" location="bottom">
      <template #activator="{ props: tp }">
        <v-btn
          v-bind="tp"
          icon="mdi-close"
          size="small"
          variant="text"
          color="error"
          class="ml-1"
          @click="emit('click:close')"
        />
      </template>
    </v-tooltip>
  </v-toolbar>
</template>
