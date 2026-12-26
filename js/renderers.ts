/**
 * Markdown renderers: thin wrappers over core's (`renderMarkdown` /
 * `renderFlatMarkdown` on a resource), as Python's `renderers.py`. Core
 * serialises the resource, or a view model's subtree, as a render tree and
 * renders it; links come from URL templates, then one batched callback.
 */
import { ResourceInstanceViewModel, SemanticViewModel } from './viewModels';
import { PseudoList, PseudoValue } from './pseudos';
import type { LinkCallback, RenderRequest } from './interfaces';

class Cleanable extends String {
  __clean: string | undefined
}

/** How a renderer renders: a render request without its start node. */
type MarkdownRendererOptions = Omit<RenderRequest, 'node' | 'tile'> & {
  /** The links no template gives, all in one call. */
  linkCallback?: LinkCallback;
};

/** The view-model callbacks the renderers took before core rendered. */
const REMOVED_CALLBACKS = [
  'conceptValueToUrl', 'dateToText', 'domainValueToUrl', 'resourceReferenceToUrl',
  'geojsonToUrl', 'nodeToUrl', 'extensionToMarkdown',
];

/** A view model's resource and its node and tile, for a subtree render. */
function selectorFor(value: any): { resource: ResourceInstanceViewModel<any>; node?: string; tile?: string } | null {
  const tileId = (tile: any) => tile?.tileId ?? tile?.tileid ?? undefined;
  if (value instanceof SemanticViewModel) {
    return value.__parentWkri
      ? { resource: value.__parentWkri as any, node: value.__node.alias ?? value.__node.nodeId, tile: tileId(value.__tile) }
      : null;
  }
  // A value (a related resource's view model too) by the pseudo holding it.
  // (No duck typing: a resource's unknown keys go to its root node, which
  // throws on them.)
  const pseudo = value instanceof PseudoValue || value instanceof PseudoList
    ? value
    : value?.__parentPseudo;
  if (pseudo?.parent && pseudo.node) {
    return { resource: pseudo.parent, node: pseudo.node.alias ?? pseudo.node.nodeid, tile: tileId(pseudo.tile) };
  }
  if (value instanceof ResourceInstanceViewModel) {
    return { resource: value };
  }
  return null;
}

/** Core's `{text, clean}` fragments as Cleanables, in the tree's shape. */
function toCleanables(rendered: any): any {
  if (Array.isArray(rendered)) {
    return rendered.map(toCleanables);
  }
  if (rendered && typeof rendered === 'object') {
    if (typeof rendered.text === 'string' && typeof rendered.clean === 'string') {
      const cleanable = new Cleanable(rendered.text);
      cleanable.__clean = rendered.clean;
      return cleanable;
    }
    return Object.fromEntries(Object.entries(rendered).map(([key, value]) => [key, toCleanables(value)]));
  }
  return rendered;
}

/**
 * A resource as markdown in its tree's shape: each node by alias, each
 * value a `Cleanable` (its plain text as `__clean`), a node's own value
 * beside its children's under `"_"`.
 */
class MarkdownRenderer {
  options: MarkdownRendererOptions;

  constructor(options: MarkdownRendererOptions = {}) {
    const removed = REMOVED_CALLBACKS.filter((key) => key in options);
    if (removed.length > 0) {
      throw new Error(
        `MarkdownRenderer no longer takes ${removed.join(', ')}: give URL templates (templates) ` +
        `and one linkCallback over plain requests instead (see the 2.0 CHANGELOG)`,
      );
    }
    this.options = options;
  }

  /** A resource, or a view model's subtree (a semantic node, a value). */
  async render(target: any): Promise<any> {
    return this.renderValue(target);
  }

  /** As `render`; any other value as its text. (`depth` is unused.) */
  async renderValue(value: any, _depth: number = 0): Promise<any> {
    value = await value;
    if (value === null || value === undefined) {
      return null;
    }
    if (Array.isArray(value) && !selectorFor(value)) {
      return Promise.all(value.map((item) => this.renderValue(item)));
    }
    const selector = selectorFor(value);
    if (!selector) {
      return `${value}`;
    }
    const { linkCallback, ...options } = this.options;
    return this.renderSelected(selector.resource, { ...options, node: selector.node, tile: selector.tile }, linkCallback);
  }

  protected async renderSelected(resource: ResourceInstanceViewModel<any>, request: RenderRequest, linkCallback?: LinkCallback): Promise<any> {
    return toCleanables(await resource.renderMarkdown(request, linkCallback));
  }
}

/**
 * A resource as one markdown block: each semantic node its name, then each
 * child's name (linked by the `node` template or callback), alias and value.
 */
class FlatMarkdownRenderer extends MarkdownRenderer {
  protected override async renderSelected(resource: ResourceInstanceViewModel<any>, request: RenderRequest, linkCallback?: LinkCallback): Promise<any> {
    return resource.renderFlatMarkdown(request, linkCallback);
  }
}

export { MarkdownRenderer, Cleanable, FlatMarkdownRenderer };
export type { MarkdownRendererOptions };
