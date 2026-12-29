/**
 * The static types' public API: camelCase wrappers over core's JSON
 * (./data), one class per type, the same on every backend
 * (notes/static-wrapper-design.md).
 *
 * A wrapper holds no state of its own: it reads and writes the JSON object it
 * was made over, so two wrappers over one object see each other's writes, and
 * `toJSON()` returns that object, core's serialisation as it stands. Fields
 * core omits when empty read as `null`, and setting one to `null` omits it
 * again. A field that holds another static type reads as its wrapper (a
 * card's `name` is a `TranslatableString`, its `constraints` `Constraint`s),
 * made over the nested JSON on each read; a list read is a new array, so
 * replace the list (`card.constraints = [...]`) to add or remove entries.
 *
 * Field names come from ./fields; tests/dual-backend/staticWrappers.test.ts
 * checks every field core writes has its getter and setter here.
 */
import { compareNodes, constructStatic, summariesFromBusinessDataJson, summaryToMetadata } from '../backend';
import { getCurrentLanguage } from '../utils';
import type {
  StaticCard,
  StaticCardsXNodesXWidgets,
  StaticConstraint,
  StaticEdge,
  StaticFunctionsXGraphs,
  StaticGraphMeta,
  StaticLanguageDescriptors,
  StaticNode,
  StaticNodegroup,
  StaticPublication,
  StaticResourceDescriptors,
  StaticResourceMetadata,
  StaticResourceReference,
  StaticResourceSummary,
  StaticTranslatableString,
} from './data';

/** The base: a wrapper over core's JSON for one static type. */
export abstract class JsonWrapper<T extends object> {
  /** Core's JSON, which this reads and writes. */
  protected readonly json: T;

  constructor(json: T) {
    this.json = json;
  }

  /** Core's JSON: the object this wraps, not a copy. */
  toJSON(): T {
    return this.json;
  }
}

/** A field core omits when empty: `null` when absent. */
function optional<V>(value: V | undefined): V | null {
  return value === undefined ? null : value;
}

/** Set a field core omits when empty: `null` omits it. */
function setOptional<T extends object, K extends keyof T>(json: T, key: K, value: T[K] | null): void {
  if (value === null || value === undefined) {
    delete json[key];
  } else {
    json[key] = value;
  }
}

function unwrap<J extends object>(value: JsonWrapper<J> | J): J {
  return value instanceof JsonWrapper ? value.toJSON() : value;
}

// ---------------------------------------------------------------------------

/** What a translatable field accepts: text in the current language, core's
 *  language map, or a wrapper. */
export type TranslatableInput = string | StaticTranslatableString | TranslatableString;

/**
 * A translatable string: language code to text. String-like: `toString()` is
 * the text in the current language, else English, else the lowest language
 * code's, else empty.
 */
export class TranslatableString extends JsonWrapper<StaticTranslatableString> {
  /** A translatable string from text in `lang` (by default the current
   *  language), a language map (copied), or a wrapper (shared). */
  static from(value: TranslatableInput, lang: string = getCurrentLanguage()): TranslatableString {
    if (value instanceof TranslatableString) {
      return value;
    }
    if (typeof value === 'string') {
      return new TranslatableString({ [lang]: value });
    }
    return new TranslatableString({ ...value });
  }

  /** The text in `lang`, falling back as `toString()` does. */
  get(lang: string = getCurrentLanguage()): string {
    const json = this.json;
    if (typeof json[lang] === 'string') return json[lang];
    if (typeof json.en === 'string') return json.en;
    const lowest = Object.keys(json).sort()[0];
    return lowest === undefined ? '' : json[lowest];
  }

  /** Set the text in `lang` (by default the current language), keeping the
   *  other languages'. */
  set(text: string, lang: string = getCurrentLanguage()): void {
    this.json[lang] = text;
  }

  /** The languages this has text in. */
  get languages(): string[] {
    return Object.keys(this.json);
  }

  toString(): string {
    return this.get();
  }
}

/** A translatable field written from input: a plain string sets the current
 *  language's text, keeping the others' (as the ORM's assignment does). */
function translatable(
  existing: StaticTranslatableString | null | undefined,
  value: TranslatableInput,
): StaticTranslatableString {
  if (typeof value === 'string') {
    return { ...(existing ?? {}), [getCurrentLanguage()]: value };
  }
  return unwrap(value);
}

