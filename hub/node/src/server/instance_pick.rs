use amml_hub_protocol::CallFailure;

use crate::node::InstanceId;

// Chooses the instances a call goes to.
pub struct InstancePick;

impl InstancePick {
    // the `instance` argument that means every instance
    pub const ALL: &'static str = "*";

    // `candidates` are the instances that offer the tool, `instance` is the argument of the caller. No argument: the
    // only candidate, or a failure that lists the candidates. `"*"`: every candidate when `allow_all`, else a failure.
    // A named instance must be one of the candidates.
    pub fn resolve(
        instance: Option<&str>,
        candidates: &[InstanceId],
        allow_all: bool,
    ) -> Result<Vec<InstanceId>, CallFailure> {
        match instance {
            Some(Self::ALL) if !allow_all => Err(CallFailure::Bad("\"*\" is only for tools".to_owned())),
            Some(Self::ALL) if candidates.is_empty() => Err(CallFailure::NotFound),
            Some(Self::ALL) => Ok(candidates.to_vec()),
            Some(name) => match candidates.iter().find(|candidate| candidate.as_str() == name) {
                Some(found) => Ok(vec![found.clone()]),
                None => Err(CallFailure::Bad(format!(
                    "instance \"{name}\" does not offer this tool; instances that do: {}",
                    Self::list(candidates)
                ))),
            },
            None => match candidates {
                [] => Err(CallFailure::NotFound),
                [only] => Ok(vec![only.clone()]),
                several => Err(CallFailure::Bad(format!(
                    "several instances offer this tool, name one with \"instance\" (or \"*\" for all): {}",
                    Self::list(several)
                ))),
            },
        }
    }

    fn list(candidates: &[InstanceId]) -> String {
        candidates.iter().map(InstanceId::as_str).collect::<Vec<_>>().join(", ")
    }
}
