<template>
  <!--
    GenericInputs.vue
    Generisches Formular zum Erstellen/Bearbeiten von Entitäten.
    Rendert Felder basierend auf einem Schema-Array und zeigt
    bei Bedarf eine Lade-Überlagerung (LoadingOverlay) an.
  -->
  <div class="generic-inputs-wrapper" style="position: relative">
    <!-- Loading-Overlay für Save-Vorgänge (Base64-Konvertierung + Backend-Aufruf) -->
    <LoadingOverlay :loading="loading" :label="computedLoadingLabel" :absolute="true" />

    <q-card class="glass border-radius-all">
      <q-toolbar v-if="title">{{ title }}</q-toolbar>
      <!--
      Dialog-Inhaltsbereich: Die Feldanordnung (gestapelt, ab md zweispaltig) kommt aus
      `.dialog-fields` in app.scss. Jedes Feld wird in eine volle Breite (`class="dialog-field"`)
      gesetzt, damit es nicht horizontal über den Card-Rahmen hinausragt und keine horizontale
      Scrollleiste entsteht.
    -->
      <q-card-section class="dialog-fields">
        <div
          v-for="field in schema"
          :key="field.key"
          :class="['dialog-field', { 'dialog-field--wide': field.wide }]"
        >
          <!-- Photo/image upload for fabrics and projects -->
          <div v-if="field.type == 'fotoPath'" class="column items-center">
            <GenericPhoto
              v-model="modelCopy[field.key]"
              :preview-path="modelCopy.fotoPreviewPath"
              :subdir="field.subdir || 'fabric'"
              :readonly="readonly"
              @update:file="updateFile"
              @update:path="setSinglePath"
              @update:processing="setFieldProcessing"
            />
          </div>
          <!-- PDF upload for patterns (GenericFile) -->
          <div v-else-if="field.type == 'filePath'" class="column items-center" style="width: 100%">
            <GenericFile
              v-model="modelCopy[field.key]"
              v-model:names="modelCopy.displayNames"
              :readonly="readonly"
              :initial-new-paths="initialNewPaths"
              :initial-names="initialNames"
              @update:paths="(paths) => ((modelCopy as any).newFilePaths = paths)"
              @update:main="(p) => ((modelCopy as any).mainFilePath = p)"
              @update:processing="setFieldProcessing"
            />
          </div>
          <KindOfFabricSelect
            v-else-if="field.type == 'KindOfFabricSelect'"
            v-model="modelCopy[field.key]"
            :readonly="readonly"
          />
          <PersonSelect
            v-else-if="field.type == 'PersonSelect'"
            v-model="modelCopy[field.key]"
            :label="t(field.label)"
            :readonly="readonly || field.readonly === true"
          />
          <div v-else-if="field.type == 'measurements'" class="q-pa-sm">
            <BodyMeasurements
              v-model="modelCopy[field.key]"
              :readonly="readonly || field.readonly === true"
              @update:invalid="setFieldInvalid"
            />
          </div>
          <FabricSelect
            v-else-if="field.type == 'ModifyFabrics'"
            v-model="modelCopy[field.key]"
            :label="t(field.label)"
            :type="field.type"
            :readonly="readonly || field.readonly === true"
            :classes="'column'"
            :subclass="'q-gutter-sm'"
          />
          <div v-else-if="field.type == 'ProjectPatterns'" class="q-pa-sm">
            <ProjectPatternsField v-model="modelCopy[field.key]" :readonly="readonly" />
          </div>
          <!-- Size input: chip picker or free-text parser (patterns). -->
          <div v-else-if="field.type == 'sizes'" class="q-pa-sm">
            <div class="text-caption text-muted q-mb-xs">{{ t(field.label) }}</div>
            <SizeInput
              v-model="modelCopy[field.key]"
              :readonly="readonly"
              @update:invalid="setFieldInvalid"
            />
          </div>
          <div v-else-if="field.type == 'categories'" class="q-pa-sm">
            <div class="text-caption text-muted q-mb-xs">{{ t(field.label) }}</div>
            <CategoryChips
              v-model="modelCopy[field.key]"
              :readonly="readonly || field.readonly === true"
            />
          </div>
          <!-- Rich-text notes (patterns and projects). -->
          <div v-else-if="field.type == 'notes'" class="q-pa-sm">
            <div class="text-caption text-muted q-mb-xs">{{ t(field.label) }}</div>
            <NotesEditor v-model="modelCopy[field.key]" :readonly="readonly" />
          </div>
          <div
            v-else-if="field.type == 'MultipleFotos'"
            class="column items-center"
            style="width: 100%"
          >
            <GenericMultiPhoto
              v-model="modelCopy[field.key]"
              subdir="project"
              :readonly="readonly"
              :previewPaths="modelCopy.fotoPreviewPaths"
              @update:files="updateMultiFiles"
              @update:paths="updateMultiPaths"
              @update:processing="setFieldProcessing"
            />
          </div>
          <!-- Placeholder for project selection (TODO: implement ProjectSelect component) -->
          <div v-else-if="field.type == 'ModifyProjects'" class="q-pa-sm text-muted text-center">
            <q-chip v-if="modelCopy[field.key]?.length > 0" color="primary" text-color="white">
              {{ t('patterns.assigned', { count: modelCopy[field.key].length }) }}
            </q-chip>
            <div v-else class="text-caption">{{ t('patterns.noneAssigned') }}</div>
          </div>
          <!-- Read-only overview: cost spent per assigned fabric. -->
          <div v-else-if="field.type == 'FabricCosts' && readonly" class="q-pa-sm">
            <div class="text-caption text-muted q-mb-xs">{{ t(field.label) }}</div>
            <div v-if="fabricCostRows.length === 0" class="text-caption">
              {{ t('projects.noFabricCosts') }}
            </div>
            <q-list v-else dense class="glass border-radius-all">
              <q-item v-for="(row, i) in fabricCostRows" :key="i">
                <q-item-section avatar>
                  <q-avatar rounded size="36px">
                    <q-img
                      v-if="row.fotoPreviewPath"
                      :src="convertFileSrc(row.fotoPreviewPath)"
                      fit="cover"
                    />
                    <q-icon v-else name="inventory_2" size="18px" />
                  </q-avatar>
                </q-item-section>
                <!-- Two lines so a long name never overlaps the amounts on narrow screens;
                     both lines ellipsize instead of overflowing. -->
                <q-item-section>
                  <q-item-label lines="1">{{ row.fabricName || '—' }}</q-item-label>
                  <q-item-label caption lines="1">{{ fabricCostSubtitle(row) }}</q-item-label>
                </q-item-section>
              </q-item>
              <q-item v-if="fabricCostTotal != null">
                <q-item-section class="text-weight-bold">{{
                  t('fields.totalCosts')
                }}</q-item-section>
                <q-item-section side class="text-weight-bold">
                  {{ formatCurrency(fabricCostTotal, settings.currency, settings.locale) }}
                </q-item-section>
              </q-item>
            </q-list>
          </div>
          <q-input
            v-else-if="field.type == 'number'"
            :model-value="inputValue(field)"
            :label="inputLabel(field)"
            :type="field.type"
            :readonly="readonly || field.readonly"
            @update:model-value="(val) => onNumberInput(field, val)"
          />
          <!-- Date field: type in the local format (e.g. 16.12.2026) or pick from the
               calendar; both are stored canonically as ISO `YYYY-MM-DD`. -->
          <q-input
            v-else-if="field.type == 'date'"
            :model-value="dateText(field)"
            :label="t(field.label)"
            :readonly="readonly || field.readonly === true"
            :rules="[dateRule]"
            @update:model-value="(val) => onDateText(field, val)"
          >
            <template #append>
              <q-icon v-if="!(readonly || field.readonly)" name="event" class="cursor-pointer">
                <q-popup-proxy cover transition-show="scale" transition-hide="scale">
                  <q-date
                    :model-value="dateIso(field)"
                    mask="YYYY-MM-DD"
                    @update:model-value="(val) => onDateInput(field, val)"
                  >
                    <div class="row items-center justify-end">
                      <q-btn
                        v-close-popup
                        class="glass-btn glass-bg-primary glass-text border-radius-all"
                        :label="t('common.confirm')"
                      />
                    </div>
                  </q-date>
                </q-popup-proxy>
              </q-icon>
            </template>
          </q-input>
          <SuggestInput
            v-else-if="field.type == 'text' && field.suggestions"
            v-model="modelCopy[field.key]"
            :label="t(field.label)"
            :source="field.suggestions"
            :readonly="readonly || field.readonly"
          />
          <!-- Only `text` uses the plain input; a non-scalar field (e.g. `fabricCosts`)
               must never fall through here, or it would render `[object Object]` and a
               stray edit would corrupt the saved payload. -->
          <q-input
            v-else-if="field.type == 'text'"
            v-model="modelCopy[field.key]"
            :label="t(field.label)"
            :readonly="readonly || field.readonly"
          />
        </div>
      </q-card-section>
      <q-card-actions left>
        <template v-if="readonly">
          <q-btn
            class="glass-btn glass-bg-primary glass-text border-radius-all"
            :label="t('common.edit')"
            @click="emits('edit')"
          />
          <q-btn
            class="glass-btn glass-text border-radius-all"
            :label="t('common.close')"
            @click="emits('cancel')"
          />
        </template>
        <template v-else>
          <q-btn
            v-if="deletable"
            class="glass-btn glass-bg-negative glass-text border-radius-all"
            :label="t('common.delete')"
            @click="deleteModelValue"
          >
          </q-btn>
          <q-btn
            class="glass-btn glass-text border-radius-all"
            :label="t('common.cancel')"
            @click="emits('cancel')"
          />
          <q-btn
            class="glass-btn glass-bg-primary glass-text border-radius-all"
            :label="t('common.save')"
            :disable="loading || fieldProcessing || fieldInvalid || hasInvalidDate"
            @click="saveModelValue"
          ></q-btn>
        </template>
      </q-card-actions>
    </q-card>
  </div>
  <!-- /.generic-inputs-wrapper -->
