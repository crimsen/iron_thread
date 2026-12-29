// Extended Pattern type with frontend-only fields for file handling and project assignments.

import type { Pattern as OP } from './pattern';
import type { SizeSpec } from 'src/components/patterns/sizes';
import type { CategoryTag } from 'src/components/patterns/categories';

/** A reference to a project assigned to a pattern. */
export type ProjectForPattern = { project_id: string };

/**
 * Extended Pattern type used in the frontend.
 * Adds file upload support and project assignment array to the base Pattern.
 */
export type Pattern = Omit<OP, 'sizes' | 'notes' | 'categories'> & {
  /** Selected sizes as ranges/labels ({@link SizeSpec}). */
  sizes: SizeSpec[];
  /** Category tags as axis/value pairs ({@link CategoryTag}). */
  categories: CategoryTag[];
  /** Rich-text notes as sanitized HTML, or `null` when empty. */
  notes?: string | null;
  /** Array of project IDs this pattern is assigned to */
  projects: Array<ProjectForPattern>;
  /**
   * File paths of the PDFs already on disk (loaded from backend / kept on save).
   * Deleting a row in the dialog filters this keep-list.
   */
  filePaths?: string[] | null;
  /**
   * File paths of PDFs newly uploaded in this dialog session (already written by
   * `savePdfToDisk`). Not persisted on the backend pattern DTO — used transiently
   * during save (replaces the old base64 approach to avoid OOM on large PDFs).
   */
  newFilePaths?: string[] | null;
  /**
   * Absolute path of the chosen main PDF (existing or new). Sent to the backend so
   * the main PDF is returned first; not persisted as its own column.
   */
  mainFilePath?: string | null;
  /**
   * Display names for the pattern's PDFs, keyed by absolute file path. Set by the
   * backend; the PDF row falls back to the stored file name when a name is missing
   * or blank.
   */
  displayNames?: Record<string, string> | null;
};
