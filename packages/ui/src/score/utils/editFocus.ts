import type {
  GeometryBounds,
  GeometryPage,
  GeometryRegion,
  Locator,
} from '../../generated/protocol.ts';

/** Combine adjacent targets before matching printed multi-measure rests. */
export function mergeEditTargets(targets: readonly Locator[]) {
  const ranges: Locator[] = [];
  for (const target of [...targets].sort(
    (a, b) => a.staffIndex - b.staffIndex || a.measureStart - b.measureStart,
  )) {
    const last = ranges.at(-1);
    if (
      last &&
      last.staffIndex === target.staffIndex &&
      target.measureStart <= last.measureEnd + 1
    ) {
      last.measureEnd = Math.max(last.measureEnd, target.measureEnd);
    } else {
      ranges.push({ ...target });
    }
  }
  return ranges;
}

function includesMeasure(targets: readonly Locator[], locator: Locator) {
  return targets.some(
    (target) =>
      target.staffIndex === locator.staffIndex &&
      target.measureStart <= locator.measureStart &&
      target.measureEnd >= locator.measureEnd,
  );
}

/** Only collapse explicit ranges when every page and staff can be accounted for. */
export function coversScore(pages: readonly GeometryPage[], targets: readonly Locator[]) {
  return (
    pages.length > 0 &&
    pages.every(
      (page) =>
        page.capability === 'measure' &&
        page.regions.length > 0 &&
        page.regions.every((region) => includesMeasure(targets, region.locator)),
    )
  );
}

/** Match printed measures fully contained in the edit targets. */
export function editBounds(page: GeometryPage, targets: readonly Locator[]) {
  return mergedMeasureBounds(page, (locator) => includesMeasure(targets, locator));
}

/** Merge consecutive printed measures on the same staff of one system. */
export function mergedMeasureBounds(page: GeometryPage, matches: (locator: Locator) => boolean) {
  const regions = page.regions
    .filter(
      ({ locator, bounds }) => bounds.x1 > bounds.x0 && bounds.y1 > bounds.y0 && matches(locator),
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
