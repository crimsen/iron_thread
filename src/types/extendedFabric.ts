import type { Fabric as OF } from './fabric';

export type ProjectForFabric = { project_id: number; length?: number };

export type Fabric = OF & {
  /** Absolute path of the original photo (full quality, used for sharing). */
  fotoPath?: string | null;
  /** Absolute path of the downscaled preview used for fast display. */
  fotoPreviewPath?: string | null;
  /** Path of a newly uploaded photo, set by the form before saving. */
  newFotoPath?: string | null;
  projects: Array<ProjectForFabric>;
};
