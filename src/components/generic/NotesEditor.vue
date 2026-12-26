<!--
NotesEditor.vue - Multi-line rich-text notes for patterns and projects.

Edit mode uses a reduced QEditor toolbar (mobile-friendly). A separate
maximized q-dialog provides a distraction-free "fullscreen" editor; it binds the
same model, so closing keeps the text. Read-only mode renders the stored HTML
through DOMPurify with a small tag allowlist. Every editor path receives
sanitized HTML.
-->
<template>
  <!-- Read-only: sanitized HTML, or an empty-state hint. -->
  <div v-if="readonly">
    <div v-if="!modelValue" class="text-caption text-muted">{{ t('fields.notes') }}: —</div>
    <!-- eslint-disable-next-line vue/no-v-html -- sanitized via DOMPurify in `safeHtml` -->
    <div v-else class="notes-render" v-html="safeHtml" />
  </div>

  <!-- Edit: thin chrome row + reduced rich-text editor. The stored value is
       sanitized before it reaches the contenteditable, so it is never raw. -->
  <div v-else>
    <div class="row justify-end">
      <q-btn
        flat
        dense
        size="sm"
        icon="fullscreen"
        :label="t('notesEditor.fullscreen')"
        @click="dialogOpen = true"
      />
    </div>
    <q-editor
      :model-value="safeEditorValue"
      :definitions="definitions"
      :toolbar="toolbar"
      min-height="6rem"
      class="notes-editor"
      @update:model-value="(value) => (modelValue = value || null)"
    />
  </div>

  <!-- Fullscreen: a maximized dialog with its own editor bound to the same model.
       A dedicated dialog stacks correctly above the host dialog, unlike QEditor's
       in-place fullscreen (which detaches the node and breaks toolbar dropdowns). -->
  <q-dialog v-model="dialogOpen" maximized class="notes-fullscreen">
    <q-card class="notes-fullscreen-card column">
      <div class="row items-center q-pa-sm">
        <div class="text-subtitle2 glass-text col">{{ t('fields.notes') }}</div>
        <q-btn
          flat
          dense
          icon="close"
          :label="t('notesEditor.close')"
          @click="dialogOpen = false"
        />
      </div>
      <q-editor
        v-model="dialogEditorValue"
        :definitions="definitions"
        :toolbar="toolbar"
        class="notes-editor col"
      />
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import DOMPurify from 'dompurify';

defineProps<{ readonly?: boolean }>();
const modelValue = defineModel<string | null>();

const { t } = useI18n();

/** Whether the maximized fullscreen editor dialog is open. */
const dialogOpen = ref(false);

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

/** Sanitized HTML fed into the inline editor's contenteditable. */
const safeEditorValue = computed(() => sanitize(modelValue.value ?? ''));

/** Sanitized HTML fed into the fullscreen editor; writes back to the same model. */
const dialogEditorValue = computed({
  get: () => safeEditorValue.value,
  set: (value) => (modelValue.value = value || null),
});

/** Reduced, mobile-friendly toolbar: bold, italic, lists, heading, clear. */
const toolbar = [
  ['bold', 'italic'],
  ['unordered', 'ordered'],
  [
    {
      label: t('notesEditor.heading'),
      icon: 'title',
      list: 'no-icons',
      options: ['p', 'h1', 'h2', 'h3'],
    },
  ],
  ['removeFormat'],
];

// Quasar types `htmlTip` as `string`, but we only ever pass strings; the loose
// record type keeps the dropdown definitions simple to extend.
const definitions: Record<string, Record<string, unknown>> = {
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
  // Override Quasar's built-in h1/h2/h3: their `htmlTip` renders the real heading
  // tag (6rem) and overflows. We supply our own `htmlTip` that previews the actual
  // editor styling via the `.notes-h*` classes, plus a paragraph entry.
  p: {
    cmd: 'formatBlock',
    param: 'P',
    tip: t('notesEditor.paragraph'),
    htmlTip: `<span class="notes-h notes-h-p">${t('notesEditor.paragraph')}</span>`,
  },
  h1: {
    cmd: 'formatBlock',
    param: 'H1',
    tip: t('notesEditor.heading1'),
    htmlTip: `<span class="notes-h notes-h1">${t('notesEditor.heading1')}</span>`,
  },
  h2: {
    cmd: 'formatBlock',
    param: 'H2',
    tip: t('notesEditor.heading2'),
    htmlTip: `<span class="notes-h notes-h2">${t('notesEditor.heading2')}</span>`,
  },
  h3: {
    cmd: 'formatBlock',
    param: 'H3',
    tip: t('notesEditor.heading3'),
    htmlTip: `<span class="notes-h notes-h3">${t('notesEditor.heading3')}</span>`,
  },
};
</script>
