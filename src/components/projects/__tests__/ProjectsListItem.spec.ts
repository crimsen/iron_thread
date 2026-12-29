/**
 * Tests für das ProjectsListItem (reine Präsentation).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import ProjectsListItem from 'src/components/projects/ProjectsListItem.vue';
import type { Project } from 'src/types/extendenProject';

const stubs = {
  'q-item': { template: '<div class="stub-item"><slot /></div>' },
  'q-item-section': { template: '<div class="stub-section"><slot /></div>' },
  'q-item-label': { template: '<div class="stub-label"><slot /></div>' },
};

const project: Project = {
  id: '1',
  personId: null,
  folderId: null,
  name: 'Sommerkleid',
  size: 2,
  fabrics: [],
  patterns: [],
  fotoPaths: [],
  newFotoPaths: [],
  totalCosts: null,
  fabricCosts: [],
};

describe('ProjectsListItem.vue', () => {
  it('zeigt Name und Größe des Projekts', () => {
    const wrapper = mount(ProjectsListItem, { props: { project }, global: { stubs } });
    expect(wrapper.text()).toContain('Sommerkleid');
    expect(wrapper.text()).toContain('2');
  });
});
