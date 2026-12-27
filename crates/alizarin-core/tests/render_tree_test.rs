//! The render tree (`SerializationMode::Render`) from the instance wrapper's
//! `serialize_tree`: the whole tree, a subtree by node and tile, and the
//! depth bound. Over the nested-groups fixture: `title`, and
//! `location` > `address` (a tile with no `location` tile) > `full_address`.

use alizarin_core::renderers::{
    render_flat_markdown, render_markdown, render_resource, GraphNodes, RenderFormat,
    RenderOptions, RenderRequest, UrlTemplates,
};
use alizarin_core::type_serialization::SerializationContext;
use alizarin_core::{
    GraphModelAccess, GraphWrapper, ResourceInstanceWrapperCore, SerializationOptions,
    StaticResource, TreeSelector,
};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

const TITLE_ID: &str = "0d0d0d0d-0000-4000-8000-000000000011";

fn read(name: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/nested-groups");
    std::fs::read_to_string(dir.join(name)).unwrap()
}

fn wrapper() -> (ResourceInstanceWrapperCore, GraphModelAccess) {
    let graph = serde_json::from_str::<GraphWrapper>(&read("graph.json"))
        .unwrap()
        .graph
        .remove(0);
    let resource: StaticResource = serde_json::from_str(&read("resource.json")).unwrap();
    let model = GraphModelAccess::new_eager(Arc::new(graph.clone()), true);
    let mut core = ResourceInstanceWrapperCore::new(graph.graphid.clone());
    core.load_resource(resource, &model, true);
    (core, model)
}

fn render(selector: Option<TreeSelector>, max_depth: Option<usize>) -> Result<Value, String> {
    let (core, model) = wrapper();
    core.serialize_tree(
        &model,
        SerializationOptions::render("en"),
        SerializationContext::empty(),
        None,
        selector.as_ref(),
        max_depth,
    )
}

fn select(node: &str, tile: Option<&str>) -> Option<TreeSelector> {
    Some(TreeSelector {
        node: node.into(),
        tile: tile.map(str::to_string),
    })
}

fn text(text: &str) -> Value {
    json!({"@kind": "text", "text": text})
}

#[test]
fn the_whole_tree_is_its_leaves_in_the_trees_shape() {
    assert_eq!(
        render(None, None).unwrap(),
        json!({
            "location": {"address": [{"full_address": text("1 Main St")}]},
            "title": text("Fort"),
        })
    );
}

#[test]
fn the_tree_in_display_mode_is_as_display_gives_it() {
    let (core, model) = wrapper();
    let tree = core
        .serialize_tree(
            &model,
            SerializationOptions::display("en"),
            SerializationContext::empty(),
            None,
            None,
            None,
        )
        .unwrap();
    assert_eq!(
        tree,
        json!({"location": {"address": [{"full_address": "1 Main St"}]}, "title": "Fort"})
    );
}

#[test]
fn max_depth_leaves_out_what_is_below_it() {
    // `location` is at depth 1 and `address` at 2: an empty, tile-less
    // `location` is left out, as display leaves it out.
    assert_eq!(
        render(None, Some(1)).unwrap(),
        json!({"title": text("Fort")})
    );
    assert_eq!(render(None, Some(0)).unwrap(), json!({}));
}

#[test]
fn a_subtree_starts_at_its_node_by_alias_or_id() {
    assert_eq!(
        render(select("address", None), None).unwrap(),
        json!({"full_address": text("1 Main St")})
    );
    assert_eq!(render(select(TITLE_ID, None), None).unwrap(), text("Fort"));
    // Its own value alone.
    assert_eq!(
        render(select("title", None), Some(0)).unwrap(),
        text("Fort")
    );
}

#[test]
fn a_subtree_in_another_tile_is_nothing() {
    assert_eq!(
        render(select("title", Some("no-such-tile")), None).unwrap(),
        Value::Null
    );
}

fn rendered(flat: bool) -> Value {
    let (core, model) = wrapper();
    let tree = core
        .serialize_tree(
            &model,
            SerializationOptions::render("en"),
            SerializationContext::empty(),
            None,
            None,
            None,
        )
        .unwrap();
    let graph = GraphNodes {
        nodes_by_alias: model.get_nodes_by_alias_internal().unwrap(),
        edges: model.get_edges_internal().unwrap(),
    };
    let options = RenderOptions {
        templates: UrlTemplates {
            node: Some("/node/{alias}".into()),
            ..UrlTemplates::default()
        },
        ..RenderOptions::default()
    };
    if flat {
        Value::String(render_flat_markdown(
            &tree,
            Some("nested"),
            &graph,
            &options,
        ))
    } else {
        render_markdown(&tree, Some("nested"), &options)
    }
}

#[test]
fn markdown_keeps_the_trees_shape() {
    let fragment = |text: &str| json!({"text": text, "clean": text});
    assert_eq!(
        rendered(false),
        json!({
            "location": {"address": [{"full_address": fragment("1 Main St")}]},
            "title": fragment("Fort"),
        })
    );
}