</template>
<script setup lang="ts" generic="T extends Record<string, any>">
import { ref, watch, computed } from 'vue';
import KindOfFabricSelect from '../kindOfFabric/KindOfFabricSelect.vue';
import GenericPhoto from './GenericPhoto.vue';
import GenericFile from './GenericFile.vue';
import GenericMultiPhoto from './GenericMultiPhoto.vue';
import SuggestInput from './SuggestInput.vue';
import LoadingOverlay from './LoadingOverlay.vue';
import type {
  FieldConfigFabric,
  FieldConfigKindOfFabric,
  FieldConfigProject,
  FieldConfigPattern,
  FieldConfigPerson,
} from './genericType';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import FabricSelect from '../fabrics/FabricSelect.vue';
import ProjectPatternsField from '../patterns/ProjectPatternsField.vue';
import SizeInput from '../patterns/SizeInput.vue';
import CategoryChips from '../patterns/CategoryChips.vue';
import NotesEditor from './NotesEditor.vue';
import BodyMeasurements from 'src/components/persons/BodyMeasurements.vue';
import PersonSelect from 'src/components/persons/PersonSelect.vue';
import { useSettingsStore } from 'src/stores/settingsStore';
import {
  formatCurrency,
  formatUnitValue,
  fromMeters,
  priceFromMeters,
  priceToMeters,
  savePhotoToDisk,
  toMeters,
} from 'src/utils';

