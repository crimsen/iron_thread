/** A pattern category tag, stored as a stable axis/value pair. */
export type CategoryTag = { axis: string; value: string };

export const categoryAxes = [
  { id: 'targetGroup', values: ['children', 'adult'] },
  { id: 'garment', values: ['top', 'dress', 'trousers', 'skirt', 'coat', 'accessory'] },
  { id: 'sleeve', values: ['sleeveless', 'short', 'long'] },
] as const;

/** Return a copy with the tag added once. */
export function addCategory(tags: CategoryTag[], tag: CategoryTag): CategoryTag[] {
  return tags.some((item) => item.axis === tag.axis && item.value === tag.value)
    ? tags
    : [...tags, tag];
}

/** Return a copy without the matching tag. */
export function removeCategory(tags: CategoryTag[], tag: CategoryTag): CategoryTag[] {
  return tags.filter((item) => item.axis !== tag.axis || item.value !== tag.value);
}

/** Group tags into localized axis/value labels for display. */
export function categoryDisplayList(
  tags: CategoryTag[],
  translate: (key: string) => string,
): Array<{ axis: string; value: string; label: string }> {
  return tags.map(({ axis, value }) => {
    const presetValues = categoryAxes.find((item) => item.id === axis)?.values as
      | readonly string[]
      | undefined;
    const displayValue = presetValues?.includes(value)
      ? translate(`categories.values.${value}`)
      : value;
    return {
      axis,
      value,
      label: `${translate(`categories.axes.${axis}`)} · ${displayValue}`,
    };
  });
}
