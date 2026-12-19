import { PseudoList } from "./pseudos.ts"
import { renderMarkdownFragment } from "./backend.ts"
import { UrlViewModel, DateViewModel, ResourceInstanceViewModel, DomainValueViewModel, ConceptValueViewModel, NonLocalizedStringViewModel, StringViewModel, SemanticViewModel, BooleanViewModel, NumberViewModel, GeoJSONViewModel } from './viewModels';

class Cleanable extends String {
  __clean: string | undefined
}

abstract class BaseRenderer {
  async render(asset: ResourceInstanceViewModel<any>) {
    if (!asset.$) {
      throw Error("Cannot render unloaded asset - do you want to await asset.retrieve()?");
    }
    const root = await (await asset.$.getRootViewModel());
    return this.renderValue(root, 0);
  }

  abstract renderDomainValue(value: DomainValueViewModel, _depth: number): Promise<any>;
  abstract renderDate(value: DateViewModel, _depth: number): Promise<any>;
  abstract renderConceptValue(value: ConceptValueViewModel, _depth: number): Promise<any>;
  abstract renderResourceReference(value: ResourceInstanceViewModel<any>, _depth: number): Promise<any>;
  abstract renderSemantic(value: SemanticViewModel, depth: number): Promise<any>;
  abstract renderBlock(block: {[key: string]: string} | {[key: string]: string}[], depth: number): any;
  abstract renderArray(value: any[], depth: number): Promise<any>;
  abstract renderString(value: string | StringViewModel | NonLocalizedStringViewModel, _depth: number): Promise<any>;
  abstract renderBoolean(value: boolean | BooleanViewModel, _depth: number): Promise<any>;
  abstract renderNumber(value: number | NumberViewModel, _depth: number): Promise<any>;
  abstract renderUrl(value: UrlViewModel, _depth: number): Promise<any>;
  abstract renderGeoJSON(value: GeoJSONViewModel, _depth: number): Promise<any>;
  renderExtension: ((value: any, _depth: number) => Promise<any>) | undefined;

  async renderValue(value: any, depth: number): Promise<any> {
    if (value === null) {
      return null;
    }
    let newValue;
    if (value instanceof Promise) {
      value = await value;
    }
    if (value instanceof DomainValueViewModel) {
      newValue = this.renderDomainValue(value, depth);
    } else if (value instanceof DateViewModel) {
      newValue = this.renderDate(value, depth);
    } else if (value instanceof ConceptValueViewModel) {
      newValue = this.renderConceptValue(value, depth);
    } else if (value instanceof ResourceInstanceViewModel) {
      newValue = this.renderResourceReference(value, depth);
    } else if (value instanceof SemanticViewModel) {
      newValue = this.renderSemantic(value, depth);
    } else if (value instanceof Array) {
      newValue = this.renderArray(value, depth);
    } else if (value instanceof StringViewModel || value instanceof NonLocalizedStringViewModel || typeof value === 'string') {
      newValue = this.renderString(value, depth);
    } else if (value instanceof BooleanViewModel) {
      newValue = this.renderBoolean(value, depth);
    } else if (value instanceof NumberViewModel) {
      newValue = this.renderNumber(value, depth);
    } else if (value instanceof GeoJSONViewModel) {
      newValue = this.renderGeoJSON(value, depth);
    } else if (value instanceof UrlViewModel) {
      newValue = this.renderUrl(await value, depth);
    } else {
      if (this.renderExtension) {
        const extensionRendered = this.renderExtension(value, depth);
        if (extensionRendered !== undefined) {
          return extensionRendered;
        }
      }
      if (value instanceof String && typeof (value as { forJson?: unknown }).forJson === 'function') {
        // Extension ViewModel that extends String (e.g., ReferenceValueViewModel)
        // Use toString() for display, not forJson() which returns raw data
        newValue = value.toString();
      } else if (typeof value?.getDisplay === 'function') {
        // Extension ViewModel with async display method
        newValue = await value.getDisplay();
      } else if (typeof value?.forJson === 'function') {
        // Custom ViewModel from extension - use forJson to get serializable data
        newValue = this.renderBlock(await value.forJson(), depth);
      } else if (value instanceof Object) {
        newValue = this.renderBlock(value, depth);
      } else {
        newValue = value;
      }
    }
    return newValue;
  }
}