const { t } = useI18n();
const settings = useSettingsStore();

/** Length/width are stored canonically in meters but shown/entered in the user's unit. */
const isLengthField = (key: string): boolean => key === 'length' || key === 'width';
const unitFor = (key: string) => (key === 'width' ? settings.widthUnit : settings.lengthUnit);

/**
 * Which of the two linked price fields the user edited last. The other one is
 * derived: `costs` is stored as price per meter, `totalCosts` as the amount paid.
 */
const priceSource = ref<'total' | 'unit'>('total');

const isBlank = (val: unknown): boolean =>
  val === null || val === '' || val === undefined || Number.isNaN(Number(val));

/** Current length in canonical meters, or null when unknown. */
const lengthMeters = (): number | null => {
  const value = (modelCopy.value as Record<string, unknown>).length;
  return typeof value === 'number' ? value : null;
};

/** Derive price-per-meter from the total paid. */
const deriveCostsFromTotal = () => {
  const copy = modelCopy.value as Record<string, unknown>;
  const length = lengthMeters();
  const total = copy.totalCosts;
  copy.costs = typeof total === 'number' && length != null && length > 0 ? total / length : null;
};

/** Derive the total paid from the price-per-meter. */
const deriveTotalFromCosts = () => {
  const copy = modelCopy.value as Record<string, unknown>;
  const length = lengthMeters();
  const costs = copy.costs;
  copy.totalCosts = typeof costs === 'number' && length != null ? costs * length : null;
};

