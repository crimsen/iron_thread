import type { Project as OP } from './project';

export type FabricForProject = { fabricId: string; length?: number };

/** A pattern assigned to a project with the chosen size (or none). */
export type PatternForProject = { patternId: string; size?: string | null };

export type FabricCost = {
  fabricId: string;
  fabricName?: string | null;
  /** Downscaled preview path of the fabric photo (for thumbnails). */
  fotoPreviewPath?: string | null;
  pricePerUnit?: number | null;
  lengthUsed?: number | null;
  cost?: number | null;
};

export type Project = Omit<OP, 'notes' | 'personId'> & {
  personId: string | null;
  /** Rich-text notes as sanitized HTML, or `null` when empty. */
  notes?: string | null;
  fabrics: Array<FabricForProject>;
  patterns: Array<PatternForProject>;
  /** Absolute paths of the original photos (full quality, used for sharing). */
  fotoPaths: Array<string>;
  /** Absolute paths of the downscaled previews (parallel to `fotoPaths`). */
  fotoPreviewPaths?: Array<string>;
  /** Paths of newly uploaded photos, set by the form before saving. */
  newFotoPaths?: Array<string>;
  totalCosts?: number | null;
  fabricCosts: Array<FabricCost>;
};