class Renderer extends BaseRenderer {
  async renderDomainValue(value: DomainValueViewModel, _depth: number): Promise<any> {
    return value;
  }

  async renderString(value: string | StringViewModel | NonLocalizedStringViewModel, _depth: number): Promise<any> {
    return `${value}`;
  }

  async renderNumber(value: number | NumberViewModel, _depth: number): Promise<any> {
    return `${value}`;
  }

  async renderBoolean(value: boolean | BooleanViewModel, _depth: number): Promise<any> {
    return value.toString();
  }

  async renderDate(value: DateViewModel, _depth: number): Promise<any> {
    return value;
  }

  async renderConceptValue(value: ConceptValueViewModel, _depth: number): Promise<any> {
    return value;
  }

  async renderResourceReference(value: ResourceInstanceViewModel<any>, _depth: number): Promise<any> {
    return value;
  }

  async renderSemantic(value: SemanticViewModel, depth: number): Promise<any> {
    return this.renderBlock(await value.toObject(), depth);
  }

  async renderUrl(value: UrlViewModel, _depth: number): Promise<any> {
    return value;
  }

  async renderGeoJSON(value: GeoJSONViewModel, _depth: number): Promise<any> {
    return await value.forJson();
  }

  renderBlock(block: {[key: string]: string} | {[key: string]: string}[], depth: number): any {
    // Keys keep the block's order, not the order their values finish rendering in.
    return Promise.all(
      Object.entries(block).map(([key, value]) => this.renderValue(value, depth + 1).then((val: any) => [key, val]))
    ).then(Object.fromEntries);
  }

  async renderArray(value: any, depth: number): Promise<any> {
      return Promise.all(value.map((val: any) => this.renderValue(val, depth + 1)));
  }

}

class MarkdownRenderer extends Renderer {
  conceptValueToUrl: ((value: ConceptValueViewModel) => string) | undefined
  dateToText: ((value: DateViewModel) => string) | undefined
  domainValueToUrl: ((value: DomainValueViewModel) => string) | undefined
  resourceReferenceToUrl: ((value: ResourceInstanceViewModel<any>) => string) | undefined
  geojsonToUrl: ((value: GeoJSONViewModel) => string | Promise<string>) | undefined
  nodeToUrl: ((value: string) => string) | undefined

  constructor(callbacks: {
    conceptValueToUrl: ((value: ConceptValueViewModel) => string) | undefined,
    dateToText: ((value: DateViewModel) => string) | undefined,
    domainValueToUrl: ((value: DomainValueViewModel) => string) | undefined,
    resourceReferenceToUrl: ((value: ResourceInstanceViewModel<any>) => string) | undefined,
    geojsonToUrl?: ((value: GeoJSONViewModel) => string | Promise<string>) | undefined,
    nodeToUrl: ((value: string) => string) | undefined,
    extensionToMarkdown: ((value: any, _depth: number) => Promise<any>) | undefined,
  }) {
    super();
    this.conceptValueToUrl = callbacks.conceptValueToUrl;
    this.dateToText = callbacks.dateToText;
    this.domainValueToUrl = callbacks.domainValueToUrl;
    this.resourceReferenceToUrl = callbacks.resourceReferenceToUrl;
    this.geojsonToUrl = callbacks.geojsonToUrl;
    this.nodeToUrl = callbacks.nodeToUrl;
    this.renderExtension = callbacks.extensionToMarkdown;
  }

  /** Core's markup for a value (`{kind, ...}`), as a Cleanable. */
  private fragment(input: {[key: string]: any}): Cleanable {
    const { text, clean } = renderMarkdownFragment(input);
    const wrapper = new Cleanable(text);
    wrapper.__clean = clean;
    return wrapper;
  }