const inputValue = (field: { key: string }): string | number => {
  const value = (modelCopy.value as Record<string, unknown>)[field.key];
  if (isLengthField(field.key)) {
    return value == null ? '' : Number(fromMeters(Number(value), unitFor(field.key)).toFixed(2));
  }
  // Price per unit is stored per meter; show it in the configured length unit.
  if (field.key === 'costs') {
    return value == null
      ? ''
      : Number(priceFromMeters(Number(value), settings.lengthUnit).toFixed(2));
  }
  // Other money fields must be rounded too: rows written by older builds hold the
  // widened f32 value (e.g. 12.989999771118164), which would otherwise appear raw.
  if (field.key === 'totalCosts' || field.key === 'price') {
    return value == null ? '' : Number(Number(value).toFixed(2));
  }
  return (value ?? '') as string | number;
};

const inputLabel = (field: { key: string; label: string }): string => {
  const base = t(field.label);
  if (isLengthField(field.key)) return `${base} (${unitFor(field.key)})`;
  if (field.key === 'costs') return `${base} (${settings.currency}/${settings.lengthUnit})`;
  if (field.key === 'totalCosts') return `${base} (${settings.currency})`;
  return base;
};

const onNumberInput = (field: { key: string }, val: number | string | null) => {
  const copy = modelCopy.value as Record<string, unknown>;
  if (isLengthField(field.key)) {
    copy[field.key] = isBlank(val) ? null : toMeters(Number(val), unitFor(field.key));
    // A changed fabric length re-derives the linked price field.
    if (field.key === 'length') {
      if (priceSource.value === 'total') deriveCostsFromTotal();
      else deriveTotalFromCosts();
    }
    return;
  }
  if (field.key === 'costs') {
    if (isBlank(val)) {
      copy.costs = null;
      copy.totalCosts = null;
    } else {
      const perUnit = Number(val);
      copy.costs = priceToMeters(perUnit, settings.lengthUnit);
      const length = lengthMeters();
      copy.totalCosts = length != null ? perUnit * fromMeters(length, settings.lengthUnit) : null;
      priceSource.value = 'unit';
    }
    return;
  }
  if (field.key === 'totalCosts') {
    if (isBlank(val)) {
      copy.totalCosts = null;
      copy.costs = null;
    } else {
      copy.totalCosts = Number(val);
      priceSource.value = 'total';
      deriveCostsFromTotal();
    }
    return;
  }
  copy[field.key] = val;
};

// ── Date field ──────────────────────────────────────────────
/** Whether a value is a canonical ISO date (`YYYY-MM-DD`). */
const isIsoDate = (value: unknown): value is string =>
  typeof value === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(value);

