<script setup lang="ts">
import Codemirror from 'vue-codemirror6';
import { xml } from '@codemirror/lang-xml';
import { EditorView } from 'codemirror';
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';

const { t } = useI18n();

interface Props {
  modelValue: boolean;
  xmlContent: string;
  lineNumber: number;
}

const props = defineProps<Props>();
const emit = defineEmits<{
  'update:modelValue': [value: boolean];
}>();

const dialog = computed({
  get: () => props.modelValue,
  set: v => emit('update:modelValue', v)
});

const extensions = [xml(), EditorView.editable.of(false)];
</script>

<template>
  <v-dialog v-model="dialog" max-width="900" scrollable>
    <v-card>
      <v-card-title class="d-flex align-center">
        <v-icon icon="mdi-xml" class="mr-2" />
        {{ t('context.title') }}
        <v-spacer />
        <v-chip size="small" color="primary" class="mr-2">
          {{ t('context.line', { line: lineNumber }) }}
        </v-chip>
      </v-card-title>

      <v-divider />

      <v-card-text class="pa-0">
        <Codemirror
          :model-value="xmlContent"
          :extensions="extensions"
          style="height: 500px; font-size: 13px"
        />
      </v-card-text>

      <v-divider />

      <v-card-actions>
        <v-spacer />
        <v-btn color="primary" variant="tonal" @click="dialog = false">
          {{ t('context.close') }}
        </v-btn>
      </v-card-actions>
    </v-card>
  </v-dialog>
</template>
