import type { Project as OP } from './project';

export type FabricForProject = { fabric_id: number; length?: number };

export type FabricCost = {
  fabricId: number;
  fabricName?: string | null;
  pricePerUnit?: number | null;
  lengthUsed?: number | null;
  cost?: number | null;
};

export type Project = OP & {
  fabrics: Array<FabricForProject>;
  patterns: Array<number>;
  fotoPaths: Array<string>;
  fileData?: string | null;
  totalCosts?: number | null;
  fabricCosts: Array<FabricCost>;
};