/** ISO -> text in the user's locale (e.g. `16.12.2026`). */
const isoToLocal = (iso: string): string => {
  const [y, m, d] = iso.split('-');
  return new Date(Number(y), Number(m) - 1, Number(d)).toLocaleDateString(settings.locale);
};

/**
 * Parse a date field's text into canonical ISO. Accepts ISO or the user's local order
 * (day-first for `de`, month-first for `en-US`), separated by `.`, `/` or `-`.
 * @returns ISO string, `null` for empty input, `undefined` when it is not a real date.
 */
const parseDateText = (text: string): string | null | undefined => {
  const value = text.trim();
  if (!value) return null;
  let y: number;
  let m: number;
  let d: number;
  const iso = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(value);
  const local = iso ? null : /^(\d{1,2})[./-](\d{1,2})[./-](\d{4})$/.exec(value);
  if (iso) {
    [y, m, d] = [Number(iso[1]), Number(iso[2]), Number(iso[3])];
  } else if (local) {
    const first = Number(local[1]);
    const second = Number(local[2]);
    y = Number(local[3]);
    // Day-first for `de`, month-first for `en-US`.
    m = settings.locale === 'en-US' ? first : second;
    d = settings.locale === 'en-US' ? second : first;
  } else {
    return undefined;
  }
  const date = new Date(y, m - 1, d);
  if (date.getFullYear() !== y || date.getMonth() !== m - 1 || date.getDate() !== d) {
    return undefined;
  }
  return `${String(y).padStart(4, '0')}-${String(m).padStart(2, '0')}-${String(d).padStart(2, '0')}`;
};

/** Shown text: localized for a stored ISO value, otherwise the raw (typed) input. */
const dateText = (field: { key: string }): string => {
  const value = (modelCopy.value as Record<string, unknown>)[field.key];
  return isIsoDate(value) ? isoToLocal(value) : ((value as string) ?? '');
};

/** ISO value for the QDate picker, derived from the current text. */
const dateIso = (field: { key: string }): string => parseDateText(dateText(field)) ?? '';

/** Manual input is kept as typed; `saveModelValue` normalizes it to ISO. */
const onDateText = (field: { key: string }, val: string | number | null) => {
  (modelCopy.value as Record<string, unknown>)[field.key] = val == null ? null : String(val);
};

/** QDate (mask `YYYY-MM-DD`) emits ISO directly; an empty pick is stored as null. */
const onDateInput = (field: { key: string }, val: string | null) => {
  (modelCopy.value as Record<string, unknown>)[field.key] = val ? val : null;
};

/** q-input rule: reject text that is neither empty nor a valid date. */
const dateRule = (val: unknown): boolean | string =>
  parseDateText(String(val ?? '')) === undefined ? t('errors.invalidDate') : true;

// ── v-model Binding ─────────────────────────────────────────
/**
 * Das v-model von GenericInputs. Wird vom Parent über `v-model` gebunden.
 *
 * Bei Create (Hinzufügen): Der Parent übergibt ein neues, leeres Objekt
 * (z. B. `{ ...emptyFabric }`), das über den Watch unten in modelCopy
 * kopiert wird.
 *
 * Bei Edit (Bearbeiten): Der Parent übergibt eine Deep Copy des Originals
 * (z. B. `JSON.parse(JSON.stringify(project))`), damit unabhängig
 * vom Original gearbeitet wird.
 */
const modelValue = defineModel<T>({ required: true });

// ── Lokale Arbeitskopie ──────────────────────────────────────
/**
 * Lokale Arbeitskopie des Models für die v-model-Bindung im Formular.
 *
 * Wird über den Watch bei jeder Änderung von `modelValue` synchronisiert.
 * Die flache Kopie ({ ...newVal }) verhindert direkte Mutation des Originals
 * durch die Formular-Inputs.
 *
 * **Reset-Verhalten (Create):**
 * Wenn der Parent ein neues Objekt setzt (z. B. `fab.value = { ...emptyFabric }`),
 * ändert sich die Referenz von `modelValue.value`. Der Watch feuert und
 * überschreibt `modelCopy` mit den leeren Werten. Dadurch werden alte Daten
 * aus vorherigen Edit-Durchläufen zuverlässig entfernt.
 *
 * **Edit-Verhalten:**
 * Der Parent übergibt eine Deep Copy des zu bearbeitenden Datensatzes.
 * Da auch hier eine neue Objekt-Referenz gesetzt wird, feuert der Watch
 * und kopiert die vorhandenen Daten nach modelCopy.
 */