function readTranslatable(value: StaticTranslatableString | null | undefined): TranslatableString | null {
  return value === null || value === undefined ? null : new TranslatableString(value);
}

// ---------------------------------------------------------------------------

/** A graph's node. */
export class Node extends JsonWrapper<StaticNode> {
  /** A node built by core from its JSON as Arches writes it, defaults filled. */
  static create(json: Partial<StaticNode>): Node {
    return new Node(constructStatic('node', json));
  }

  /** How two nodes compare by their ids: one of `"same"`,
   *  `"same_ids_partial"`, `"nodeid_conflict"`, `"nodegroup_id_conflict"`,
   *  `"graph_id_conflict"`, `"different"`. */
  static compare(a: Node | StaticNode, b: Node | StaticNode): string {
    return compareNodes(unwrap(a), unwrap(b));
  }

  /** A copy over a deep copy of the JSON. */
  copy(): Node {
    return new Node(structuredClone(this.json));
  }

  get nodeId(): string { return this.json.nodeid; }
  set nodeId(value: string) { this.json.nodeid = value; }
  get name(): string { return this.json.name; }
  set name(value: string) { this.json.name = value; }
  get alias(): string | null { return this.json.alias; }
  set alias(value: string | null) { this.json.alias = value; }
  get datatype(): string { return this.json.datatype; }
  set datatype(value: string) { this.json.datatype = value; }
  get nodegroupId(): string | null { return this.json.nodegroup_id; }
  set nodegroupId(value: string | null) { this.json.nodegroup_id = value; }
  get graphId(): string { return this.json.graph_id; }
  set graphId(value: string) { this.json.graph_id = value; }
  get isCollector(): boolean { return this.json.is_collector; }
  set isCollector(value: boolean) { this.json.is_collector = value; }
  get isRequired(): boolean { return this.json.isrequired; }
  set isRequired(value: boolean) { this.json.isrequired = value; }
  get exportable(): boolean { return this.json.exportable; }
  set exportable(value: boolean) { this.json.exportable = value; }
  get sortOrder(): number | null { return this.json.sortorder; }
  set sortOrder(value: number | null) { this.json.sortorder = value; }
  get config(): { [key: string]: unknown } { return this.json.config; }
  set config(value: { [key: string]: unknown }) { this.json.config = value; }
  get parentProperty(): string | null { return this.json.parentproperty; }
  set parentProperty(value: string | null) { this.json.parentproperty = value; }
  /** One class reads as a string, several as a list, as core writes them. */
  get ontologyClass(): string | string[] | null { return this.json.ontologyclass; }
  set ontologyClass(value: string | string[] | null) { this.json.ontologyclass = value; }
  get description(): TranslatableString | null { return readTranslatable(this.json.description); }
  set description(value: TranslatableInput | null) {
    this.json.description = value === null ? null : translatable(this.json.description, value);
  }
  get fieldName(): string | null { return this.json.fieldname; }
  set fieldName(value: string | null) { this.json.fieldname = value; }
  get hasCustomAlias(): boolean { return this.json.hascustomalias; }
  set hasCustomAlias(value: boolean) { this.json.hascustomalias = value; }
  get isSearchable(): boolean { return this.json.issearchable; }
  set isSearchable(value: boolean) { this.json.issearchable = value; }
  get isTopNode(): boolean { return this.json.istopnode; }
  set isTopNode(value: boolean) { this.json.istopnode = value; }
  get sourceBranchPublicationId(): string | null { return this.json.sourcebranchpublication_id; }
  set sourceBranchPublicationId(value: string | null) { this.json.sourcebranchpublication_id = value; }
  get sourceIdentifierId(): string | null { return optional(this.json.source_identifier_id); }
  set sourceIdentifierId(value: string | null) { setOptional(this.json, 'source_identifier_id', value); }
  get isImmutable(): boolean | null { return optional(this.json.is_immutable); }
  set isImmutable(value: boolean | null) { setOptional(this.json, 'is_immutable', value); }
}

/** A graph's nodegroup. */
export class Nodegroup extends JsonWrapper<StaticNodegroup> {
  static create(json: Partial<StaticNodegroup>): Nodegroup {
    return new Nodegroup(constructStatic('nodegroup', json));
  }

  copy(): Nodegroup {
    return new Nodegroup(structuredClone(this.json));
  }

