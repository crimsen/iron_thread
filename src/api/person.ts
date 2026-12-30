import { invoke } from '@tauri-apps/api/core';
import type { Person } from 'src/types/extendedPerson';
export const personApi = {
  getAll: () => invoke<Person[]>('get_persons'),
  save: (personData: Person) => invoke<Person>('save_person', { personData }),
  deletePerson: (personId: string) => invoke<string>('delete_person', { personId }),
};
