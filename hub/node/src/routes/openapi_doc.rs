use amml_hub_protocol::{NodeCatalog, RouteMethod, RouteSpec};
use serde_json::{Map, Value, json};

use super::{ModRoutes, OperationIds, SchemaSet};
use crate::node::InstanceId;

// The OpenAPI 3.1 document of the routes that the instances offer.
pub struct OpenApiDoc;

impl OpenApiDoc {
    // one path per route, tagged with its module. Each operation takes the `AMML-Instance` header and has a `default`
    // reply of `application/problem+json`. A route that two instances offer is listed once.
    pub fn build(catalogs: &[(InstanceId, NodeCatalog)]) -> Value {
        let mut paths: Map<String, Value> = Map::new();
        let mut tags: Vec<String> = Vec::new();
        let mut schemas = SchemaSet::new(Map::from_iter([("Problem".to_owned(), Self::problem_schema())]));
        let mut ids = OperationIds::new();
        for (_, catalog) in catalogs {
            for module in &catalog.mods {
                if !module.routes.is_empty() && !tags.contains(&module.module) {
                    tags.push(module.module.clone());
                }
                for route in &module.routes {
                    let key = format!("{}/{}{}", ModRoutes::PREFIX, module.module, route.path);
                    let method = Self::method_key(route.method);
                    let entry = paths.entry(key).or_insert_with(|| Value::Object(Map::new()));
                    if let Some(operations) = entry.as_object_mut()
                        && !operations.contains_key(method)
                    {
                        let offering = Self::offering(catalogs, &module.module, route);
                        let operation = Self::operation(&module.module, route, &offering, &mut schemas, &mut ids);
                        operations.insert(method.to_owned(), operation);
                    }
                }
            }
        }
        json!({
            "openapi": "3.1.0",
            "info": {
                "title": "AMML Hub API",
                "version": env!("CARGO_PKG_VERSION"),
                "description": "Routes of the mods in the Minecraft instances on this machine."
            },
            "tags": tags.iter().map(|tag| json!({"name": tag})).collect::<Vec<_>>(),
            "paths": Value::Object(paths),
            "components": { "schemas": Value::Object(schemas.into_schemas()) }
        })
    }

    fn method_key(method: RouteMethod) -> &'static str {
        match method {
            RouteMethod::Get => "get",
            RouteMethod::Post => "post",
            RouteMethod::Put => "put",
            RouteMethod::Patch => "patch",
            RouteMethod::Delete => "delete",
        }
    }

    // the instances that offer `route` of `module`
    fn offering(catalogs: &[(InstanceId, NodeCatalog)], module: &str, route: &RouteSpec) -> Vec<String> {
        catalogs
            .iter()
            .filter(|(_, catalog)| {
                catalog.mods.iter().any(|candidate| {
                    candidate.module == module
                        && candidate.routes.iter().any(|other| other.method == route.method && other.path == route.path)
                })
            })
            .map(|(id, _)| id.as_str().to_owned())
            .collect()
    }

    fn operation(
        module: &str,
        route: &RouteSpec,
        instances: &[String],
        schemas: &mut SchemaSet,
        ids: &mut OperationIds,
    ) -> Value {
        let mut parameters = vec![json!({
            "name": ModRoutes::INSTANCE_HEADER,
            "in": "header",
            "required": false,
            "description": "The instance that gets the call. Needed when more than one instance offers the route.",
            "schema": { "type": "string", "enum": instances }
        })];
        for segment in route.path.split('/') {
            if let Some(name) = segment.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) {
                parameters.push(json!({
                    "name": name, "in": "path", "required": true, "schema": { "type": "string" }
                }));
            }
        }
        let success = match &route.response_schema {
            Some(schema) => json!({
                "description": "The reply of the mod.",
                "content": { "application/json": { "schema": schemas.add(module, schema) } }
            }),
            None => json!({ "description": "The reply of the mod." }),
        };
        let mut operation = json!({
            "operationId": ids.claim(&route.operation_id),
            "summary": route.summary,
            "tags": [module],
            "parameters": parameters,
            "responses": {
                "200": success,
                "default": {
                    "description": "An error as RFC 9457 problem details.",
                    "content": { "application/problem+json": {
                        "schema": { "$ref": "#/components/schemas/Problem" }
                    } }
                }
            }
        });
        if let (Some(schema), Some(map)) = (&route.request_schema, operation.as_object_mut()) {
            let schema = schemas.add(module, schema);
            map.insert("requestBody".to_owned(), json!({ "content": { "application/json": { "schema": schema } } }));
        }
        operation
    }

    fn problem_schema() -> Value {
        json!({
            "type": "object",
            "required": ["type", "title", "status", "detail"],
            "properties": {
                "type": { "type": "string" },
                "title": { "type": "string" },
                "status": { "type": "integer" },
                "detail": { "type": "string" }
            }
        })
    }
}