const modelCopy = ref<T>({} as T);

/**
 * Synchronisiert modelCopy immer dann, wenn modelValue sich ändert.
 *
 * - `immediate: true` → Initialisiert modelCopy beim ersten Mounten
 * - `deep: true` → Erkennt auch tiefe Mutationen im modelValue-Objekt
 *
 * Wichtig: Bei Create übergibt der Parent ein NEUES leeres Objekt als Referenz.
 * Dadurch ändert sich der Rückgabewert von `() => modelValue.value`, und der
 * Watch feuert zuverlässig – selbst wenn die Komponente gemountet bleibt
 * (wie bei Quasar's `<q-dialog>` ohne `v-if`).
 */
watch(
  () => modelValue.value,
  (newVal: T) => {
    modelCopy.value = { ...newVal };
    priceSource.value = 'total';
  },
  { deep: true, immediate: true },
);

/** Read-only rows of the project's per-fabric costs (from the backend DTO). */
const fabricCostRows = computed<
  {
    fabricName?: string | null;
    fotoPreviewPath?: string | null;
    lengthUsed?: number | null;
    cost?: number | null;
  }[]
>(() => {
  const value = (modelCopy.value as Record<string, unknown>).fabricCosts;
  return Array.isArray(value) ? value : [];
});

/** Total spending of the project (falls back to the sum of the fabric costs). */
const fabricCostTotal = computed<number | null>(() => {
  const explicit = (modelCopy.value as Record<string, unknown>).totalCosts;
  if (typeof explicit === 'number') return explicit;
  if (fabricCostRows.value.length === 0) return null;
  return fabricCostRows.value.reduce((sum, row) => sum + (row.cost ?? 0), 0);
});

/** Second line of a cost row: used length and cost, e.g. `2.0 m · 12,34 €`. */
const fabricCostSubtitle = (row: { lengthUsed?: number | null; cost?: number | null }): string => {
  const length =
    row.lengthUsed == null
      ? ''
      : `${formatUnitValue(row.lengthUsed, settings.lengthUnit)} ${settings.lengthUnit}`;
  const cost = formatCurrency(row.cost, settings.currency, settings.locale);
  return length ? `${length} · ${cost}` : cost;
};

// ── Datei-Handling ──────────────────────────────────────────
const file = ref<File>();

const updateFile = (value: File | undefined) => {
  file.value = value;
};

/** Path of a natively captured single photo (fabric), already on disk. */
const capturedSinglePath = ref<string | undefined>();

const setSinglePath = (path: string | undefined) => {
  capturedSinglePath.value = path;
};

/** True while a photo/PDF field is still processing; blocks saving. */
const fieldProcessing = ref(false);
const setFieldProcessing = (value: boolean) => {
  fieldProcessing.value = value;
};

/** True while a field holds invalid input (e.g. a broken size draft); blocks saving. */
const fieldInvalid = ref(false);
const setFieldInvalid = (value: boolean) => {
  fieldInvalid.value = value;
};

/**
 * Ausstehende, neu ausgewählte Fotos für MultipleFotos (GenericMultiPhoto).
 * Werden beim Speichern direkt auf die Platte gestreamt (kein Base64).
 */
const pendingFiles = ref<File[]>([]);
/** Natively captured multi-photo paths (project), already on disk. */
const capturedMultiPaths = ref<string[]>([]);

/** Update-Handler für die neu ausgewählten Dateien von GenericMultiPhoto. */
const updateMultiFiles = (files: File[]) => {
  pendingFiles.value = files;
};

