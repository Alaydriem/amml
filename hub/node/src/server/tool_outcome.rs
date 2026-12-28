use amml_hub_protocol::{CallFailure, CallReply, Limits, ToolContent, ToolReply};
use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::{Value, json};

use crate::node::InstanceId;

// Turns the replies of the instances into MCP tool results. A failure is a tool result with `isError`, not a protocol
// error: the caller reads its reason as text.
pub struct ToolOutcome;

impl ToolOutcome {
    // a failed tool result with `reason` as its text
    pub fn error(reason: impl Into<String>) -> CallToolResult {
        CallToolResult::error(vec![ContentBlock::text(reason)])
    }

    // the result of one call
    pub fn single(reply: CallReply) -> CallToolResult {
        let reply = Self::tool_reply(reply);
        let content = reply.content.into_iter().map(Self::block).collect();
        if reply.is_error { CallToolResult::error(content) } else { CallToolResult::success(content) }
    }

    // one text block that holds a JSON array of `{instance, result}`, in the order of `replies`
    pub fn all(replies: Vec<(InstanceId, CallReply)>) -> CallToolResult {
        let results: Vec<Value> = replies
            .into_iter()
            .map(|(instance, reply)| json!({ "instance": instance.as_str(), "result": Self::tool_reply(reply) }))
            .collect();
        CallToolResult::success(vec![ContentBlock::text(Value::Array(results).to_string())])
    }

    // the reply as a tool reply; every other kind of reply is a failed one with a reason
    fn tool_reply(reply: CallReply) -> ToolReply {
        match reply {
            CallReply::Tool(reply) => reply,
            CallReply::Failed(failure) => Self::failed(Self::reason(&failure)),
            CallReply::Route(_) => Self::failed("the instance answered with a route reply to a tool call".to_owned()),
            CallReply::Done => Self::failed("the instance answered with a control reply to a tool call".to_owned()),
        }
    }

    fn failed(reason: String) -> ToolReply {
        ToolReply { content: vec![ToolContent::Text { text: reason }], is_error: true }
    }

    fn block(content: ToolContent) -> ContentBlock {
        match content {
            ToolContent::Text { text } => ContentBlock::text(text),
            ToolContent::Image { data, mime_type } => ContentBlock::image(data, mime_type),
        }
    }

    // the plain-text reason of a failure
    pub fn reason(failure: &CallFailure) -> String {
        match failure {
            CallFailure::NotFound => "no instance offers this tool, or the instance is gone".to_owned(),
            CallFailure::Closed => "the instance stopped during the call".to_owned(),
            CallFailure::Busy => "the instance is busy, try again".to_owned(),
            CallFailure::Timeout => "the call timed out".to_owned(),
            CallFailure::Panicked => "the tool failed inside the instance".to_owned(),
            CallFailure::TooLarge => {
                format!("the reply is larger than {} MiB", Limits::MAX_BODY_BYTES / (1024 * 1024))
            }
            CallFailure::Bad(reason) => reason.clone(),
        }
    }
}
