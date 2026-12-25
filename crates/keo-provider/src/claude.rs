//! Anthropic Claude through the official SDK.
use crate::*;
use anthropic::types::beta::messages::*;
use anthropic::{CallError, Client};

const NAME: &str = "Anthropic";
fn client(key: &str) -> Result<Client> {
    // Explicit key and address: nothing is picked up from the environment.
    Client::builder().api_key(key).base_url(base("https://api.anthropic.com")).timeout(Duration::from_secs(600)).max_retries(2).build().map_err(|e| KeoError::Provider(format!("{NAME}: {}", e.to_string().replace(key, "[key]"))))
}
fn fail(e: CallError, key: &str) -> KeoError {
    match e {
        CallError::Api(e) => { let body = e.to_string(); status_error(NAME, e.status().as_u16(), &body, key) }
        CallError::Timeout(_) => KeoError::Provider(format!("{NAME} took too long to answer. Nothing was changed.")),
        CallError::Connection(_) => offline(NAME),
        e => KeoError::Provider(format!("{NAME}: {}", e.to_string().replace(key, "[key]").chars().take(300).collect::<String>())),
    }
}
struct Claude { c: Client, key: String, p: MessageCreateParams, pending: Vec<BetaToolUseBlock> }
pub fn chat(key: &str, model: &str, effort: &str, system: &str, tools: Vec<Tool>) -> Result<Box<dyn Chat>> {
    let mut p = MessageCreateParams::new(model, Vec::<BetaMessageParam>::new(), 16000).system(system).cache_control(BetaCacheControlEphemeral::new());
    let new = ["claude-opus-5", "claude-sonnet-5", "claude-fable-5", "claude-haiku-5"].iter().any(|m| model.starts_with(m));
    if new { p = p.output_config(BetaOutputConfig::new().effort(match effort { "low" => BetaEffortLevel::Low, "high" => BetaEffortLevel::High, "max" => BetaEffortLevel::Max, _ => BetaEffortLevel::Medium })); }
    // If a safety check declines a request, let Anthropic answer with its recommended other model.
    if ["claude-fable-5-1", "claude-fable-5-2", "claude-opus-5", "claude-opus-5-5", "claude-opus-5-6", "claude-sonnet-5-5", "claude-sonnet-5-6"].contains(&model) { p = p.add_beta("server-side-fallback-2026-07-01").fallbacks(BetaFallbacksParam::Default); }
    for t in tools { p = p.add_tool(BetaTool::new(t.name, BetaToolInputSchema::try_from(t.schema).map_err(|e| KeoError::Provider(format!("Tool schema: {e}")))?).description(t.description)); }
    Ok(Box::new(Claude { c: client(key)?, key: key.into(), p, pending: vec![] }))
}
fn picture(b: Vec<u8>) -> BetaImageBlockParam { BetaImageBlockParam::from_bytes(b, BetaBase64ImageSourceMediaType::Jpeg) }
impl Chat for Claude {
    fn ask(&mut self, text: &str, images: Vec<Vec<u8>>) {
        let mut v: Vec<BetaContentBlockParam> = images.into_iter().map(|i| picture(i).into()).collect();
        v.push(BetaContentBlockParam::text(text));
        self.p = self.p.clone().add_message(BetaMessageParam::user(v));
    }
    fn answer(&mut self, results: Vec<Answer>) {
        let calls = std::mem::take(&mut self.pending);
        let v: Vec<BetaContentBlockParam> = results.into_iter().filter_map(|r| {
            let c = calls.iter().find(|c| c.id == r.id)?;
            let mut items: Vec<BetaToolResultBlockParamContentItem> = vec![r.text.into()];
            items.extend(r.images.into_iter().map(|i| picture(i).into()));
            Some(if r.error { c.error_result(items) } else { c.result(items) }.into())
        }).collect();
        self.p = self.p.clone().add_message(BetaMessageParam::user(v));
    }
    fn next(&mut self, cancel: &Arc<AtomicBool>) -> Result<Reply> {
        let mut m = block(Some(cancel), async { self.c.beta().messages().create(&self.p).await.map_err(|e| fail(e, &self.key)) })?;
        let u = &m.usage;
        let n = |v: Option<i64>| v.unwrap_or(0).max(0) as u64;
        let usage = Usage { input: u.input_tokens.max(0) as u64, output: u.output_tokens.max(0) as u64, cache_read: n(u.cache_read_input_tokens), cache_write: n(u.cache_creation_input_tokens) };
        // Work begun by a model that then declined belongs to nobody; keep only the marker and what follows.
        if let Some(i) = m.content.iter().rposition(|b| b.kind() == "fallback") { let mut n = 0; m.content.retain(|b| { n += 1; n > i || !matches!(b, BetaContentBlock::Thinking(_) | BetaContentBlock::RedactedThinking(_) | BetaContentBlock::ToolUse(_)) }); }
        m.content.retain(|b| !matches!(b, BetaContentBlock::Text(t) if t.text.is_empty()));
        let stop = match &m.stop_reason { Some(BetaStopReason::ToolUse) => Stop::Tools, Some(BetaStopReason::Refusal) => Stop::Refused("The model declined this request.".into()), Some(BetaStopReason::MaxTokens | BetaStopReason::ModelContextWindowExceeded) => Stop::Length, _ => Stop::Done };
        let calls: Vec<Call> = if stop == Stop::Tools { m.tool_uses().map(|c| Call { id: c.id.clone(), name: c.name.clone(), input: c.parse_input::<Value>().map_err(|e| e.to_string()) }).collect() } else { vec![] };
        let r = Reply { text: m.text(), calls, stop: stop.clone(), usage, model: m.model.to_string() };
        if stop == Stop::Tools { self.pending = m.tool_uses().cloned().collect(); }
        if matches!(stop, Stop::Tools | Stop::Done) && !m.content.is_empty() { self.p = self.p.clone().add_message(m); }
        Ok(r)
    }
}
pub fn models(key: &str) -> Result<Vec<Model>> {
    let c = client(key)?;
    let page = block(None, async { c.models().list(anthropic::types::models::ModelListParams::new().limit(100)).await.map_err(|e| fail(e, key)) })?;
    Ok(page.data.iter().map(|m| { let p = price(&m.id); Model { id: m.id.clone(), name: m.display_name.clone(), input: p.map(|p| p.0), output: p.map(|p| p.1) } }).collect())
}
