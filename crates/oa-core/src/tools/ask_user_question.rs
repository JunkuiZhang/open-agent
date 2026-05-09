//! AskUserQuestion 工具 — 模型向用户提问。
//!
//! 当模型遇到歧义时，通过此工具向用户发起带选项的提问。
//! 实际提问流程在引擎层拦截处理（类比审批流程），工具的 call() 只做参数校验。

use async_trait::async_trait;
use serde_json::Value;

use super::trait_def::{Tool, ToolContext, ToolOutput};

pub struct AskUserQuestionTool;

impl AskUserQuestionTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for AskUserQuestionTool {
    fn name(&self) -> &'static str {
        "ask_user_question"
    }

    fn description(&self) -> &'static str {
        "当遇到歧义或需要用户做出选择时，向用户提问。\
        \n\n何时使用:\
        \n- 实现有多种可行方案，需要用户决定\
        \n- 不确定命名风格或文件结构偏好\
        \n- 需要澄清需求细节\
        \n\n参数:\
        \n- question: 要问的完整问题\
        \n- header: 短标签（最多 12 字符）\
        \n- options: 2-4 个选项，每个有 label 和 description\
        \n- multiSelect: 是否允许多选（默认 false）"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "question": {
                    "type": "string",
                    "description": "要问的完整问题"
                },
                "header": {
                    "type": "string",
                    "description": "短标签（最多 12 字符）"
                },
                "options": {
                    "type": "array",
                    "description": "2-4 个选项",
                    "minItems": 2,
                    "maxItems": 4,
                    "items": {
                        "type": "object",
                        "properties": {
                            "label": {
                                "type": "string",
                                "description": "选项显示文本（1-5 字）"
                            },
                            "description": {
                                "type": "string",
                                "description": "选项说明"
                            }
                        },
                        "required": ["label", "description"]
                    }
                },
                "multiSelect": {
                    "type": "boolean",
                    "description": "是否允许多选（默认 false）",
                    "default": false
                }
            },
            "required": ["question", "header", "options"]
        })
    }

    fn is_read_only(&self) -> bool {
        true
    }

    async fn call(&self, _ctx: ToolContext, args: Value) -> ToolOutput {
        // 实际提问流程由引擎层在预审批循环中拦截处理。
        // 如果走到这里（回退），返回 arg 摘要。
        let question = args
            .get("question")
            .and_then(|v| v.as_str())
            .unwrap_or("未知问题");
        ToolOutput::success(format!("[提问] {question}"))
    }
}
