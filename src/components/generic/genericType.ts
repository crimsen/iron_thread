/** Field configuration for Fabric input forms. */
export type FieldConfigFabric = {
  key: string;
  label: string;
  type: 'text' | 'number' | 'date' | 'fotoPath' | 'KindOfFabricSelect';
  readonly?: boolean;
};

/** Field configuration for Project input forms. */
export type FieldConfigProject = {
  key: string;
  label: string;
  type:
    | 'text'
    | 'number'
    | 'fotoPath'
    | 'MultipleFotos'
    | 'ModifyFabrics'
    | 'ModifyPatterns'
    | 'FabricCosts';
  readonly?: boolean;
};

/** Field configuration for Pattern input forms. */
export type FieldConfigPattern = {
  key: string;
  label: string;
  type: 'text' | 'number' | 'filePath' | 'ModifyProjects';
  readonly?: boolean;
};

/** Field configuration for KindOfFabric input forms. */
export type FieldConfigKindOfFabric = {
  key: string;
  label: string;
  type: 'text';
  readonly?: boolean;
};