  get nodegroupId(): string { return this.json.nodegroupid; }
  set nodegroupId(value: string) { this.json.nodegroupid = value; }
  get cardinality(): string | null { return this.json.cardinality; }
  set cardinality(value: string | null) { this.json.cardinality = value; }
  get parentNodegroupId(): string | null { return this.json.parentnodegroup_id; }
  set parentNodegroupId(value: string | null) { this.json.parentnodegroup_id = value; }
  get legacyGroupId(): string | null { return this.json.legacygroupid; }
  set legacyGroupId(value: string | null) { this.json.legacygroupid = value; }
  get groupingNodeId(): string | null { return optional(this.json.grouping_node_id); }
  set groupingNodeId(value: string | null) { setOptional(this.json, 'grouping_node_id', value); }
  get sourceBranchGraphId(): string | null { return optional(this.json.sourcebranch_graph_id); }
  set sourceBranchGraphId(value: string | null) { setOptional(this.json, 'sourcebranch_graph_id', value); }
}

/** A graph's edge, from a domain node to a range node. */
export class Edge extends JsonWrapper<StaticEdge> {
  static create(json: Partial<StaticEdge>): Edge {
    return new Edge(constructStatic('edge', json));
  }

  copy(): Edge {
    return new Edge(structuredClone(this.json));
  }

  get domainNodeId(): string { return this.json.domainnode_id; }
  set domainNodeId(value: string) { this.json.domainnode_id = value; }
  get rangeNodeId(): string { return this.json.rangenode_id; }
  set rangeNodeId(value: string) { this.json.rangenode_id = value; }
  get edgeId(): string { return this.json.edgeid; }
  set edgeId(value: string) { this.json.edgeid = value; }
  get graphId(): string { return this.json.graph_id; }
  set graphId(value: string) { this.json.graph_id = value; }
  get name(): string | null { return this.json.name; }
  set name(value: string | null) { this.json.name = value; }
  get ontologyProperty(): string | null { return this.json.ontologyproperty; }
  set ontologyProperty(value: string | null) { this.json.ontologyproperty = value; }
  get description(): string | null { return this.json.description; }
  set description(value: string | null) { this.json.description = value; }
  get sourceIdentifierId(): string | null { return optional(this.json.source_identifier_id); }
  set sourceIdentifierId(value: string | null) { setOptional(this.json, 'source_identifier_id', value); }
}

/** A card's constraint: nodes whose values are unique together. */
export class Constraint extends JsonWrapper<StaticConstraint> {
  static create(json: Partial<StaticConstraint>): Constraint {
    return new Constraint(constructStatic('constraint', json));
  }

  get cardId(): string { return this.json.card_id; }
  set cardId(value: string) { this.json.card_id = value; }
  get constraintId(): string { return this.json.constraintid; }
  set constraintId(value: string) { this.json.constraintid = value; }
  get nodes(): string[] { return this.json.nodes; }
  set nodes(value: string[]) { this.json.nodes = value; }
  get uniqueToAllInstances(): boolean { return this.json.uniquetoallinstances; }
  set uniqueToAllInstances(value: boolean) { this.json.uniquetoallinstances = value; }
}

/** A graph's card, for a nodegroup. */
export class Card extends JsonWrapper<StaticCard> {
  static create(json: Partial<StaticCard>): Card {
    return new Card(constructStatic('card', json));
  }

