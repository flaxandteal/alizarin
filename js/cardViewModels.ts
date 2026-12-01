/**
 * Card traversal: a resource read by its cards, the shape the Arches UI
 * shows, rather than its node tree. `instanceWrapper.traversalMode = 'card'`
 * makes the root view model a RootCardViewModel.
 *
 * The cards are core's (`serializeRootCards`): each card's slug, its widgets'
 * node aliases, and each instance's tile. A widget's value is the node view
 * model on that tile, from the instance wrapper's pseudo cache: the same value
 * node traversal gives, and assigning it records the same edit, applied by
 * `$commit()`. Python's are in card_view_model.py.
 */
import { AttrPromise } from "./utils";

type CardOrList = CardViewModel | CardListViewModel;

function wrapCard(wrapper: any, card: any, parentTileId: string | null): CardOrList {
  return card.cardinality === "n"
    ? new CardListViewModel(wrapper, card)
    : new CardViewModel(wrapper, card, parentTileId, "1");
}

/** Cards by slug and by card id. */
function bySlug(cards: any[], vms: CardOrList[]): Map<string, CardOrList> {
  const index = new Map<string, CardOrList>();
  cards.forEach((card, i) => {
    if (card.slug) index.set(card.slug, vms[i]);
    if (card.card_id) index.set(card.card_id, vms[i]);
  });
  return index;
}

/** The node view model of `alias` on tile `tileId`: a pending value first. */
async function widgetValue(wrapper: any, alias: string, tileId: string | null): Promise<any> {
  const pending = wrapper.pendingValue(tileId, alias);
  if (pending) return pending.value;
  if (tileId === null) return null;
  for (const pseudo of (await wrapper.retrievePseudo(alias)) ?? []) {
    if (Array.isArray(pseudo)) {
      // A list's items are its values' view models; their tiles, __tileIds.
      const index = (pseudo as any).__tileIds?.indexOf(tileId) ?? -1;
      if (index >= 0) return await pseudo[index];
    } else if ((pseudo as any)?.tile?.tileid === tileId) {
      return (pseudo as any).getValue();
    }
  }
  return null;
}

/** A card's own details, kept apart from the widgets and child cards it names. */
interface CardInfo {
  cardId: string;
  name: any;
  slug: string;
  /** The card instance's tile, or null if it has none yet. */
  tileId: string | null;
  cardinality: string;
  /** The widgets' node aliases, in card order. */
  widgets: string[];
  /** The child cards, in card order. */
  cards: CardOrList[];
}

/**
 * One card, or one instance of a cardinality-n card: its widgets' values and
 * its child cards, by node alias and by card slug (or id); its own details
 * as `$card` (a node alias can't clash with that). A name it lacks reads as
 * undefined.
 */
class CardViewModel {
  [key: string | symbol]: any;
  then = undefined;

  readonly $card: CardInfo;

  constructor(wrapper: any, card: any, parentTileId: string | null, cardinality: string) {
    const tileId: string | null = card.tile_id ?? null;
    const cards = (card.cards ?? []).map((child: any) => wrapCard(wrapper, child, tileId));
    this.$card = {
      cardId: card.card_id,
      name: card.name,
      slug: card.slug,
      tileId,
      cardinality,
      widgets: (card.widgets ?? []).map((w: any) => w.node_alias).filter(Boolean),
      cards,
    };
    const widgets = new Set(this.$card.widgets);
    const children = bySlug(card.cards ?? [], cards);
    const slug = this.$card.slug;
    return new Proxy(this, {
      get: (object, key) => {
        if (typeof key === "symbol" || key in object) return (object as any)[key];
        if (widgets.has(key)) {
          return new AttrPromise((resolve, reject) => widgetValue(wrapper, key, tileId).then(resolve, reject));
        }
        return children.get(key);
      },
      set: (_object, key, value) => {
        const k = String(key);
        if (!widgets.has(k)) {
          throw Error(`Card '${slug}' has no widget '${k}'`);
        }
        if (tileId !== null) {
          wrapper.recordEdit({ op: "set", tile: tileId, alias: k, value });
          wrapper.setPendingValue(tileId, k, value);
        } else if (cardinality === "n") {
          throw Error(`${slug} is multi-valued: set values on one of its instances`);
        } else {
          // No tile yet: core adds it under the parent card's.
          wrapper.recordEdit({ op: "set", parent: parentTileId, alias: k, value });
          wrapper.setPendingValue(null, k, value);
        }
        return true;
      },
    });
  }
}

/** A cardinality-n card: its instances, each a CardViewModel, in order; its own details as `$card`. */
class CardListViewModel extends Array<CardViewModel> {
  $card!: { cardId: string; name: any; slug: string; cardinality: "n" };

  constructor(wrapper?: any, card?: any) {
    super();
    // Array methods (map, slice) construct with no arguments.
    if (card === undefined) return;
    this.$card = { cardId: card.card_id, name: card.name, slug: card.slug, cardinality: "n" };
    for (const instance of card.instances ?? []) {
      this.push(new CardViewModel(wrapper, { ...card, ...instance }, null, "n"));
    }
  }
}

/**
 * The root cards, by slug (or id), and in order (iterate, or `$cards`). A
 * name it lacks reads as undefined.
 */
class RootCardViewModel {
  [key: string | symbol]: any;
  then = undefined;

  readonly $cards: CardOrList[];

  constructor(wrapper: any, rootCards: any[]) {
    this.$cards = rootCards.map((card) => wrapCard(wrapper, card, null));
    const index = bySlug(rootCards, this.$cards);
    return new Proxy(this, {
      get: (object, key) => {
        if (typeof key === "symbol" || key in object) return (object as any)[key];
        return index.get(key);
      },
    });
  }

  [Symbol.iterator]() {
    return this.$cards[Symbol.iterator]();
  }

  /** Whether there is a root card of this slug (or id). */
  async __has(key: string): Promise<boolean> {
    return this[key] !== undefined;
  }
}

export { CardViewModel, CardListViewModel, RootCardViewModel };
