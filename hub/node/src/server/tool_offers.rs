use amml_hub_protocol::ToolSpec;

use super::ToolOffer;
use crate::members::MemberRegistry;

// The tools of every instance at one moment. A catalog tool named like a core tool of the hub is left out.
#[derive(Debug, Clone, Default)]
pub struct ToolOffers {
    offers: Vec<ToolOffer>,
    // the tools the hub cannot offer, each name once, with the reason
    refused: Vec<(String, String)>,
}

impl ToolOffers {
    // the tool the hub itself offers; no catalog tool replaces it
    pub const LIST_INSTANCES: &'static str = "list_instances";
    // the tool that runs another tool by name; no catalog tool replaces it
    pub const CALL_TOOL: &'static str = "call_tool";

    pub fn from_registry(registry: &MemberRegistry) -> Self {
        let mut offers = Vec::new();
        let mut refused: Vec<(String, String)> = Vec::new();
        for member in registry.list() {
            for module in &member.catalog.mods {
                for spec in
                    module.tools.iter().filter(|spec| spec.name != Self::LIST_INSTANCES && spec.name != Self::CALL_TOOL)
                {
                    if let Some(reason) = Self::schema_refusal(spec) {
                        if !refused.iter().any(|(name, _)| name == &spec.name) {
                            refused.push((spec.name.clone(), reason));
                        }
                        continue;
                    }
                    offers.push(ToolOffer {
                        instance: member.id.clone(),
                        module: module.module.clone(),
                        spec: spec.clone(),
                    });
                }
            }
        }
        refused.sort();
        Self { offers, refused }
    }

    // why the hub cannot add its `instance` argument to the schema of `spec`; None when it can
    fn schema_refusal(spec: &ToolSpec) -> Option<String> {
        let properties = spec.input_schema.get("properties")?;
        match properties.as_object() {
            None => Some(format!("the input schema of \"{}\" has \"properties\" that is not an object", spec.name)),
            Some(properties) if properties.contains_key("instance") => Some(format!(
                "the input schema of \"{}\" has an \"instance\" property, which the hub adds to every tool",
                spec.name
            )),
            Some(_) => None,
        }
    }

    // the tools left out of the list, each as `(name, reason)`, sorted by name
    pub fn refused(&self) -> &[(String, String)] {
        &self.refused
    }

    // the reason the tool `name` is left out of the list, when it is
    pub fn refusal(&self, name: &str) -> Option<&str> {
        self.refused.iter().find(|(refused, _)| refused == name).map(|(_, reason)| reason.as_str())
    }

    // the sorted names of all tools, each once
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.offers.iter().map(|offer| offer.spec.name.clone()).collect();
        names.sort();
        names.dedup();
        names
    }

    // one spec per tool name, sorted by name; the first instance by id decides when specs differ
    pub fn specs(&self) -> Vec<&ToolSpec> {
        let mut specs: Vec<&ToolSpec> = Vec::new();
        for offer in &self.offers {
            if !specs.iter().any(|spec| spec.name == offer.spec.name) {
                specs.push(&offer.spec);
            }
        }
        specs.sort_by(|left, right| left.name.cmp(&right.name));
        specs
    }

    // the offers of the tool `name`, one per instance that has it
    pub fn for_tool(&self, name: &str) -> Vec<ToolOffer> {
        self.offers.iter().filter(|offer| offer.spec.name == name).cloned().collect()
    }
}