  get active(): boolean { return this.json.active; }
  set active(value: boolean) { this.json.active = value; }
  get cardId(): string { return this.json.cardid; }
  set cardId(value: string) { this.json.cardid = value; }
  get componentId(): string { return this.json.component_id; }
  set componentId(value: string) { this.json.component_id = value; }
  get config(): unknown { return optional(this.json.config); }
  set config(value: unknown) { setOptional(this.json, 'config', value); }
  get constraints(): Constraint[] { return this.json.constraints.map((c) => new Constraint(c)); }
  set constraints(value: (Constraint | StaticConstraint)[]) { this.json.constraints = value.map(unwrap); }
  get cssClass(): string | null { return optional(this.json.cssclass); }
  set cssClass(value: string | null) { setOptional(this.json, 'cssclass', value); }
  get description(): TranslatableString | null { return readTranslatable(this.json.description); }
  set description(value: TranslatableInput | null) {
    this.json.description = value === null ? null : translatable(this.json.description, value);
  }
  get graphId(): string { return this.json.graph_id; }
  set graphId(value: string) { this.json.graph_id = value; }
  get helpEnabled(): boolean { return this.json.helpenabled; }
  set helpEnabled(value: boolean) { this.json.helpenabled = value; }
  get helpText(): TranslatableString { return new TranslatableString(this.json.helptext); }
  set helpText(value: TranslatableInput) { this.json.helptext = translatable(this.json.helptext, value); }
  get helpTitle(): TranslatableString { return new TranslatableString(this.json.helptitle); }
  set helpTitle(value: TranslatableInput) { this.json.helptitle = translatable(this.json.helptitle, value); }
  get instructions(): TranslatableString { return new TranslatableString(this.json.instructions); }
  set instructions(value: TranslatableInput) { this.json.instructions = translatable(this.json.instructions, value); }
  get isEditable(): boolean | null { return this.json.is_editable; }
  set isEditable(value: boolean | null) { this.json.is_editable = value; }
  get name(): TranslatableString { return new TranslatableString(this.json.name); }
  set name(value: TranslatableInput) { this.json.name = translatable(this.json.name, value); }
  get nodegroupId(): string { return this.json.nodegroup_id; }
  set nodegroupId(value: string) { this.json.nodegroup_id = value; }
  get sortOrder(): number | null { return this.json.sortorder; }
  set sortOrder(value: number | null) { this.json.sortorder = value; }
  get visible(): boolean { return this.json.visible; }
  set visible(value: boolean) { this.json.visible = value; }
  get sourceIdentifierId(): string | null { return optional(this.json.source_identifier_id); }
  set sourceIdentifierId(value: string | null) { setOptional(this.json, 'source_identifier_id', value); }
}

/** A card's widget for a node. */
export class CardsXNodesXWidgets extends JsonWrapper<StaticCardsXNodesXWidgets> {
  static create(json: Partial<StaticCardsXNodesXWidgets>): CardsXNodesXWidgets {
    return new CardsXNodesXWidgets(constructStatic('cards_x_nodes_x_widgets', json));
  }

  get cardId(): string { return this.json.card_id; }
  set cardId(value: string) { this.json.card_id = value; }
  get config(): unknown { return this.json.config; }
  set config(value: unknown) { this.json.config = value; }
  get id(): string { return this.json.id; }
  set id(value: string) { this.json.id = value; }
  get label(): TranslatableString { return new TranslatableString(this.json.label); }
  set label(value: TranslatableInput) { this.json.label = translatable(this.json.label, value); }
  get nodeId(): string { return this.json.node_id; }
  set nodeId(value: string) { this.json.node_id = value; }
  get sortOrder(): number | null { return this.json.sortorder; }
  set sortOrder(value: number | null) { this.json.sortorder = value; }
  get visible(): boolean { return this.json.visible; }
  set visible(value: boolean) { this.json.visible = value; }
  get widgetId(): string { return this.json.widget_id; }
  set widgetId(value: string) { this.json.widget_id = value; }
  get sourceIdentifierId(): string | null { return optional(this.json.source_identifier_id); }
  set sourceIdentifierId(value: string | null) { setOptional(this.json, 'source_identifier_id', value); }
}

/** A function attached to a graph, with its config. */
export class FunctionsXGraphs extends JsonWrapper<StaticFunctionsXGraphs> {
  static create(json: Partial<StaticFunctionsXGraphs>): FunctionsXGraphs {
    return new FunctionsXGraphs(constructStatic('functions_x_graphs', json));
  }

  copy(): FunctionsXGraphs {
    return new FunctionsXGraphs(structuredClone(this.json));
  }

  get config(): unknown { return this.json.config; }
  set config(value: unknown) { this.json.config = value; }
  get functionId(): string { return this.json.function_id; }
  set functionId(value: string) { this.json.function_id = value; }
  get graphId(): string { return this.json.graph_id; }
  set graphId(value: string) { this.json.graph_id = value; }
  get id(): string { return this.json.id; }
  set id(value: string) { this.json.id = value; }
}

/** A graph's publication. */
export class Publication extends JsonWrapper<StaticPublication> {
  static create(json: Partial<StaticPublication>): Publication {
    return new Publication(constructStatic('publication', json));
  }

  copy(): Publication {
    return new Publication(structuredClone(this.json));
  }

