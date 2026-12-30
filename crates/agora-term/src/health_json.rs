//! The `agora health --json` answer.

use crate::health::{Ci, HealthPage};
use agora_model::agora_json::{self, Object, Value};
use agora_work::health::Place;
use agora_work::measured::Measured;
use agora_work::runs::{Last, Said};

fn place_json(p: &Place) -> Value {
    Value::Object(
        Object::new()
            .with("path", &p.path)
            .with("line", u64::from(p.line))
            .with("what", &p.what),
    )
}

/// The runs, null with no address on GitHub, or an object with the `error` that hid them.
fn ci_json(ci: &Ci) -> Value {
    let run = |last: &Last| {
        let (said, red) = match last.said {
            Said::Green => ("green", 0),
            Said::Red(n) => ("red", n),
            Said::Cancelled => ("cancelled", 0),
            Said::NoMachine => ("no machine", 0),
        };
        let run = Object::new()
            .with("workflow", &last.workflow)
            .with("event", &last.event)
            .with("run", last.id)
            .with("at", agora_model::rfc3339(last.at))
            .with("said", said)
            .with("red_in_a_row", red)
            .with("last_green", last.green.map(agora_model::rfc3339));
        Value::Object(run)
    };
    match ci {
        Ok(None) => Value::Null,
        Ok(Some(last)) => last.iter().map(run).collect::<Vec<_>>().into(),
        Err(e) => Value::Object(Object::new().with("error", e)),
    }
}

/// The last measurement, null when there is none, or an object with the `error` that hid it.
fn measured_json(last: &Result<Option<Measured>, String>) -> Value {
    let last = match last {
        Ok(None) => return Value::Null,
        Err(e) => return Value::Object(Object::new().with("error", e)),
        Ok(Some(last)) => last,
    };
    let slow = last.slowest.iter().map(|(ms, name)| {
        let test = Object::new().with("ms", *ms).with("name", name);
        Value::Object(test)
    });
    let rebuild = last.rebuild.as_ref();
    let out = Object::new()
        .with("path", &last.path)
        .with("at", agora_model::rfc3339(last.at))
        .with("commit", &last.commit)
        .with("load_percent", last.load_percent)
        .with("clean_build_ms", last.clean_build_ms)
        .with("clean_target_mb", last.clean_target_mb)
        .with("rebuild_ms", rebuild.map(|(ms, _)| *ms))
        .with("edited", rebuild.map(|(_, file)| file.clone()))
        .with("tests_ms", last.tests_ms)
        .with("failed", last.failed)
        .with("slowest", slow.collect::<Vec<_>>());
    Value::Object(out)
}

/// The pages as JSON with a final newline.
pub fn render_health_json(all: &[HealthPage]) -> String {
    let repo = |page: &HealthPage| {
        let health = &page.health;
        let lines = health.lines.iter().map(|line| {
            let places: Vec<Value> = line.places.iter().map(place_json).collect();
            Value::Object(Object::new().with("rule", line.rule).with("places", places))
        });
        let tests = Object::new()
            .with("beside", health.tests.beside)
            .with("own_file", health.tests.own_file)
            .with("folder", health.tests.folder);
        let code = Object::new()
            .with("lines", health.size.lines)
            .with("in_long", health.size.in_long);
        Value::Object(
            Object::new()
                .with("name", &page.repo)
                .with("tests", Value::Object(tests))
                .with("code", Value::Object(code))
                .with("rules", lines.collect::<Vec<_>>())
                .with("ci", ci_json(&page.ci))
                .with("measured", measured_json(&page.measured)),
        )
    };
    let repos: Vec<Value> = all.iter().map(repo).collect();
    let value = Value::Object(Object::new().with("v", 1u8).with("repos", repos));
    agora_json::to_string_pretty(&value) + "\n"
}
