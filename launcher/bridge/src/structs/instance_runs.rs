// Each instance by name and whether its game runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstanceRuns {
    pub runs: Vec<(String, bool)>,
    // why the game processes were not read: then only the games this launcher started count
    pub fault: Option<String>,
}