  get graphId(): string { return this.json.graph_id; }
  set graphId(value: string) { this.json.graph_id = value; }
  get notes(): string | null { return this.json.notes; }
  set notes(value: string | null) { this.json.notes = value; }
  get publicationId(): string { return this.json.publicationid; }
  set publicationId(value: string) { this.json.publicationid = value; }
  get publishedTime(): string { return this.json.published_time; }
  set publishedTime(value: string) { this.json.published_time = value; }
}

/** A graph's metadata, without its nodes: what a graph list holds. Arches'
 *  other graph fields are kept, and read with `extra(name)`. */
export class GraphMeta extends JsonWrapper<StaticGraphMeta> {
  static create(json: Partial<StaticGraphMeta>): GraphMeta {
    return new GraphMeta(constructStatic('graph_meta', json));
  }

  /** One of Arches' other graph fields, as it came; `null` when absent. */
  extra(name: string): unknown {
    return optional(this.json[name]);
  }

  get graphId(): string { return this.json.graphid; }
  set graphId(value: string) { this.json.graphid = value; }
  get author(): string | null { return this.json.author; }
  set author(value: string | null) { this.json.author = value; }
  /** How many cards the graph has. */
  get cards(): number | null { return this.json.cards; }
  set cards(value: number | null) { this.json.cards = value; }
  get cardsXNodesXWidgets(): number | null { return this.json.cards_x_nodes_x_widgets; }
  set cardsXNodesXWidgets(value: number | null) { this.json.cards_x_nodes_x_widgets = value; }
  get color(): string | null { return this.json.color; }
  set color(value: string | null) { this.json.color = value; }
  get description(): TranslatableString | null { return readTranslatable(this.json.description); }
  set description(value: TranslatableInput | null) {
    this.json.description = value === null ? null : translatable(this.json.description, value);
  }
  get edges(): number | null { return this.json.edges; }
  set edges(value: number | null) { this.json.edges = value; }
  get iconClass(): string | null { return this.json.iconclass; }
  set iconClass(value: string | null) { this.json.iconclass = value; }
  get isEditable(): boolean | null { return this.json.is_editable; }
  set isEditable(value: boolean | null) { this.json.is_editable = value; }
  get isResource(): boolean | null { return this.json.isresource; }
  set isResource(value: boolean | null) { this.json.isresource = value; }
  get jsonLdContext(): unknown { return this.json.jsonldcontext; }
  set jsonLdContext(value: unknown) { this.json.jsonldcontext = value; }
  get name(): TranslatableString | null { return readTranslatable(this.json.name); }
  set name(value: TranslatableInput | null) {
    this.json.name = value === null ? null : translatable(this.json.name, value);
  }
  get nodegroups(): number | null { return this.json.nodegroups; }
  set nodegroups(value: number | null) { this.json.nodegroups = value; }
  get nodes(): number | null { return this.json.nodes; }
  set nodes(value: number | null) { this.json.nodes = value; }
  get ontologyId(): string[] | null { return this.json.ontology_id; }
  set ontologyId(value: string[] | null) { this.json.ontology_id = value; }
  get publication(): { [key: string]: string | null } | null { return this.json.publication; }
  set publication(value: { [key: string]: string | null } | null) { this.json.publication = value; }
  get relatableResourceModelIds(): string[] { return this.json.relatable_resource_model_ids; }
  set relatableResourceModelIds(value: string[]) { this.json.relatable_resource_model_ids = value; }
  get resource2ResourceConstraints(): unknown[] | null { return this.json.resource_2_resource_constraints; }
  set resource2ResourceConstraints(value: unknown[] | null) { this.json.resource_2_resource_constraints = value; }
  get root(): Node | null { return this.json.root === null ? null : new Node(this.json.root); }
  set root(value: Node | StaticNode | null) { this.json.root = value === null ? null : unwrap(value); }
  get slug(): string | null { return this.json.slug; }
  set slug(value: string | null) { this.json.slug = value; }
  get subtitle(): TranslatableString | null { return readTranslatable(this.json.subtitle); }
  set subtitle(value: TranslatableInput | null) {
    this.json.subtitle = value === null ? null : translatable(this.json.subtitle, value);
  }
  get version(): string | null { return this.json.version; }
  set version(value: string | null) { this.json.version = value; }
}

/**
 * The language a read in `lang` gives among `held`: `lang` if held, else the
 * current language if held, else "en", else the lowest code held; `undefined`
 * if none is. A blank language is none. As core's descriptors resolve it.
 */
