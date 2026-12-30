/**
 * Where a text field gets its autocomplete suggestions from. The values are resolved
 * centrally (see `suggestions.ts`) from already-saved records, so the schema stays
 * declarative data.
 */
export type SuggestionSource = 'producers' | 'designers';

/** Field configuration for Fabric input forms. */
export type FieldConfigFabric = {
  key: string;
  label: string;
  type: 'text' | 'number' | 'date' | 'fotoPath' | 'KindOfFabricSelect';
  subdir?: string;
  readonly?: boolean;
  /** Autocomplete source for text fields (optional). */
  suggestions?: SuggestionSource;
  /** Feld nimmt im zweispaltigen Dialog die volle Zeile ein (Fotos, Listen, Notizen). */
  wide?: boolean;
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
    | 'ProjectPatterns'
    | 'FabricCosts'
    | 'notes'
    | 'PersonSelect';
  subdir?: string;
  readonly?: boolean;
  /** Autocomplete source for text fields (optional). */
  suggestions?: SuggestionSource;
  /** Feld nimmt im zweispaltigen Dialog die volle Zeile ein (Fotos, Listen, Notizen). */
  wide?: boolean;
};

export type FieldConfigPerson = {
  key: string;
  label: string;
  type: 'text' | 'fotoPath' | 'notes' | 'measurements';
  readonly?: boolean;
  wide?: boolean;
  subdir?: string;
  suggestions?: SuggestionSource;
};

/** Field configuration for Pattern input forms. */
export type FieldConfigPattern = {
  key: string;
  label: string;
  type: 'text' | 'number' | 'filePath' | 'ModifyProjects' | 'sizes' | 'categories' | 'notes';
  readonly?: boolean;
  /** Autocomplete source for text fields (optional). */
  suggestions?: SuggestionSource;
  /** Feld nimmt im zweispaltigen Dialog die volle Zeile ein (Fotos, Listen, Notizen). */
  wide?: boolean;
};

/** Field configuration for KindOfFabric input forms. */
export type FieldConfigKindOfFabric = {
  key: string;
  label: string;
  type: 'text';
  readonly?: boolean;
  /** Autocomplete source for text fields (optional). */
  suggestions?: SuggestionSource;
  /** Feld nimmt im zweispaltigen Dialog die volle Zeile ein (Fotos, Listen, Notizen). */
  wide?: boolean;
};
