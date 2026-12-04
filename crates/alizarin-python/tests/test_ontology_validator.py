"""
Core's OntologyValidator, and graph building validated by it.
JS (WASM and NAPI): tests/dual-backend/ontologyValidator.test.ts.
"""

import os

import pytest

import alizarin

RDFS = os.path.join(os.path.dirname(__file__), "../../../tests/data/ontologies/cidoc_crm/cidoc_crm_v6.2.xml")
CRM = "http://www.cidoc-crm.org/cidoc-crm/"


def instructions(range_class: str) -> str:
    """A model whose one node is `range_class`, under the root by P1_is_identified_by."""
    return (
        "action,subject,object,params.name,params.datatype,params.cardinality,params.ontology_class,params.parent_property\n"
        f"create_model,monument,,Monument,,,{CRM}E1_CRM_Entity,\n"
        f"add_node,monument,name,Name,string,n,{CRM}{range_class},{CRM}P1_is_identified_by\n"
    )


@pytest.fixture(scope="module")
def validator():
    return alizarin.OntologyValidator([RDFS])


def test_knows_the_ontologys_classes(validator):
    # 86 declared, and the six primitive value classes the RDFS leaves out.
    assert validator.class_count == 92
    assert validator.is_valid_class(f"{CRM}E1_CRM_Entity")
    assert validator.is_valid_class(f"{CRM}E62_String")
    assert not validator.is_valid_class(f"{CRM}E999")


def test_validates_an_edge_as_core_words_it(validator):
    validator.validate_edge(f"{CRM}E1_CRM_Entity", f"{CRM}P1_is_identified_by", f"{CRM}E41_Appellation")
    with pytest.raises(ValueError) as error:
        validator.validate_edge(f"{CRM}E41_Appellation", f"{CRM}P1_is_identified_by", f"{CRM}E53_Place")
    assert str(error.value) == (
        "Class 'E53_Place' is not a valid range for property 'P1_is_identified_by' on domain "
        "'E41_Appellation' (declared range: E41_Appellation)"
    )


def test_a_graph_built_with_it_is_validated_and_without_it_not(validator):
    assert alizarin.build_graph_from_csv(instructions("E41_Appellation"), ontology_validator=validator)
    with pytest.raises(ValueError, match="Ontology validation error: Class 'E53_Place' is not a valid range"):
        alizarin.build_graph_from_csv(instructions("E53_Place"), ontology_validator=validator)
    assert alizarin.build_graph_from_csv(instructions("E53_Place"))


def test_strict_ontology_refuses_a_node_with_no_property_and_lenient_skips_it(validator):
    no_property = instructions("E41_Appellation").replace(f"{CRM}P1_is_identified_by", "")
    assert alizarin.build_graph_from_csv(no_property, ontology_validator=validator)
    with pytest.raises(ValueError, match="no property, which a strict ontology check requires"):
        alizarin.build_graph_from_csv(no_property, ontology_validator=validator, strict_ontology=True)


def test_alias_clash_reaches_core():
    # "rename" and "refuse" are core's; anything else is refused by core.
    assert alizarin.build_graph_from_csv(instructions("E41_Appellation"), alias_clash="refuse")
    with pytest.raises(ValueError, match="unknown variant `sometimes`"):
        alizarin.build_graph_from_csv(instructions("E41_Appellation"), alias_clash="sometimes")