export function resolveLanguage(held: string[], lang?: string): string | undefined {
  const find = (l: string | undefined) => {
    const trimmed = l?.trim();
    return trimmed && held.includes(trimmed) ? trimmed : undefined;
  };
  return find(lang) ?? find(getCurrentLanguage()) ?? find('en') ?? [...held].sort()[0];
}

/**
 * A descriptor (a name, description or map popup): a `String` in one
 * language, chosen when made (see `resolveLanguage`), holding every
 * language's text. Compare with `==` or `String(...)`: as any `String`
 * object, it is not `===` a string.
 */
export class DescriptorString extends String {
  /** The language this string is in. */
  readonly language: string;
  private readonly byLanguage: Readonly<Record<string, string>>;

  constructor(byLanguage: Record<string, string>, lang?: string) {
    const language = resolveLanguage(Object.keys(byLanguage), lang) ?? '';
    super(byLanguage[language] ?? '');
    this.language = language;
    this.byLanguage = { ...byLanguage };
  }

  /** The text in `lang`, falling back as `resolveLanguage` does; "" if none. */
  get(lang?: string): string {
    const language = resolveLanguage(Object.keys(this.byLanguage), lang);
    return language === undefined ? '' : this.byLanguage[language];
  }

  /** The languages this has text in. */
  get languages(): string[] {
    return Object.keys(this.byLanguage).sort();
  }

  /** Every language's text. */
  get translations(): Record<string, string> {
    return { ...this.byLanguage };
  }
}

/** What a descriptor accepts: text in the current language, or every
 *  language's (a `DescriptorString` or a language map). */
export type DescriptorInput = string | DescriptorString | Record<string, string>;

type DescriptorKey = 'name' | 'map_popup' | 'description';
const DESCRIPTOR_KEYS: readonly DescriptorKey[] = ['name', 'map_popup', 'description'];
const DESCRIPTOR_FIELD_KEYS = { name: 'name', mapPopup: 'map_popup', description: 'description' } as const;

/** A resource's descriptors: its name, map popup and description in each
 *  language computed (Arches' per-language form), and its slug and
 *  representative point, each `null` until built. */
export class ResourceDescriptors extends JsonWrapper<StaticResourceDescriptors> {
  static create(json: Partial<StaticResourceDescriptors>): ResourceDescriptors {
    return new ResourceDescriptors(constructStatic('resource_descriptors', json));
  }

  /** No descriptors. */
  static empty(): ResourceDescriptors {
    return new ResourceDescriptors({});
  }

  /** Whether every descriptor is absent, as core reads it (an empty string
   *  is a descriptor). */
  isEmpty(): boolean {
    return (
      this.entries().every(([, entry]) => DESCRIPTOR_KEYS.every((key) => entry[key] == null)) &&
      this.json.slug == null &&
      this.json.point == null
    );
  }

  copy(): ResourceDescriptors {
    return new ResourceDescriptors(structuredClone(this.json));
  }

  /** The languages these hold descriptors in. */
  get languages(): string[] {
    return this.entries().map(([language]) => language).sort();
  }

  /** A descriptor in `lang`, falling back as `resolveLanguage` does among the
   *  languages that have it; `null` if none has. */
  get(field: keyof typeof DESCRIPTOR_FIELD_KEYS, lang?: string): DescriptorString | null {
    const byLanguage: Record<string, string> = {};
    for (const [language, entry] of this.entries()) {
      const text = entry[DESCRIPTOR_FIELD_KEYS[field]];
      if (typeof text === 'string') byLanguage[language] = text;
    }
    return Object.keys(byLanguage).length ? new DescriptorString(byLanguage, lang) : null;
  }

  /** Set a descriptor: a string in the current language, keeping the others';
   *  every language's text, replacing them; `null` removes it in every one. */
  set(field: keyof typeof DESCRIPTOR_FIELD_KEYS, value: DescriptorInput | null): void {
    const key = DESCRIPTOR_FIELD_KEYS[field];
    const byLanguage = typeof value === 'string' ? { [getCurrentLanguage()]: value } : value;
    if (typeof value !== 'string') {
      for (const [, entry] of this.entries()) delete entry[key];
    }
    const translations = byLanguage instanceof DescriptorString ? byLanguage.translations : byLanguage;
    for (const [language, text] of Object.entries(translations ?? {})) {
      const entry = this.json[language];
      if (typeof entry === 'object') {
        entry[key] = text;
      } else {
        this.json[language] = { [key]: text };
      }
    }
  }