#[test]
fn flat_markdown_lists_each_node_in_graph_order() {
    // `title` before `location`, as the graph's edges (not by alias).
    let expected = [
        "  * <span class='node-type'>Nested</span> &rarr;",
        "    * <span class='node-name'>[Title](/node/title)</span> <span class='node-alias'>[*title*]</span>: <span class='node-value'>Fort</span>",
        "    * <span class='node-name'>[Location](/node/location)</span> <span class='node-alias'>[*location*]</span>:<span class='node-value'>",
        "        * <span class='node-type'>Location</span> &rarr;",
        "          * <span class='node-name'>[Address](/node/address)</span> <span class='node-alias'>[*address*]</span>:<span class='node-value'>",
        "              * <span class='node-type'>Address</span> &rarr;",
        "                * <span class='node-name'>[Full address](/node/full_address)</span> <span class='node-alias'>[*full\\_address*]</span>: <span class='node-value'>1 Main St</span>",
        "            </span>",
        "      </span>",
    ]
    .join("\n");
    assert_eq!(rendered(true), Value::String(expected));
}

/// An extension datatype with `render_leaves`, counting its calls and the
/// values each was given.
struct Counted(std::sync::Mutex<Vec<usize>>);

impl alizarin_core::ExtensionTypeHandler for Counted {
    fn capabilities(&self) -> alizarin_core::HandlerCapabilities {
        alizarin_core::HandlerCapabilities::default()
    }
    fn can_render_leaves(&self) -> bool {
        true
    }
    fn render_leaves(
        &self,
        values: &[&Value],
        _: &str,
        _: Option<&Value>,
    ) -> Result<Vec<Option<Value>>, alizarin_core::ExtensionError> {
        self.0.lock().unwrap().push(values.len());
        Ok(values
            .iter()
            .map(|_| Some(json!({"@kind": "text", "text": "counted"})))
            .collect())
    }
}

/// The fixture with `full_address` as the `counted` extension datatype,
/// rendered from `selector`: the tree and each call's value count.
fn render_counted(selector: Option<TreeSelector>) -> (Value, Vec<usize>) {
    let mut graph: Value = serde_json::from_str(&read("graph.json")).unwrap();
    for node in graph["graph"][0]["nodes"].as_array_mut().unwrap() {
        if node["alias"] == "full_address" {
            node["datatype"] = json!("counted");
        }
    }
    let graph = serde_json::from_value::<GraphWrapper>(graph)
        .unwrap()
        .graph
        .remove(0);
    let resource: StaticResource = serde_json::from_str(&read("resource.json")).unwrap();
    let model = GraphModelAccess::new_eager(Arc::new(graph.clone()), true);
    let mut core = ResourceInstanceWrapperCore::new(graph.graphid.clone());
    core.load_resource(resource, &model, true);

    let handler = Arc::new(Counted(Default::default()));
    let mut registry = alizarin_core::ExtensionTypeRegistry::new();
    registry.register("counted", handler.clone());
    let ctx = SerializationContext {
        extension_registry: Some(&registry),
        ..SerializationContext::empty()
    };
    let tree = core
        .serialize_tree(
            &model,
            SerializationOptions::render("en"),
            ctx,
            None,
            selector.as_ref(),
            None,
        )
        .unwrap();
    let calls = handler.0.lock().unwrap().clone();
    (tree, calls)
}

#[test]
fn an_extension_is_asked_for_its_leaves_once_per_node_before_the_walk() {
    let (tree, calls) = render_counted(None);
    assert_eq!(
        tree["location"]["address"][0]["full_address"],
        text("counted")
    );
    assert_eq!(calls, vec![1]);
    // A subtree that can't reach the node doesn't ask.
    let (tree, calls) = render_counted(select("title", None));
    assert_eq!(tree, text("Fort"));
    assert_eq!(calls, Vec::<usize>::new());
}

fn fragment(text: &str) -> Value {
    json!({"text": text, "clean": text})
}

fn render_as(format: RenderFormat, request: Value) -> Value {
    let (core, model) = wrapper();
    let request = RenderRequest::from_json(request).unwrap();
    render_resource(
        &core,
        &model,
        format,
        &request,
        SerializationContext::empty(),
        None,
    )
    .unwrap()
}

#[test]
fn a_resource_renders_in_each_format_from_one_request() {
    assert_eq!(
        render_as(RenderFormat::Tree, json!({"node": "address"})),
        json!({"full_address": text("1 Main St")})
    );
    let markdown = render_as(RenderFormat::Markdown, Value::Null);
    assert_eq!(markdown["title"], fragment("Fort"));
    // camelCase keys, as JS passes them.
    let flat = render_as(
        RenderFormat::FlatMarkdown,
        json!({"maxDepth": 1, "templates": {"node": "/n/{alias}"}}),
    );
    let flat = flat.as_str().unwrap();
    assert!(flat.contains("[Title](/n/title)"), "{flat}");
    assert!(!flat.contains("full\\_address"), "{flat}");
    // A value: one fragment; a semantic node with none of its own, null.
    assert_eq!(
        render_as(RenderFormat::Value, json!({"node": "title"})),
        fragment("Fort")
    );
    assert_eq!(
        render_as(RenderFormat::Value, json!({"node": "location"})),
        Value::Null
    );
}

#[test]
fn an_unknown_node_is_an_error() {
    let err = render(select("no_such_node", None), None).unwrap_err();
    assert!(err.contains("no_such_node"), "{err}");
}
