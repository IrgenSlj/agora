//! Session measurements. Only lengths survive a result block. Correlation ids stay
//! within one session and never become output labels.

use super::{BTreeMap, Group, HashMap, Value, text};

/// Input tokens per measured request, including helpers and cached input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Context {
    /// Requests with recorded input.
    pub requests: u64,
    /// Input of the earliest measured request.
    pub first: u64,
    /// Arithmetic mean in whole tokens.
    pub mean: u64,
    /// Largest input.
    pub peak: u64,
}

/// Join partial replies within each agent. Keep request order for records without times.
#[derive(Default)]
pub(super) struct Requests {
    ids: HashMap<(String, String), usize>,
    ordered: Vec<Request>,
}

struct Request {
    at: Option<u64>,
    group: (String, String, bool),
    input: Option<u64>,
    read: Option<u64>,
    write: Option<u64>,
    output: Option<u64>,
}

impl Requests {
    /// Returns true on the first record for a request.
    pub(super) fn record(
        &mut self,
        record: &Value,
        message: &Value,
        helper: bool,
        at: Option<u64>,
    ) -> bool {
        let next = self.ordered.len();
        let id = text(record, "requestId").or_else(|| text(message, "id"));
        let index = id.map_or(next, |id| {
            let agent = text(record, "agentId").unwrap_or("");
            *self.ids.entry((agent.into(), id.into())).or_insert(next)
        });
        if index == next {
            self.ordered.push(Request {
                at,
                group: (
                    text(message, "model").unwrap_or("?").into(),
                    text(record, "effort").unwrap_or("default").into(),
                    helper,
                ),
                input: None,
                read: None,
                write: None,
                output: None,
            });
        }
        let request = &mut self.ordered[index];
        let field = |k: &str| message.get("usage")?.get(k)?.as_u64();
        request.input = request.input.or_else(|| field("input_tokens"));
        request.read = request.read.or_else(|| field("cache_read_input_tokens"));
        request.write = request
            .write
            .or_else(|| field("cache_creation_input_tokens"));
        request.output = request.output.or_else(|| field("output_tokens"));
        index == next
    }

    pub(super) fn finish(self) -> (Vec<Group>, Option<Context>) {
        let mut groups = BTreeMap::new();
        let mut inputs = Inputs::default();
        for r in self.ordered {
            let g = groups
                .entry(r.group)
                .or_insert_with_key(|(model, effort, helper)| Group {
                    model: model.clone(),
                    effort: effort.clone(),
                    helper: *helper,
                    ..Group::default()
                });
            g.requests += 1;
            g.output += r.output.unwrap_or(0);
            if r.input.is_some() || r.read.is_some() || r.write.is_some() {
                let input = r.input.unwrap_or(0);
                let read = r.read.unwrap_or(0);
                let write = r.write.unwrap_or(0);
                g.input += input;
                g.cache_read += read;
                g.cache_write += write;
                inputs.record(r.at, input + read + write);
            }
        }
        (groups.into_values().collect(), inputs.finish())
    }
}

#[derive(Default)]
struct Inputs {
    requests: u64,
    first: Option<(u64, u64)>,
    total: u128,
    peak: u64,
}

impl Inputs {
    fn record(&mut self, at: Option<u64>, tokens: u64) {
        // Helpers may be read before the main file. Keep scan order on ties.
        let at = at.unwrap_or(u64::MAX);
        if self.first.is_none_or(|(earliest, _)| at < earliest) {
            self.first = Some((at, tokens));
        }
        self.requests += 1;
        self.total += u128::from(tokens);
        self.peak = self.peak.max(tokens);
    }

    fn finish(self) -> Option<Context> {
        let (_, first) = self.first?;
        Some(Context {
            requests: self.requests,
            first,
            mean: (self.total / u128::from(self.requests)) as u64,
            peak: self.peak,
        })
    }
}

/// Fixed labels keep record-controlled tool names out of the terminal.
fn kind(name: &str) -> &'static str {
    match name {
        "Read" => "Read",
        "Bash" => "Bash",
        "Edit" | "Write" | "NotebookEdit" => "Edit",
        "Grep" | "Glob" => "Search",
        "Agent" | "Task" => "Agent",
        "Skill" => "Skill",
        _ if name.starts_with("mcp:") => "External",
        _ => "Other",
    }
}

#[derive(Default)]
pub(super) struct ToolOutput {
    // A result and its call can arrive in either order. Helpers have their own ids.
    agents: HashMap<String, HashMap<String, Call>>,
    unmatched: u64,
}

#[derive(Default)]
struct Call {
    kind: Option<&'static str>,
    bytes: u64,
}

impl ToolOutput {
    fn call(&mut self, agent: &str, id: &str) -> &mut Call {
        self.agents
            .entry(agent.into())
            .or_default()
            .entry(id.into())
            .or_default()
    }

    pub(super) fn register(&mut self, agent: &str, block: &Value, name: &str) {
        if let Some(id) = text(block, "id").filter(|s| !s.is_empty()) {
            self.call(agent, id).kind = Some(kind(name));
        }
    }

    pub(super) fn results(&mut self, agent: &str, blocks: &[Value]) {
        for block in blocks
            .iter()
            .filter(|b| text(b, "type") == Some("tool_result"))
        {
            let bytes = match block.get("content") {
                Some(Value::String(s)) => s.len(),
                Some(Value::Array(parts)) => parts
                    .iter()
                    .filter(|p| text(p, "type") == Some("text"))
                    .filter_map(|p| text(p, "text"))
                    .map(str::len)
                    .sum(),
                _ => continue,
            } as u64;
            if let Some(id) = text(block, "tool_use_id").filter(|s| !s.is_empty()) {
                self.call(agent, id).bytes += bytes;
            } else {
                self.unmatched += bytes;
            }
        }
    }

    pub(super) fn finish(self) -> BTreeMap<String, u64> {
        let mut totals = BTreeMap::new();
        if self.unmatched > 0 {
            totals.insert("Unmatched".into(), self.unmatched);
        }
        for calls in self.agents.into_values() {
            for call in calls.into_values().filter(|c| c.bytes > 0) {
                *totals
                    .entry(call.kind.unwrap_or("Unmatched").into())
                    .or_default() += call.bytes;
            }
        }
        totals
    }
}
