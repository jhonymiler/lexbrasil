//! OpenAI-compatible chat client with a tool loop (ADR-005). Swapping provider is configuration only.
//! Every request carries LexBrasil's own read-only tools: the local Claude Code gateway runs its native tools
//! (disk, shell) when a request has none, so a call without tools is never sent.

use laravel::config::Section;
use laravel::container::singleton;
use laravel::http::client::{self, Error};
use serde::Serialize;
use serde_json::{Value, json};

use crate::config::ai::Ai;

#[derive(Clone)]
pub struct AiGateway {
    pub config: Ai,
}

#[singleton]
async fn ai_gateway(config: Section<Ai>) -> laravel::Result<AiGateway> {
    Ok(AiGateway {
        config: Ai::clone(&config),
    })
}

/// Runs the tools the agent calls. Arguments come from the model: untrusted input.
pub trait ToolExecutor: Sync {
    fn call(&self, name: &str, arguments: &Value) -> impl Future<Output = String> + Send;
}

pub struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    pub parameters: Value,
}

/// One agent conversation: final reply, full message transcript and usage as reported by the provider.
#[derive(Debug, Default, Serialize)]
pub struct AgentRun {
    pub reply: String,
    pub transcript: Vec<Value>,
    pub calls: u32,
    pub tool_calls: u32,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
}

const LIMIT_REACHED: &str = "Limite de consultas atingido. Responda agora somente com o JSON final.";

impl AiGateway {
    /// Runs the agent until it answers without tool calls.
    pub async fn run(
        &self,
        system: &str,
        user: &str,
        tools: &[Tool],
        executor: &impl ToolExecutor,
    ) -> laravel::Result<AgentRun> {
        assert!(
            !tools.is_empty(),
            "a request without tools would run the gateway's native tools"
        );
        let specs: Vec<Value> = tools
            .iter()
            .map(|tool| {
                json!({ "type": "function", "function": {
                    "name": tool.name, "description": tool.description, "parameters": tool.parameters,
                }})
            })
            .collect();
        let mut run = AgentRun {
            transcript: vec![
                json!({ "role": "system", "content": system }),
                json!({ "role": "user", "content": user }),
            ],
            ..AgentRun::default()
        };

        loop {
            if run.calls > self.config.max_turns {
                return Err(laravel::Error::msg(format!(
                    "o agente excedeu {} chamadas sem responder",
                    self.config.max_turns
                )));
            }
            let response = self.complete(&run.transcript, &specs).await?;
            run.calls += 1;
            run.prompt_tokens += response["usage"]["prompt_tokens"].as_u64().unwrap_or(0);
            run.completion_tokens += response["usage"]["completion_tokens"].as_u64().unwrap_or(0);

            let message = response["choices"][0]["message"].clone();
            if !message.is_object() {
                return Err(laravel::Error::msg("resposta do provedor sem choices[0].message"));
            }
            run.transcript.push(message.clone());

            let calls = message["tool_calls"].as_array().cloned().unwrap_or_default();
            if calls.is_empty() {
                run.reply = message["content"].as_str().unwrap_or_default().to_owned();
                return Ok(run);
            }

            let exhausted = run.calls >= self.config.max_turns;
            for call in calls {
                let name = call["function"]["name"].as_str().unwrap_or_default();
                let arguments = call["function"]["arguments"]
                    .as_str()
                    .and_then(|text| serde_json::from_str(text).ok())
                    .unwrap_or(Value::Null);
                let content = if exhausted {
                    LIMIT_REACHED.to_owned()
                } else {
                    run.tool_calls += 1;
                    executor.call(name, &arguments).await
                };
                run.transcript
                    .push(json!({ "role": "tool", "tool_call_id": call["id"], "content": content }));
            }
        }
    }

    async fn complete(&self, messages: &[Value], tools: &[Value]) -> laravel::Result<Value> {
        let url = format!("{}/chat/completions", self.config.base_url.trim_end_matches('/'));
        let mut request = client::post(url)
            .timeout(self.config.timeout)
            .accept_json()
            .json(json!({ "model": self.config.model, "messages": messages, "tools": tools, "temperature": 0 }));
        if !self.config.api_key.is_empty() {
            request = request.token(&self.config.api_key);
        }

        match request.await {
            Ok(response) => Ok(response.json()?),
            Err(Error::Status(response)) => {
                let body: String = response.text().chars().take(500).collect();
                Err(laravel::Error::msg(format!(
                    "provedor de IA respondeu {}: {body}",
                    response.status()
                )))
            }
            Err(error) => Err(laravel::Error::msg(format!("provedor de IA indisponível: {error}"))),
        }
    }
}
