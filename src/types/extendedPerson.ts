import type { Person as OP } from './person';
import type { MeasurementId } from 'src/components/persons/measurements';
export type Person = Omit<OP, 'measurements'> & {
  measurements: Partial<Record<MeasurementId, number>>;
  fotoPath?: string | null;
  fotoPreviewPath?: string | null;
  newFotoPath?: string | null;
  notes?: string | null;
};
