<!--
NotesEditor.vue - Multi-line rich-text notes for patterns.

Edit mode uses a reduced QEditor toolbar (mobile-friendly). Read-only mode
renders the stored HTML through DOMPurify with a small tag allowlist.
-->
<template>
  <!-- Read-only: sanitized HTML, or an empty-state hint. -->
  <div v-if="readonly">
    <div v-if="!modelValue" class="text-caption text-muted">{{ t('fields.notes') }}: —</div>
    <!-- eslint-disable-next-line vue/no-v-html -- sanitized via DOMPurify in `safeHtml` -->
    <div v-else class="notes-render" v-html="safeHtml" />
  </div>

  <!-- Edit: reduced rich-text editor. The stored value is sanitized before it
       reaches the contenteditable, so pasted/stored markup is never raw. -->
  <q-editor
    v-else
    :model-value="safeEditorValue"
    :definitions="definitions"
    :toolbar="toolbar"
    min-height="6rem"
    @update:model-value="(value) => (modelValue = value || null)"
  />
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import DOMPurify from 'dompurify';

defineProps<{ readonly?: boolean }>();
const modelValue = defineModel<string | null>();

const { t } = useI18n();

/** Only the inline/list/heading tags the editor can produce survive sanitizing. */
const ALLOWED_TAGS = [
  'b',
  'strong',
  'i',
  'em',
  'u',
  's',
  'p',
  'br',
  'ul',
  'ol',
  'li',
  'h1',
  'h2',
  'h3',
  'div',
  'span',
];
const ALLOWED_ATTR: string[] = [];

/**
 * Sanitize HTML against the single shared allowlist. Clean input is returned
 * unchanged, so binding this to the editor is a no-op during normal typing.
 */
const sanitize = (html: string): string => DOMPurify.sanitize(html, { ALLOWED_TAGS, ALLOWED_ATTR });

/** Sanitized HTML safe to render via `v-html`. */
const safeHtml = computed(() => sanitize(modelValue.value ?? ''));

/** Sanitized HTML fed into the editor's contenteditable. */
const safeEditorValue = computed(() => sanitize(modelValue.value ?? ''));

/** Reduced, mobile-friendly toolbar: bold, italic, lists, heading, clear. */
const toolbar = [
  ['bold', 'italic'],
  ['unordered', 'ordered'],
  [
    {
      label: t('notesEditor.heading'),
      icon: 'title',
      list: 'no-icons',
      options: ['h1', 'h2', 'h3'],
    },
  ],
  ['removeFormat'],
];

const definitions = {
  unordered: {
    icon: 'format_list_bulleted',
    tip: t('notesEditor.listBullet'),
    list: 'no-icons',
    options: ['ul'],
  },
  ordered: {
    icon: 'format_list_numbered',
    tip: t('notesEditor.listNumbered'),
    list: 'no-icons',
    options: ['ol'],
  },
};
</script>

<style lang="scss" scoped>
.notes-render {
  color: var(--it-text);
  line-height: 1.5;
}
</style>
