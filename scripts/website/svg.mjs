import { parseFragment, serializeOuter } from 'parse5';

import { attributes, styles, tags } from '../../packages/ossia-score-viewer/src/svgPolicy.ts';

const namespace = 'http://www.w3.org/2000/svg';

function localValue(value) {
  if (/^url\(#[\w.-]+\)$/.test(value)) return true;
  return !/url\s*\(|\\|\/\*|[<>]/i.test(value);
}

/** Rebuild each public page from inert SVG primitives, including when viewed as a standalone file. */
export function publicSvg(source) {
  const [svg, ...others] = parseFragment(source).childNodes.filter((node) => node.tagName);
  if (
    svg?.tagName !== 'svg' ||
    others.length ||
    !svg.attrs.some(({ name, value }) => name === 'viewBox' && value)
  )
    throw new Error('Invalid score SVG');
  function clean(node) {
    if (node.nodeName === '#text') return true;
    if (node.namespaceURI !== namespace || !tags.has(node.tagName)) return false;
    if (node.tagName === 'a') node.tagName = node.nodeName = 'g';
    node.attrs = node.attrs.filter((attr) => {
      const { name, value } = attr;
      if (name === 'href' && node.tagName === 'use' && /^#[\w.-]+$/.test(value)) {
        delete attr.prefix;
        delete attr.namespace;
        return true;
      }
      if (attr.namespace) return false;
      if (name === 'style') {
        attr.value = value
          .split(';')
          .filter((declaration) => {
            const [key, content, ...rest] = declaration.split(':');
            return !rest.length && content && styles.has(key.trim()) && localValue(content);
          })
          .join(';');
        return !!attr.value;
      }
      return (
        (attributes.has(name) || /^data-ossia-(graphic|owners|id|kind|staff|hit)$/.test(name)) &&
        localValue(value)
      );
    });
    node.childNodes = node.childNodes.filter(clean);
    return true;
  }
  clean(svg);
  svg.attrs.unshift({ name: 'xmlns', value: namespace });
  // parse5 serializes HTML entities. Standalone XML only defines the five predefined ones.
  return serializeOuter(svg).replaceAll('&nbsp;', '&#160;') + '\n';
}
