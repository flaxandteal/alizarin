type CardOrList = CardViewModel | CardListViewModel;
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
declare class CardViewModel {
    [key: string | symbol]: any;
    then: any;
    readonly $card: CardInfo;
    constructor(wrapper: any, card: any, parentTileId: string | null, cardinality: string);
}
/** A cardinality-n card: its instances, each a CardViewModel, in order; its own details as `$card`. */
declare class CardListViewModel extends Array<CardViewModel> {
    $card: {
        cardId: string;
        name: any;
        slug: string;
        cardinality: "n";
    };
    constructor(wrapper?: any, card?: any);
}
/**
 * The root cards, by slug (or id), and in order (iterate, or `$cards`). A
 * name it lacks reads as undefined.
 */
declare class RootCardViewModel {
    [key: string | symbol]: any;
    then: any;
    readonly $cards: CardOrList[];
    constructor(wrapper: any, rootCards: any[]);
    [Symbol.iterator](): ArrayIterator<CardOrList>;
    /** Whether there is a root card of this slug (or id). */
    __has(key: string): Promise<boolean>;
}
export { CardViewModel, CardListViewModel, RootCardViewModel };
