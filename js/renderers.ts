/**
 * Renderers: thin wrappers over core's (`renderMarkdown` /
 * `renderFlatMarkdown` / `renderElements` on a resource), as Python's
 * `renderers.py`. Core
 * serialises the resource, or a view model's subtree, as a render tree and
 * renders it; links come from URL templates. To change a value's link or
 * markup, edit the tree (`editTree`): set a leaf's `url`, change its
 * `text`, or replace it with `{"@kind": "markup", text, clean?}`.
 */
import { ResourceInstanceViewModel, SemanticViewModel } from './viewModels';
import { PseudoList, PseudoValue } from './pseudos';
import { RDM } from './rdm';
import { staticStore } from './staticStore';
import { renderElementsTree, renderMarkdownTree, renderResource as backendRenderResource } from './backend';
import { DEFAULT_LANGUAGE } from './viewModels/types';
import type { RenderFormat, RenderRequest } from './interfaces';

class Cleanable extends String {
  __clean: string | undefined
}

/** How a renderer renders: a render request without its start node. */
type MarkdownRendererOptions = Omit<RenderRequest, 'node' | 'tile'> & {
  /**
   * The render tree before it is rendered (the resource's, or the
   * subtree's), changed however the consumer likes, async included: the
   * tree to render.
   */
  editTree?: (tree: any, request: RenderRequest) => any | Promise<any>;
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
        `MarkdownRenderer no longer takes ${removed.join(', ')}: give URL templates (templates), ` +
        `or change links and markup in the render tree (editTree) instead (see the 2.0 CHANGELOG)`,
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
    const { editTree: _editTree, ...options } = this.options;
    return this.renderSelected(selector.resource, { ...options, node: selector.node, tile: selector.tile });
  }

  /** What it renders as: markdown in the tree's shape, one block, or elements. */
  protected readonly format: 'markdown' | 'flat_markdown' | 'elements' = 'markdown';

  protected async renderSelected(resource: ResourceInstanceViewModel<any>, request: RenderRequest): Promise<any> {
    const { editTree } = this.options;
    if (!editTree) {
      switch (this.format) {
        case 'flat_markdown':
          return resource.renderFlatMarkdown(request);
        case 'elements':
          return resource.renderElements(request);
        default:
          return toCleanables(await resource.renderMarkdown(request));
      }
    }
    // What the resource's own render fills in (its language and, for
    // GeoJSON links and the elements, its id), so an edited tree renders
    // as an unedited one would.
    const given = request as RenderRequest & { resource_id?: string };
    const full: RenderRequest = {
      ...request,
      language: request.language ?? DEFAULT_LANGUAGE,
      ...(given.resourceId ?? given.resource_id ? {} : { resourceId: resource.id }),
    };
    const tree = await editTree(await resource.toRenderJson(request), full);
    const graphId = (resource as any).__?.wkrm.graphId ?? (resource as any).__cacheEntry?.graphId;
    if (this.format === 'elements') {
      return renderElementsTree(tree, graphId, full);
    }
    const flat = this.format === 'flat_markdown';
    const rendered = renderMarkdownTree(tree, graphId, full, flat);
    return flat ? rendered : toCleanables(rendered);
  }
}

/**
 * A resource as one markdown block: each semantic node its name, then each
 * child's name (linked by the `node` template), alias and value.
 */
class FlatMarkdownRenderer extends MarkdownRenderer {
  protected override readonly format = 'flat_markdown' as const;
}

/**
 * A resource as custom elements, one string, well-formed XML and HTML both
 * (`<az-resource>`, `<az-node alias name>`, `<az-concept-value id href>`,
 * ...): define them as web components, transform them as XML, or show them
 * undefined, when they read as text and links. `elementPrefix` for another
 * prefix; `editTree` as for the markdown renderers.
 */
class ElementsRenderer extends MarkdownRenderer {
  protected override readonly format = 'elements' as const;
}

/**
 * A resource's JSON (`{resourceinstance, tiles}`) of registered graph
 * `graphId` (plain or layered, as `graphManager.registerLayeredGraph`
 * registers it) rendered by core with no model or view model: `format`
 * `tree` (default), `markdown`, `flat_markdown`, `elements` or `value`,
 * the rest a render request (language default the current one). The tree
 * is the one to edit and hand to `renderMarkdownTree` or
 * `renderElementsTree`.
 */
async function renderResource(
  resource: object | string,
  graphId: string,
  options: RenderRequest & { format?: RenderFormat } = {},
): Promise<any> {
  await RDM.addToGlobalCache();
  const request = { ...options, language: options.language ?? DEFAULT_LANGUAGE };
  return backendRenderResource(resource, graphId, request, staticStore.registry.handle);
}

export {
  MarkdownRenderer, Cleanable, FlatMarkdownRenderer, ElementsRenderer, renderResource,
  renderMarkdownTree, renderElementsTree,
};
export type { MarkdownRendererOptions };