  /** Each language's descriptors: the entries that are objects. */
  private entries(): [string, StaticLanguageDescriptors][] {
    return Object.entries(this.json).filter(
      (pair): pair is [string, StaticLanguageDescriptors] => typeof pair[1] === 'object' && pair[1] !== null,
    );
  }

  get name(): DescriptorString | null { return this.get('name'); }
  set name(value: DescriptorInput | null) { this.set('name', value); }
  get mapPopup(): DescriptorString | null { return this.get('mapPopup'); }
  set mapPopup(value: DescriptorInput | null) { this.set('mapPopup', value); }
  get description(): DescriptorString | null { return this.get('description'); }
  set description(value: DescriptorInput | null) { this.set('description', value); }
  get slug(): string | null { return optional(this.json.slug); }
  set slug(value: string | null) { setOptional(this.json, 'slug', value); }
  /** A geojson Point, as a string. */
  get point(): string | null { return optional(this.json.point); }
  set point(value: string | null) { setOptional(this.json, 'point', value); }
}

function readDescriptors(json: StaticResourceDescriptors | undefined): ResourceDescriptors | null {
  return json === undefined ? null : new ResourceDescriptors(json);
}

/** A resource's summary: its instance fields, without tiles. */
export class ResourceSummary extends JsonWrapper<StaticResourceSummary> {
  static create(json: Partial<StaticResourceSummary>): ResourceSummary {
    return new ResourceSummary(constructStatic('resource_summary', json));
  }

  /** The summaries of a business data file's resources, without reading
   *  their tiles: core's reading, as on every backend. */
  static fromBusinessData(json: string): ResourceSummary[] {
    return summariesFromBusinessDataJson(json).map((s: StaticResourceSummary) => new ResourceSummary(s));
  }

  copy(): ResourceSummary {
    return new ResourceSummary(structuredClone(this.json));
  }

  /** The resource's metadata header, as core makes it from a summary. */
  toMetadata(): ResourceMetadata {
    return new ResourceMetadata(summaryToMetadata(this.json));
  }

  get resourceInstanceId(): string { return this.json.resourceinstanceid; }
  set resourceInstanceId(value: string) { this.json.resourceinstanceid = value; }
  get graphId(): string { return this.json.graph_id; }
  set graphId(value: string) { this.json.graph_id = value; }
  get name(): string { return this.json.name; }
  set name(value: string) { this.json.name = value; }
  get descriptors(): ResourceDescriptors | null { return readDescriptors(this.json.descriptors); }
  set descriptors(value: ResourceDescriptors | StaticResourceDescriptors | null) {
    setOptional(this.json, 'descriptors', value === null ? null : unwrap(value));
  }
  get metadata(): { [key: string]: string } { return this.json.metadata; }
  set metadata(value: { [key: string]: string }) { this.json.metadata = value; }
  get createdTime(): string | null { return optional(this.json.createdtime); }
  set createdTime(value: string | null) { setOptional(this.json, 'createdtime', value); }
  get lastModified(): string | null { return optional(this.json.lastmodified); }
  set lastModified(value: string | null) { setOptional(this.json, 'lastmodified', value); }
  get publicationId(): string | null { return optional(this.json.publication_id); }
  set publicationId(value: string | null) { setOptional(this.json, 'publication_id', value); }
  get principalUserId(): number | null { return optional(this.json.principaluser_id); }
  set principalUserId(value: number | null) { setOptional(this.json, 'principaluser_id', value); }
  get legacyId(): string | null { return this.json.legacyid; }
  set legacyId(value: string | null) { this.json.legacyid = value; }
  get graphPublicationId(): string | null { return optional(this.json.graph_publication_id); }
  set graphPublicationId(value: string | null) { setOptional(this.json, 'graph_publication_id', value); }
  get resourceInstanceLifecycleStateId(): string | null {
    return optional(this.json.resource_instance_lifecycle_state_id);
  }
  set resourceInstanceLifecycleStateId(value: string | null) {
    setOptional(this.json, 'resource_instance_lifecycle_state_id', value);
  }
  /** The lifecycle states that conflicted when this was read; empty if none. */
  get lifecycleStateConflict(): string[] { return this.json.lifecycle_state_conflict ?? []; }
  set lifecycleStateConflict(value: string[]) {
    setOptional(this.json, 'lifecycle_state_conflict', value.length ? value : null);
  }
}

