// Extended Pattern type with frontend-only fields for file handling and project assignments.

import type { Pattern as OP } from './pattern';

/** A reference to a project assigned to a pattern. */
export type ProjectForPattern = { project_id: number };

/**
 * Extended Pattern type used in the frontend.
 * Adds file upload support and project assignment array to the base Pattern.
 */
export type Pattern = OP & {
  /** Array of project IDs this pattern is assigned to */
  projects: Array<ProjectForPattern>;
  /**
   * File path of a newly uploaded PDF (set by `savePdfToDisk` before saving to backend).
   * This replaces the old `fileData` base64 approach to avoid OOM on large PDFs.
   * Not persisted on the backend pattern DTO — used transiently during save.
   */
  filePath?: string | null;
  /** File paths of uploaded PDFs (loaded from backend) */
  filePaths?: string[] | null;
};
