#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub enum MessageType {
    #[default]
    Message,
    Prompt,
    CommandResult,
    Warning,
    Error,
    ToolCall,
    ToolResult,
}

#[derive(Debug, Default)]
pub struct Message {
    pub content: String,
    pub message_type: MessageType,
}
