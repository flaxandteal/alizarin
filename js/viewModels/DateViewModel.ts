import { IViewModel } from "../interfaces";
import { PseudoValue } from "../pseudos";
import { StaticTile } from "../static-types";
import type { Node } from "../static/wrappers";

export class DateViewModel extends Date implements IViewModel {
  _: IViewModel | Promise<IViewModel> | undefined = undefined;
  __parentPseudo: PseudoValue<any> | undefined;
  __original: string;
  then: undefined;

  describeField = () => (this.__parentPseudo ? this.__parentPseudo.describeField() : null)
  describeFieldGroup = () => (this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null)

  __forJsonCache(): null {
    return null;
  }

  constructor(val: string) {
    super(val);
    this.__original = val;
  }

  static __create(
    tile: StaticTile,
    node: Node,
    value: any,
  ): DateViewModel | Promise<DateViewModel | null> | null {
    if (value instanceof Promise) {
      return value.then((value) =>
        DateViewModel.__create(tile, node, value),
      );
    }

    // Core's value for this node, as BooleanViewModel's.
    let val: string | {[key: string]: string} | any = value;
    if (val && typeof val == "object" && val['en'] !== undefined) {
      val = val.en;
    }
    if (!tile || val === null || val === undefined || val === '') {
      return null;
    }
    if (typeof val != "string") {
      throw new Error("Date should be a string");
    }
    const str = new DateViewModel(val);
    return str;
  }

  async forJson() {
    try {
      return this.toISOString();
    } catch (e) {
      console.warn(e);
      return this.__original;
    }
  }

  __asTileData() {
    return this.toISOString();
  }
}