  async renderUrl(value: UrlViewModel, _depth: number): Promise<any> {
    return this.fragment({ kind: 'url', text: `${value}`, href: value.href() });
  }

  override async renderDomainValue(domainValue: DomainValueViewModel, _: number): Promise<any> {
    const value = await domainValue.getValue();
    const url = this.domainValueToUrl ? await this.domainValueToUrl(domainValue): null;
    return this.fragment({
      kind: 'domain_value', id: value.id, text: value.toString(), url: url || null,
      clean: domainValue.toString(),
    });
  }

  override async renderDate(date: DateViewModel, _: number): Promise<any> {
    const value = await date;
    const text = this.dateToText ? await this.dateToText(value): value.toISOString();
    return this.fragment({ kind: 'date', text });
  }

  override async renderConceptValue(conceptValue: ConceptValueViewModel, _: number): Promise<any> {
    const value = await conceptValue.getValue();
    const url = this.conceptValueToUrl ? await this.conceptValueToUrl(conceptValue): null;
    return this.fragment({
      kind: 'concept_value', id: value.id, text: value.value, url: url || null,
      concept_id: value.__concept?.id ?? null, concept_source: value.__concept?.source ?? null,
      clean: conceptValue.toString(),
    });
  }

  override async renderResourceReference(rivm: ResourceInstanceViewModel<any>, _: number): Promise<any> {
    const value = await rivm.forJson(false);
    const url = this.resourceReferenceToUrl ? await this.resourceReferenceToUrl(rivm): null;
    return this.fragment({
      kind: 'resource_reference', id: value.id, graph_id: value.graphId ?? '',
      title: value.title || value.type || 'Resource', url: url || null, clean: rivm.toString(),
    });
  }

  override async renderGeoJSON(geojson: GeoJSONViewModel, _depth: number): Promise<any> {
    const label = geojson.toString();
    const url = this.geojsonToUrl ? await this.geojsonToUrl(geojson) : null;
    if (url) {
      return this.fragment({ kind: 'geojson', label, url });
    }
    return await geojson.forJson();
  }
}

class FlatMarkdownRenderer extends MarkdownRenderer {
  override async renderSemantic(vm: SemanticViewModel, depth: number): Promise<any> {
    // Get child aliases and their node metadata
    const childAliases = vm.__parentWkri.$.model.getChildNodeAliases(vm.__node.nodeId);
    const nodes = Object.fromEntries(
      childAliases.map(alias => [alias, vm.__parentWkri.$.model.getNodeObjectFromAlias(alias)])
    );
    const block = await super.renderSemantic(vm, depth);
    const entries = Object.entries(block).map(([key, value]: [string, any]) => {
      const node: any = nodes[key];
      return {
        name: node.name, url: this.nodeToUrl ? this.nodeToUrl(node) : null, alias: node.alias,
        // Text as is; anything else (a GeoJSON without a URL) as JSON.
        value: value === null || typeof value === 'string' || value instanceof String || typeof value !== 'object'
          ? `${value}` : JSON.stringify(value),
      };
    });
    return renderMarkdownFragment({ kind: 'flat_semantic', node_name: vm.__node.name, entries }).text;
  }

  override async renderArray(value: any, depth: number): Promise<any> {
      const rows = await super.renderArray(value, depth);
      if (value instanceof PseudoList || value.indexOf('\n') != -1) {
        return rows.map((x: any) => `${x}`).join('\n');
      } else {
        return rows.join(", ");
      }
  }

  async renderString(value: string | StringViewModel | NonLocalizedStringViewModel, _depth: number): Promise<any> {
    if (value.indexOf('\n') != -1) {
      value = '\n    ' + value.split('\n').join('\n    ');
    }
    return value;
  }
}

export { MarkdownRenderer, Cleanable, FlatMarkdownRenderer };
