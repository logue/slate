<script setup lang="ts">
import { useI18n } from 'vue-i18n';

import type { FileListItem, WorkspaceInfo } from '@/types';

const { t } = useI18n();

defineProps<{
  fileList: FileListItem[];
  selectedFile: string | null;
  workspaceInfo: WorkspaceInfo;
}>();

const emit = defineEmits<{
  select: [filePath: string | null];
}>();

function fileBasename(path: string): string {
  return path.split('/').pop() ?? path;
}

function fileProgressColor(f: FileListItem): string {
  if (f.translated >= f.total && f.total > 0) return 'success';
  if (f.translated > 0) return 'warning';
  return 'grey';
}
</script>

<template>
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
        @click="emit('select', null)"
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
        @click="emit('select', f.file_path)"
      >
        <template #append>
          <v-chip :color="fileProgressColor(f)" size="x-small" variant="tonal">
            {{ `${f.translated}/${f.total}` }}
          </v-chip>
        </template>
      </v-list-item>
    </v-list>
  </v-card>
</template>