/** Update-Handler für die nativ aufgenommenen Pfade von GenericMultiPhoto. */
const updateMultiPaths = (paths: string[]) => {
  capturedMultiPaths.value = paths;
};

const props = defineProps<{
  schema:
    | FieldConfigFabric[]
    | FieldConfigProject[]
    | FieldConfigPattern[]
    | FieldConfigPerson[]
    | FieldConfigKindOfFabric[];
  title?: string;
  deletable?: boolean;
  /** Whether a loading overlay should be shown (e.g. during save/delete operations) */
  loading?: boolean;
  /** Optional label text for the loading overlay */
  loadingLabel?: string;
  /** Read-only overview: fields are not editable, footer shows "Edit" + "Close". */
  readonly?: boolean;
  /** PDFs received from an OS handoff, forwarded to the pattern's file field. */
  initialNewPaths?: string[];
  /** Original names for those handed-over PDFs (absolute path → name). */
  initialNames?: Record<string, string>;
}>();

/**
 * Computed label for the loading overlay.
 * Falls back to a default message when no custom label is provided.
 */
const computedLoadingLabel = computed((): string => props.loadingLabel || t('common.loading'));

/** A typed date that is neither empty nor a real date blocks saving. */
const hasInvalidDate = computed(() =>
  (props.schema as { type: string; key: string }[]).some(
    (field) =>
      field.type === 'date' &&
      parseDateText(String((modelCopy.value as Record<string, unknown>)[field.key] ?? '')) ===
        undefined,
  ),
);

const emits = defineEmits<{
  save: [data: T, photo: File | undefined];
  delete: [data: T];
  cancel: [];
  /** Emitted from the read-only footer when the user taps "Edit". */
  edit: [];
}>();
const saveModelValue = async () => {
  if (fieldInvalid.value || hasInvalidDate.value) return;
  const copy = modelCopy.value as Record<string, unknown>;
  // Date fields may hold manually typed local text; normalize it to canonical ISO.
  for (const field of props.schema as { type: string; key: string }[]) {
    if (field.type === 'date')
      copy[field.key] = parseDateText(String(copy[field.key] ?? '')) ?? null;
  }
  // Single photo (fabric): native captured path takes precedence, else the picked file.
  const photoField = (props.schema as { type: string; key: string; subdir?: string }[]).find(
    (field) => field.type === 'fotoPath',
  );
  if (capturedSinglePath.value) {
    copy.newFotoPath = capturedSinglePath.value;
  } else if (file.value) {
    copy.newFotoPath = await savePhotoToDisk(file.value, photoField?.subdir || 'fabric');
  }
  // Multiple photos (project): native captured paths + streamed gallery files.
  const newPaths = [...capturedMultiPaths.value];
  if (pendingFiles.value.length > 0) {
    newPaths.push(
      ...(await Promise.all(pendingFiles.value.map((f) => savePhotoToDisk(f, 'project')))),
    );
  }
  if (newPaths.length > 0) {
    copy.newFotoPaths = newPaths;
  }
  modelValue.value = { ...modelCopy.value };
  emits('save', modelCopy.value, file.value);
};
const deleteModelValue = () => {
  emits('delete', modelCopy.value);
};
</script>

<style lang="scss" scoped>
/**
 * GenericInputs.vue – Dialog-Formular-Layout.
 *
 * `.dialog-fields`: Container für die vertikale Anordnung der Formularfelder.
 *   - `width: 100%` → Stellt sicher, dass der Container die volle Breite der Card einnimmt
 *
 * `.dialog-field`: Jedes einzelne Formularfeld.
 *   - `width: 100%` → Verhindert horizontales Überlaufen durch breite Inhalte (Selects, Photo-Uploads)
 *   - Zusammen mit `overflow-x: hidden` auf dem Container (definiert in app.scss) wird
 *     sichergestellt, dass der Dialog nur vertikal scrollt – niemals horizontal.
 */
.dialog-fields {
  width: 100%;
}

.dialog-field {
  width: 100%;
}
</style>
