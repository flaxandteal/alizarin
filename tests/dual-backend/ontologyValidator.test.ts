/**
 * Dual-backend: core's OntologyValidator, and graph building validated by it.
 * Python: crates/alizarin-python/tests/test_ontology_validator.py.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/ontologyValidator.test.ts
 *   npx vitest run -c vitest.napi.config.js tests/dual-backend/ontologyValidator.test.ts
 */
import { describe, expect, test } from "vitest";
import * as fs from "fs";
import * as path from "path";
import * as wasm from "../../pkg/alizarin";
import { getBackend, getNapiModule } from "../../js/backend";

const backend = getBackend();
const module: any = backend === "napi" ? getNapiModule() : wasm;
const CRM = "http://www.cidoc-crm.org/cidoc-crm/";
const rdfs = fs.readFileSync(path.join(__dirname, "../data/ontologies/cidoc_crm/cidoc_crm_v6.2.xml"), "utf8");

/** A model whose one node is `range`, under the root by P1_is_identified_by. */
const instructions = (range: string) =>
  "action,subject,object,params.name,params.datatype,params.cardinality,params.ontology_class,params.parent_property\n" +
  `create_model,monument,,Monument,,,${CRM}E1_CRM_Entity,\n` +
  `add_node,monument,name,Name,string,n,${CRM}${range},${CRM}P1_is_identified_by\n`;

describe(`OntologyValidator [${backend} backend]`, () => {
  const validator = new module.OntologyValidator([rdfs]);

  test("knows the ontology's classes", () => {
    // 86 declared, and the six primitive value classes the RDFS leaves out.
    expect(validator.classCount).toBe(92);
    expect(validator.isValidClass(`${CRM}E1_CRM_Entity`)).toBe(true);
    expect(validator.isValidClass(`${CRM}E62_String`)).toBe(true);
    expect(validator.isValidClass(`${CRM}E999`)).toBe(false);
  });

  test("validates an edge, as core words it", () => {
    expect(() => validator.validateEdge(`${CRM}E1_CRM_Entity`, `${CRM}P1_is_identified_by`, `${CRM}E41_Appellation`)).not.toThrow();
    expect(() => validator.validateEdge(`${CRM}E41_Appellation`, `${CRM}P1_is_identified_by`, `${CRM}E53_Place`)).toThrow(
      "Class 'E53_Place' is not a valid range for property 'P1_is_identified_by' on domain 'E41_Appellation' (declared range: E41_Appellation)",
    );
  });

  test("a graph built with it is validated; without it, not", () => {
    expect(module.buildGraphFromCsvWithOntology(instructions("E41_Appellation"), null, validator)).toBeTruthy();
    expect(() => module.buildGraphFromCsvWithOntology(instructions("E53_Place"), null, validator)).toThrow(
      "Ontology validation error: Class 'E53_Place' is not a valid range for property 'P1_is_identified_by' on domain 'E1_CRM_Entity'",
    );
    expect(module.buildGraphFromCsv(instructions("E53_Place"), null)).toBeTruthy();
    // The validator is borrowed, not consumed: it still works.
    expect(validator.classCount).toBe(92);
  });

  test("strict_ontology refuses a node with no property; lenient skips it", () => {
    const noProperty = instructions("E41_Appellation").replace(`${CRM}P1_is_identified_by`, "");
    expect(module.buildGraphFromCsvWithOntology(noProperty, null, validator)).toBeTruthy();
    expect(() => module.buildGraphFromCsvWithOntology(noProperty, { strict_ontology: true }, validator)).toThrow(
      "no property, which a strict ontology check requires",
    );
  });

  test("alias_clash reaches core", () => {
    // "rename" and "refuse" are core's; anything else is refused by core.
    expect(module.buildGraphFromCsv(instructions("E41_Appellation"), { alias_clash: "refuse" })).toBeTruthy();
    expect(() => module.buildGraphFromCsv(instructions("E41_Appellation"), { alias_clash: "sometimes" })).toThrow(
      "unknown variant `sometimes`",
    );
  });
});
