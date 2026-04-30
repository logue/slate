<script setup lang="ts">
import { useI18n } from 'vue-i18n';

import { TranslationStatus } from '@/types';

const { t } = useI18n();

const searchText = defineModel<string>('searchText', { default: '' });
const filterStatus = defineModel<number | null>('filterStatus', { default: null });

const emit = defineEmits<{
  apply: [];
}>();

const STATUS_OPTIONS = [
  { value: null, title: t('translation.all') },
  { value: TranslationStatus.Unprocessed, title: t('translation.unprocessed') },
  { value: TranslationStatus.Translated, title: t('translation.translated') },
  { value: TranslationStatus.Skip, title: t('translation.skip') },
  { value: TranslationStatus.Review, title: t('translation.review') }
];
</script>

<template>
  <v-row align="center" dense>
    <v-col cols="12" sm="5">
      <v-text-field
        v-model="searchText"
        :label="t('translation.search')"
        prepend-inner-icon="mdi-magnify"
        density="compact"
        variant="outlined"
        clearable
        hide-details
        @keyup.enter="emit('apply')"
        @click:clear="emit('apply')"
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
        @update:model-value="emit('apply')"
      />
    </v-col>

    <v-col cols="auto">
      <v-tooltip :text="t('button.refresh')" location="bottom">
        <template #activator="{ props: tp }">
          <v-btn v-bind="tp" icon="mdi-refresh" variant="text" @click="emit('apply')" />
        </template>
      </v-tooltip>
    </v-col>
  </v-row>
</template>
