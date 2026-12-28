use super::LaunchRequest;

// Reads `--launch <name>` and `--launch-default` from the launcher's command line.
pub struct LaunchArgs;

impl LaunchArgs {
    const NAMED: &'static str = "--launch";
    const DEFAULT: &'static str = "--launch-default";

    // The first launch flag counts. A `--launch` with no name after it asks for nothing.
    pub fn parse(args: &[String]) -> Option<LaunchRequest> {
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            match arg.as_str() {
                Self::DEFAULT => return Some(LaunchRequest::Default),
                Self::NAMED => {
                    let name = rest.next().filter(|name| !name.is_empty() && !name.starts_with("--"))?;
                    return Some(LaunchRequest::Named(name.clone()));
                }
                _ => {}
            }
        }
        None
    }
}
