import type {
  GeometryBounds,
  GeometryPage,
  GeometryRegion,
  Locator,
} from '../../generated/protocol.ts';

/** Merge consecutive printed measures on the same staff of one system. */
export function editBounds(page: GeometryPage, targets: readonly Locator[]) {
  const regions = page.regions
    .filter(
      ({ locator, bounds }) =>
        bounds.x1 > bounds.x0 &&
        bounds.y1 > bounds.y0 &&
        targets.some(
          (target) =>
            target.staffIndex === locator.staffIndex &&
            target.measureStart <= locator.measureStart &&
            target.measureEnd >= locator.measureEnd,
        ),
    )
    .sort(
      (a, b) =>
        a.systemIndex - b.systemIndex ||
        a.locator.staffIndex - b.locator.staffIndex ||
        a.bounds.x0 - b.bounds.x0,
    );
  const result: GeometryBounds[] = [];
  let previous: GeometryRegion | undefined;
  for (const region of regions) {
    const last = result.at(-1);
    if (
      last &&
      previous &&
      previous.systemIndex === region.systemIndex &&
      previous.locator.staffIndex === region.locator.staffIndex &&
      previous.locator.measureEnd + 1 === region.locator.measureStart
    ) {
      last.x1 = Math.max(last.x1, region.bounds.x1);
      last.y0 = Math.min(last.y0, region.bounds.y0);
      last.y1 = Math.max(last.y1, region.bounds.y1);
    } else {
      result.push({ ...region.bounds });
    }
    previous = region;
  }
  return result;
}
