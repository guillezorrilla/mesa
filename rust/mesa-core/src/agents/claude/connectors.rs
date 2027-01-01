//! Which tools of Claude Code's connectors (MCP servers) only read, from its `mcp_status` answer.

use serde_json::Value;

/// A server's or a tool's name as it is in `mcp__<server>__<tool>`.
pub(crate) fn in_tool(name: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let kept: String = name
        .chars()
        .map(|c| if plain(c) { c } else { '_' })
        .collect();
    if !name.starts_with("claude.ai ") {
        return kept;
    }
    let words: Vec<&str> = kept.split('_').filter(|w| !w.is_empty()).collect();
    words.join("_")
}

/// Whether every connector tool of `status` called `tool` says it only reads; not when there is none.
pub(crate) fn only_reads(status: &Value, tool: &str) -> bool {
    let servers = status["mcpServers"].as_array().into_iter().flatten();
    let mut named = servers
        .flat_map(|server| {
            let of = in_tool(server["name"].as_str().unwrap_or_default());
            let tools = server["tools"].as_array().into_iter().flatten();
            tools.map(move |t| (format!("mcp__{of}__"), t))
        })
        .filter(|(of, t)| {
            let name = in_tool(t["name"].as_str().unwrap_or_default());
            tool.strip_prefix(of.as_str()) == Some(name.as_str())
        })
        .peekable();
    named.peek().is_some() && named.all(|(_, t)| t["annotations"]["readOnly"] == true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_tool_that_says_so_reads() {
        let reads = json!({"name": "search tides", "annotations": {"readOnly": true}});
        let status = json!({"mcpServers": [
            {"name": "claude.ai Tide Tables (beta)", "tools": [
                reads,
                {"name": "post", "annotations": {}},
                {"name": "plain"},
            ]},
            {"name": "cove.a", "tools": [reads]},
            {"name": "cove a", "tools": [{"name": "search tides", "annotations": {}}]},
            {"name": "signed-out"},
        ]});
        let is = |tool: &str| only_reads(&status, tool);
        assert!(is("mcp__claude_ai_Tide_Tables_beta__search_tides"));
        for no in [
            "mcp__claude_ai_Tide_Tables_beta__post",
            "mcp__claude_ai_Tide_Tables_beta__plain",
            // Two servers go by this name, and one of them writes.
            "mcp__cove_a__search_tides",
            "mcp__signed-out__search_tides",
            "Bash",
        ] {
            assert!(!is(no), "{no}");
        }
        assert!(!only_reads(&Value::Null, "mcp__cove_a__search_tides"));
    }
}
