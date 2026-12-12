//! AI investigation (ADR-005) against a faked OpenAI-compatible provider: tools always go with the request,
//! citations are checked against the stored text and results are hypotheses published as not reviewed (ADR-009).

use std::path::PathBuf;

use app::actions::ingest::collect_fixture;
use app::actions::investigate::{InvestigateOptions, investigate};
use app::services::ai_gateway::AiGateway;
use laravel::db;
use laravel::http::client;
use laravel::testing::prelude::*;
use lexbrasil_analysis::investigation::Verdict;
use serde_json::{Value, json};

#[derive(db::FromRow)]
struct Current {
    id: String,
    text: String,
    seed: String,
}

#[derive(db::FromRow)]
struct Finding {
    logical_status: String,
    publication: String,
    scenario: String,
}

fn tool_call(name: &str, arguments: Value) -> Value {
    json!({
        "choices": [{ "finish_reason": "tool_calls", "message": { "role": "assistant", "content": null,
            "tool_calls": [{ "id": "call_1", "type": "function",
                "function": { "name": name, "arguments": arguments.to_string() } }] } }],
        "usage": { "prompt_tokens": 100, "completion_tokens": 10 },
    })
}

fn answer(content: Value) -> Value {
    json!({
        "choices": [{ "finish_reason": "stop", "message": { "role": "assistant",
            "content": format!("Resultado:\n```json\n{content}\n```") } }],
        "usage": { "prompt_tokens": 200, "completion_tokens": 50 },
    })
}

fn opening(text: &str) -> String {
    text.chars().take(40).collect()
}

#[laravel::test]
async fn investigation_keeps_checked_citations_as_unreviewed_candidates(app: Application) -> laravel::Result<()> {
    collect_fixture(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/synthetic")).await?;
    let rows = db::query!(
        "SELECT pv.id, pv.text, n.canonical_key || '#' || p.path AS seed
         FROM current_items ci
         JOIN provision_versions pv ON pv.id = ci.provision_version_id
         JOIN provisions p ON p.id = pv.provision_id
         JOIN norms n ON n.id = p.norm_id
         ORDER BY length(pv.text) DESC, pv.id LIMIT 2"
    )
    .select_as::<Current>()
    .await?;
    let (a, b) = (&rows[0], &rows[1]);

    let real = json!({ "type": "direct", "summary": "Hipótese conferível", "reasoning": "r",
        "citations": [{ "id": a.id, "excerpt": opening(&a.text) }, { "id": b.id, "excerpt": opening(&b.text) }] });
    let invented = json!({ "type": "numeric", "summary": "Hipótese com citação inventada", "reasoning": "r",
        "citations": [{ "id": a.id, "excerpt": "o prazo será de noventa dias corridos" },
                      { "id": b.id, "excerpt": opening(&b.text) }] });
    let http = client::fake()
        .with(
            "*/chat/completions",
            client::sequence()
                .push(tool_call("read_provision", json!({ "id": b.id })))
                .push(answer(json!({ "hypotheses": [real, invented] })))
                .push(answer(json!({ "verdict": "refuted", "summary": "Há exceção.", "objections": [
                    { "kind": "exception", "argument": "a", "citations": [{ "id": b.id, "excerpt": opening(&b.text) }] },
                    { "kind": "other", "argument": "b", "citations": [{ "id": "pv_inexistente", "excerpt": "x y z" }] },
                ] }))),
        )
        .prevent_stray_requests();

    let gateway = app.resolve::<AiGateway>().await;
    let options = InvestigateOptions {
        seeds: vec![a.seed.clone()],
        sample: 0,
        candidates: 3,
    };
    let report = investigate(&gateway, &options, |_| {}).await?;

    // Every request carries LexBrasil's tools: without them the local gateway would run its own (disk, shell).
    http.assert_sent_count(3);
    http.assert_sent(|request| request.data()["tools"].as_array().is_some_and(|tools| tools.len() == 3));
    http.assert_not_sent(|request| request.data()["tools"].as_array().is_none_or(Vec::is_empty));
    // The tool result went back to the model in the second request.
    http.assert_sent(|request| {
        request.data()["messages"].as_array().is_some_and(|messages| {
            messages
                .iter()
                .any(|m| m["role"] == "tool" && m["content"].as_str().is_some_and(|c| c.contains(&b.id)))
        })
    });

    assert_eq!(report.rejected.len(), 1, "{:?}", report.rejected);
    assert!(report.rejected[0].contains("trecho não encontrado"));
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].1, Some(Verdict::Refuted));
    assert_eq!(report.calls, 3);

    let findings = db::query!("SELECT logical_status, publication, scenario FROM findings")
        .select_as::<Finding>()
        .await?;
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].logical_status, "candidate");
    assert_eq!(findings[0].publication, "public_conditional");
    let scenario: Value = serde_json::from_str(&findings[0].scenario)?;
    let citation = &scenario["citations"][0];
    assert_eq!(citation["start_offset"], 0);
    assert_eq!(citation["end_offset"], opening(&a.text).trim_end().chars().count());
    assert_eq!(
        scenario["challenge"]["objections"][0]["citations"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    assert!(scenario["challenge"]["objections"][1]["citation_error"].is_string());

    let evidence = db::query!("SELECT COUNT(*) FROM evidence WHERE kind IN ('ai_investigator', 'ai_challenger')")
        .scalar::<i64>()
        .await?;
    assert_eq!(evidence, Some(2));

    // The same question is not paid for twice.
    let again = investigate(&gateway, &options, |_| {}).await?;
    assert_eq!(again.cached.len(), 1);
    http.assert_sent_count(3);

    Ok(())
}