/** A resource instance's own fields: a resource's `resourceInstance`. */
export class ResourceMetadata extends JsonWrapper<StaticResourceMetadata> {
  static create(json: Partial<StaticResourceMetadata>): ResourceMetadata {
    return new ResourceMetadata(constructStatic('resource_metadata', json));
  }

  copy(): ResourceMetadata {
    return new ResourceMetadata(structuredClone(this.json));
  }

  get descriptors(): ResourceDescriptors { return new ResourceDescriptors(this.json.descriptors); }
  set descriptors(value: ResourceDescriptors | StaticResourceDescriptors) { this.json.descriptors = unwrap(value); }
  get graphId(): string { return this.json.graph_id; }
  set graphId(value: string) { this.json.graph_id = value; }
  get name(): string { return this.json.name; }
  set name(value: string) { this.json.name = value; }
  get resourceInstanceId(): string { return this.json.resourceinstanceid; }
  set resourceInstanceId(value: string) { this.json.resourceinstanceid = value; }
  get publicationId(): string | null { return optional(this.json.publication_id); }
  set publicationId(value: string | null) { setOptional(this.json, 'publication_id', value); }
  get principalUserId(): number | null { return optional(this.json.principaluser_id); }
  set principalUserId(value: number | null) { setOptional(this.json, 'principaluser_id', value); }
  get legacyId(): string | null { return this.json.legacyid; }
  set legacyId(value: string | null) { this.json.legacyid = value; }
  get graphPublicationId(): string | null { return optional(this.json.graph_publication_id); }
  set graphPublicationId(value: string | null) { setOptional(this.json, 'graph_publication_id', value); }
  get createdTime(): string | null { return optional(this.json.createdtime); }
  set createdTime(value: string | null) { setOptional(this.json, 'createdtime', value); }
  get lastModified(): string | null { return optional(this.json.lastmodified); }
  set lastModified(value: string | null) { setOptional(this.json, 'lastmodified', value); }
  get resourceInstanceLifecycleStateId(): string | null {
    return optional(this.json.resource_instance_lifecycle_state_id);
  }
  set resourceInstanceLifecycleStateId(value: string | null) {
    setOptional(this.json, 'resource_instance_lifecycle_state_id', value);
  }
  get lifecycleStateConflict(): string[] { return this.json.lifecycle_state_conflict ?? []; }
  set lifecycleStateConflict(value: string[]) {
    setOptional(this.json, 'lifecycle_state_conflict', value.length ? value : null);
  }
}

/** A reference to a resource, as a resource-instance value holds one. */
export class ResourceReference extends JsonWrapper<StaticResourceReference> {
  static create(json: Partial<StaticResourceReference>): ResourceReference {
    return new ResourceReference(constructStatic('resource_reference', json));
  }

  copy(): ResourceReference {
    return new ResourceReference(structuredClone(this.json));
  }

  get id(): string { return this.json.id; }
  set id(value: string) { this.json.id = value; }
  get graphId(): string { return this.json.graphId; }
  set graphId(value: string) { this.json.graphId = value; }
  get type(): string | null { return optional(this.json.type); }
  set type(value: string | null) { setOptional(this.json, 'type', value); }
  get typeName(): string | null { return optional(this.json.typeName); }
  set typeName(value: string | null) { setOptional(this.json, 'typeName', value); }
  get title(): string | null { return optional(this.json.title); }
  set title(value: string | null) { setOptional(this.json, 'title', value); }
  get descriptors(): ResourceDescriptors | null { return readDescriptors(this.json.descriptors ?? undefined); }
  set descriptors(value: ResourceDescriptors | StaticResourceDescriptors | null) {
    setOptional(this.json, 'descriptors', value === null ? null : unwrap(value));
  }
  get legacyId(): string | null { return optional(this.json.legacyid); }
  set legacyId(value: string | null) { setOptional(this.json, 'legacyid', value); }
  get root(): unknown { return optional(this.json.root); }
  set root(value: unknown) { setOptional(this.json, 'root', value); }
  get meta(): { [key: string]: unknown } | null { return optional(this.json.meta); }
  set meta(value: { [key: string]: unknown } | null) { setOptional(this.json, 'meta', value); }
}
