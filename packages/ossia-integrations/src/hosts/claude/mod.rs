mod code;
mod desktop;

use crate::*;

pub(crate) const GROUP: registry::ProfileGroup = registry::ProfileGroup {
    id: "claude",
    profiles: || vec![Box::new(desktop::ClaudeDesktop), Box::new(code::ClaudeCode)],
    client_name: |profile| match profile {
        "desktop" => "Claude Desktop",
        "code" => "Claude Code",
        _ => unreachable!("unknown Claude profile"),
    },
};
