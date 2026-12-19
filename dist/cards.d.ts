declare class CardComponent {
    id: string;
    name: string;
    constructor(id: string, name: string);
}
declare class Widget {
    id: string;
    name: string;
    datatype: string;
    defaultConfig: string;
    constructor(id: string, name: string, datatype: string, defaultConfig: string);
    getDefaultConfig(): {
        [key: string]: any;
    };
}
declare const DEFAULT_CARD_COMPONENT: CardComponent;
/** The default widget for a node (a `Node`, or core's JSON for one: only its
 *  datatype is read). */
declare function getDefaultWidgetForNode(node: {
    datatype: string;
}, preferences?: {
    [key: string]: string;
}): Widget;
export { DEFAULT_CARD_COMPONENT, CardComponent, getDefaultWidgetForNode, Widget };
