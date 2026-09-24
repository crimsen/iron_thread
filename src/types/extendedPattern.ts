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
  /** Base64-encoded PDF data for upload (not persisted) */
  fileData?: string | null;
  /** File paths of uploaded PDFs (loaded from backend) */
  filePaths?: string[] | null;
};
