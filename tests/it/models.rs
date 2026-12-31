use cgs::Code;
use cgs::cal::convention::agent::ApprovalId;
use cgs::door::FileDoor;
use cgs::kit;
use cgs::models::{
    FileCai, ModelProfile, ProfileLimits, ProfileRule, Profiles, Wait, common_rules,
};
use cgs::noun::{By, Digest, Input, Order, OrderId, Zone};
use cgs::store::{OrderState, Store, VersionQuery};
use cgss::brief::{KIND_STORY, StoryBrief};
use cgss::generator::Story;
use cgss::plan;
use cgss::prompt::{self, PromptProfile};
use cgss::style::ResolvedDescription;
use serde_json::{Map, Value, json};

use crate::common::{
    Book, StaticDoor, World, assert_caic_valid, bundle_from_entries, make_order, read_outputs,
    write_bundle_file, yes, yes_for_model,
};

fn cai_order(
    work: Option<&str>,
    seed: Option<u64>,
    model: Option<&str>,
    tier: Option<&str>,
) -> Order {
    let id = OrderId::mint().unwrap();
    serde_json::from_value(json!({
        "contract": 1,
        "order": id,
        "kind": KIND_STORY,
        "work": work,
        "zone": Zone::Private,
        "tier": tier,
        "model": model,
        "brief": {
            "title": "The cracked hearth stone",
            "premise": "A baker hides a cracked stone until market eve forces an open rebuild.",
            "seed": seed,
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2026-12-28T20:30:00.000Z[Europe/Zurich]"
    }))
    .unwrap()
}

fn valid_story_bytes() -> Vec<u8> {
    serde_json::to_vec(&json!({
        "title": "The cracked hearth stone",
        "premise": "A baker hides a cracked stone until market eve forces an open rebuild.",
        "characters": ["Mara", "Tomas"],
        "conflict": "Pride against a cracked hearth",
        "stakes": "Market standing",
        "change": "Mara rebuilds in the open",
        "grounding": "invented",
        "beats": [
            {
                "id": "crack",
                "title": "Scorched undersides",
                "turn": "inciting",
                "picture": "Charred loaf bottoms scraped onto an iron tray.",
                "prose": "Mara scrapes six charred loaves behind half-shut shutters before Tomas looks up."
            },
            {
                "id": "collapse",
                "title": "Open shutters",
                "turn": "climax",
                "picture": "Hearth stone splits; Mara unbolts the shutters and calls Tomas in.",
                "prose": "When the stone cracks across the middle, Mara unbolts the shutters and calls Tomas in."
            }
        ]
    }))
    .unwrap()
}

fn write_cai_result(
    exchange: &std::path::Path,
    key: &str,
    result_val: &Value,
    file_name: Option<(&str, &[u8])>,
) {
    assert_caic_valid("result", result_val);
    let out = exchange.join(key).join("out");
    std::fs::create_dir_all(&out).unwrap();
    if let Some((name, bytes)) = file_name {
        std::fs::write(out.join(name), bytes).unwrap();
    }
    std::fs::write(out.join("result.json"), result_val.to_string()).unwrap();
}

#[test]
fn cai_request_schema_and_all_seven_answer_cases_work_without_retrying_billed_errors() {
    let world = World::new("cai-all-cases");
    let door = StaticDoor(bundle_from_entries(Map::new()));

    // 1. Seed a context note creation so we can test inputs + roles in ModelRequest.
    let note_ord = make_order(
        KIND_STORY,
        json!({
            "title": "Source note",
            "premise": "Reference seed.",
            "written": {
                "title": "Source note",
                "premise": "Reference seed.",
                "beats": [
                    { "id": "b1", "title": "One", "turn": "setup", "picture": "Ledger", "prose": "Notes." },
                    { "id": "b2", "title": "Two", "turn": "resolution", "picture": "Stamp", "prose": "Done." }
                ]
            },
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }),
    );
    let ex_seed = world.dir.join("ex-seed");
    let cai_seed = FileCai::new(&ex_seed, Wait::NowAnyTier);
    let mut env_seed = world.env(&note_ord, &door);
    env_seed.models = Some(&cai_seed);
    let seed_out = kit::run(&Story, &note_ord, &env_seed).unwrap();
    let seed_info = world
        .store
        .info(seed_out.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    let seed_desc = seed_info.outputs[0].descriptor.clone();

    // Case 1 & 2: Still waiting -> completed (with inputs, want, zone, tier, model, seed, approval).
    let ex1 = world.dir.join("ex-completed");
    let cai1 = FileCai::new(&ex1, Wait::ThisTierWait);
    let mut ord1 = cai_order(
        Some("hearth-cai"),
        Some(42),
        Some("story-model-1"),
        Some("standard"),
    );
    ord1.inputs.push(Input::Blob {
        role: "source-facts".to_owned(),
        descriptor: seed_desc,
    });
    let app_id = ApprovalId::mint().unwrap();
    let app = yes_for_model(app_id, ord1.order, "1.00", Some("story-model-1"));
    ord1.approval = Some(app_id);
    ord1.limits.cost_limit = Some(cgs::noun::Money {
        amount: cgs::noun::Amount::parse("0.50").unwrap(),
        currency: "USD".to_owned(),
    });
    let book = Book::from_approvals(vec![app]);
    let mut env1 = world.env(&ord1, &door);
    env1.models = Some(&cai1);
    env1.approvals = &book;

    // First call: still waiting (no result.json yet).
    let wait_err = kit::run(&Story, &ord1, &env1).unwrap_err();
    assert_eq!(wait_err.code, Code::Unavailable);
    let key1 = format!("{}.1", ord1.order);
    let req_bytes = std::fs::read(cai1.request_path(&key1)).unwrap();
    let req_json: Value = serde_json::from_slice(&req_bytes).unwrap();
    assert_caic_valid("job-request", &req_json);
    assert_eq!(req_json["kind"], "text-generation");
    assert_eq!(req_json["zone"], "private");
    assert_eq!(req_json["tier"], "standard");
    assert_eq!(req_json["model"], "story-model-1");
    assert_eq!(req_json["seed"], 42);
    assert!(req_json.get("want").is_none(), "{req_json}");
    assert_eq!(req_json["inputs"][0]["role"], "source-facts");

    // Populate completed result.json and replay the exact same order.
    let story_bytes = valid_story_bytes();
    let res_ok = json!({
        "version": 1,
        "order_id": ord1.order.to_string(),
        "slice_id": ord1.order.to_string(),
        "request_id": key1,
        "job_id": "job-1",
        "execution": "completed",
        "failure_class": "none",
        "maker": "house-ai",
        "model": "story-model-1",
        "session_id": "sess-1",
        "usage": { "cost": { "amount": "0.02", "currency": "USD" } },
        "outputs": [{
            "path": "story.json",
            "sha256": Digest::of(&story_bytes).hex(),
            "media_type": "application/json",
            "size": story_bytes.len()
        }]
    });
    write_cai_result(&ex1, &key1, &res_ok, Some(("story.json", &story_bytes)));

    let done1 = kit::run(&Story, &ord1, &env1).unwrap();
    assert_eq!(done1.state, OrderState::Made);
    let outs = read_outputs(
        &world.store,
        done1.creations[0].creation,
        done1.creations[0].version,
    );
    let json_bytes = outs
        .get(&("story".to_owned(), "application/json".to_owned()))
        .expect("story json output");
    let md_bytes = outs
        .get(&("story".to_owned(), "text/markdown".to_owned()))
        .expect("story md output");
    let md_str = std::str::from_utf8(md_bytes).unwrap();
    assert!(
        md_str.starts_with("# The cracked hearth stone\n"),
        "{md_str}"
    );
    assert!(serde_json::from_slice::<Value>(json_bytes).is_ok());

    let chain1 = world
        .store
        .chain_of(done1.creations[0].creation, done1.creations[0].version)
        .unwrap()
        .unwrap();
    let mark_ids: Vec<&str> = chain1
        .marks
        .as_ref()
        .unwrap()
        .items
        .iter()
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(mark_ids, vec!["beat", "beat:crack", "beat:collapse"]);
    assert!(matches!(
        chain1.step.iter().find_map(|s| match s {
            cgs::chain::Step::Make { by, .. } => Some(by.as_ref()),
            _ => None,
        }),
        Some(By::Model { model: Some(m), .. }) if m == "story-model-1"
    ));

    // Case 3: no_offer -> Abandoned in 1 round, never a second request.
    let ex_no = world.dir.join("ex-no-offer");
    let cai_no = FileCai::new(&ex_no, Wait::NowAnyTier);
    let ord_no = cai_order(Some("no-offer-story"), None, None, None);
    let mut env_no = world.env(&ord_no, &door);
    env_no.models = Some(&cai_no);
    assert_eq!(
        kit::run(&Story, &ord_no, &env_no).unwrap_err().code,
        Code::Unavailable
    );
    let key_no = format!("{}.1", ord_no.order);
    write_cai_result(
        &ex_no,
        &key_no,
        &json!({
            "version": 1, "order_id": ord_no.order.to_string(), "slice_id": ord_no.order.to_string(),
            "request_id": key_no, "job_id": "job-no", "execution": "no_offer", "failure_class": "none"
        }),
        None,
    );
    let out_no = kit::run(&Story, &ord_no, &env_no).unwrap();
    assert_eq!(out_no.state, OrderState::Abandoned);
    assert!(!ex_no.join(format!("{}.2", ord_no.order)).exists());

    // Case 4: refused by vendor filter -> Abandoned in 1 round, never a second request.
    let ex_ref = world.dir.join("ex-refused");
    let cai_ref = FileCai::new(&ex_ref, Wait::NowAnyTier);
    let ord_ref = cai_order(Some("refused-story"), None, None, None);
    let mut env_ref = world.env(&ord_ref, &door);
    env_ref.models = Some(&cai_ref);
    assert_eq!(
        kit::run(&Story, &ord_ref, &env_ref).unwrap_err().code,
        Code::Unavailable
    );
    let key_ref = format!("{}.1", ord_ref.order);
    write_cai_result(
        &ex_ref,
        &key_ref,
        &json!({
            "version": 1, "order_id": ord_ref.order.to_string(), "slice_id": ord_ref.order.to_string(),
            "request_id": key_ref, "job_id": "job-ref", "execution": "failed", "failure_class": "refused"
        }),
        None,
    );
    let out_ref = kit::run(&Story, &ord_ref, &env_ref).unwrap();
    assert_eq!(out_ref.state, OrderState::Abandoned);
    assert!(!ex_ref.join(format!("{}.2", ord_ref.order)).exists());

    // Case 5a: failed (with cost, default limits.rounds) -> never sends a second request!
    let ex_fail = world.dir.join("ex-failed-cost");
    let cai_fail = FileCai::new(&ex_fail, Wait::NowAnyTier);
    let mut ord_fail = cai_order(Some("failed-story-cost"), None, None, None);
    let app_fail_id = ApprovalId::mint().unwrap();
    let app_fail = yes(app_fail_id, ord_fail.order, "1.00");
    ord_fail.approval = Some(app_fail_id);
    ord_fail.limits.cost_limit = Some(cgs::noun::Money {
        amount: cgs::noun::Amount::parse("1.00").unwrap(),
        currency: "USD".to_owned(),
    });
    let book_fail = Book::from_approvals(vec![app_fail]);
    let mut env_fail = world.env(&ord_fail, &door);
    env_fail.models = Some(&cai_fail);
    env_fail.approvals = &book_fail;
    assert_eq!(
        kit::run(&Story, &ord_fail, &env_fail).unwrap_err().code,
        Code::Unavailable
    );
    let key_fail = format!("{}.1", ord_fail.order);
    write_cai_result(
        &ex_fail,
        &key_fail,
        &json!({
            "version": 1, "order_id": ord_fail.order.to_string(), "slice_id": ord_fail.order.to_string(),
            "request_id": key_fail, "job_id": "job-fail", "execution": "failed",
            "failure_class": "transport",
            "usage": { "cost": { "amount": "0.01", "currency": "USD" } }
        }),
        None,
    );
    let out_fail = kit::run(&Story, &ord_fail, &env_fail).unwrap();
    assert_eq!(out_fail.state, OrderState::Abandoned);
    assert!(!ex_fail.join(format!("{}.2", ord_fail.order)).exists());

    // Case 5b: failed (cost: None, default limits.rounds) -> never sends a second request!
    let ex_fail_nc = world.dir.join("ex-failed-nocost");
    let cai_fail_nc = FileCai::new(&ex_fail_nc, Wait::NowAnyTier);
    let ord_fail_nc = cai_order(Some("failed-story-nocost"), None, None, None);
    let mut env_fail_nc = world.env(&ord_fail_nc, &door);
    env_fail_nc.models = Some(&cai_fail_nc);
    assert_eq!(
        kit::run(&Story, &ord_fail_nc, &env_fail_nc)
            .unwrap_err()
            .code,
        Code::Unavailable
    );
    let key_fail_nc = format!("{}.1", ord_fail_nc.order);
    write_cai_result(
        &ex_fail_nc,
        &key_fail_nc,
        &json!({
            "version": 1, "order_id": ord_fail_nc.order.to_string(), "slice_id": ord_fail_nc.order.to_string(),
            "request_id": key_fail_nc, "job_id": "job-fail-nc", "execution": "failed",
            "failure_class": "transport"
        }),
        None,
    );
    let out_fail_nc = kit::run(&Story, &ord_fail_nc, &env_fail_nc).unwrap();
    assert_eq!(out_fail_nc.state, OrderState::Abandoned);
    assert!(!ex_fail_nc.join(format!("{}.2", ord_fail_nc.order)).exists());

    // Case 5c: timed_out (with cost, default limits.rounds) -> never sends a second request!
    let ex_to = world.dir.join("ex-timed-out");
    let cai_to = FileCai::new(&ex_to, Wait::NowAnyTier);
    let mut ord_to = cai_order(Some("timed-out-story"), None, None, None);
    let app_to_id = ApprovalId::mint().unwrap();
    let app_to = yes(app_to_id, ord_to.order, "1.00");
    ord_to.approval = Some(app_to_id);
    ord_to.limits.cost_limit = Some(cgs::noun::Money {
        amount: cgs::noun::Amount::parse("1.00").unwrap(),
        currency: "USD".to_owned(),
    });
    let book_to = Book::from_approvals(vec![app_to]);
    let mut env_to = world.env(&ord_to, &door);
    env_to.models = Some(&cai_to);
    env_to.approvals = &book_to;
    assert_eq!(
        kit::run(&Story, &ord_to, &env_to).unwrap_err().code,
        Code::Unavailable
    );
    let key_to = format!("{}.1", ord_to.order);
    write_cai_result(
        &ex_to,
        &key_to,
        &json!({
            "version": 1, "order_id": ord_to.order.to_string(), "slice_id": ord_to.order.to_string(),
            "request_id": key_to, "job_id": "job-to", "execution": "timed_out",
            "failure_class": "none",
            "usage": { "cost": { "amount": "0.02", "currency": "USD" } }
        }),
        None,
    );
    let out_to = kit::run(&Story, &ord_to, &env_to).unwrap();
    assert_eq!(out_to.state, OrderState::Abandoned);
    assert!(!ex_to.join(format!("{}.2", ord_to.order)).exists());

    // Case 6: corrupt/mismatched file digest from cai -> Conflict, no second request.
    let ex_wrong = world.dir.join("ex-wrong-type");
    let cai_wrong = FileCai::new(&ex_wrong, Wait::NowAnyTier);
    let ord_wrong = cai_order(Some("wrong-type"), None, None, None);
    let mut env_wrong = world.env(&ord_wrong, &door);
    env_wrong.models = Some(&cai_wrong);
    assert_eq!(
        kit::run(&Story, &ord_wrong, &env_wrong).unwrap_err().code,
        Code::Unavailable
    );
    let key_wrong = format!("{}.1", ord_wrong.order);
    let disk_bytes = b"{\"title\":\"Mismatch\"}";
    write_cai_result(
        &ex_wrong,
        &key_wrong,
        &json!({
            "version": 1, "order_id": ord_wrong.order.to_string(), "slice_id": ord_wrong.order.to_string(),
            "request_id": key_wrong, "job_id": "job-wrong", "execution": "completed",
            "failure_class": "none", "maker": "house-ai", "model": "m1", "session_id": "s1",
            "usage": { "cost": { "amount": "0.01", "currency": "USD" } },
            "outputs": [{
                "path": "story.json",
                "sha256": Digest::of(b"different-bytes").hex(),
                "media_type": "application/json",
                "size": disk_bytes.len()
            }]
        }),
        Some(("story.json", disk_bytes)),
    );
    let err_wrong = kit::run(&Story, &ord_wrong, &env_wrong).unwrap_err();
    assert_eq!(err_wrong.code, Code::Conflict);
    assert!(!ex_wrong.join(format!("{}.2", ord_wrong.order)).exists());

    // Case 7: empty/truncated answer cut at token limit (with cost and rounds=1) -> Abandoned
    // with ReasonCode::Format (Cause::Model), paid raw bytes kept in versions/1/.
    for (label, payload) in [
        ("empty", b"   ".as_slice()),
        ("truncated", b"{\"title\": \"Halfway".as_slice()),
    ] {
        let ex_cut = world.dir.join(format!("ex-cut-{label}"));
        let cai_cut = FileCai::new(&ex_cut, Wait::NowAnyTier);
        let mut ord_cut = cai_order(Some(&format!("cut-{label}")), None, None, None);
        ord_cut.limits.rounds = Some(1);
        let app_cut_id = ApprovalId::mint().unwrap();
        let app_cut = yes(app_cut_id, ord_cut.order, "1.00");
        ord_cut.approval = Some(app_cut_id);
        ord_cut.limits.cost_limit = Some(cgs::noun::Money {
            amount: cgs::noun::Amount::parse("1.00").unwrap(),
            currency: "USD".to_owned(),
        });
        let book_cut = Book::from_approvals(vec![app_cut]);
        let mut env_cut = world.env(&ord_cut, &door);
        env_cut.models = Some(&cai_cut);
        env_cut.approvals = &book_cut;
        assert_eq!(
            kit::run(&Story, &ord_cut, &env_cut).unwrap_err().code,
            Code::Unavailable
        );
        let key_cut = format!("{}.1", ord_cut.order);
        write_cai_result(
            &ex_cut,
            &key_cut,
            &json!({
                "version": 1, "order_id": ord_cut.order.to_string(), "slice_id": ord_cut.order.to_string(),
                "request_id": key_cut, "job_id": "job-cut", "execution": "completed",
                "failure_class": "none", "maker": "house-ai", "model": "m1", "session_id": "s1",
                "usage": { "finish_reason": "length", "cost": { "amount": "0.03", "currency": "USD" } },
                "outputs": [{
                    "path": "story.json",
                    "sha256": Digest::of(payload).hex(),
                    "media_type": "application/json",
                    "size": payload.len()
                }]
            }),
            Some(("story.json", payload)),
        );
        let out_cut = kit::run(&Story, &ord_cut, &env_cut).unwrap();
        assert_eq!(out_cut.state, OrderState::Abandoned, "{label}");
        assert!(
            out_cut
                .reasons
                .iter()
                .any(|r| r.code == cgs::reason::ReasonCode::Format),
            "{label}: {:?}",
            out_cut.reasons
        );
        // Single round ends abandoned with paid raw bytes preserved.
        assert!(!ex_cut.join(format!("{}.2", ord_cut.order)).exists());
        let saved_raw = std::fs::read(
            world
                .dir
                .join(format!("works/cut-{label}/versions/1/story.json")),
        )
        .unwrap();
        assert_eq!(saved_raw, payload);
        let rec = world.store.order(ord_cut.order).unwrap().unwrap();
        assert_eq!(rec.spend.len(), 1);
        assert_eq!(rec.spend[0].cost.as_ref().unwrap().amount.as_str(), "0.03");
    }

    // Case 7b: valid JSON with semantic defect (blank beat picture) abandons via s.structure
    // (Cause::Model) and preserves paid bytes in versions/1/.
    {
        let ex_sem = world.dir.join("ex-sem-bad");
        let cai_sem = FileCai::new(&ex_sem, Wait::NowAnyTier);
        let mut ord_sem = cai_order(Some("sem-bad-story"), None, None, None);
        ord_sem.limits.rounds = Some(1);
        let mut env_sem = world.env(&ord_sem, &door);
        env_sem.models = Some(&cai_sem);
        assert_eq!(
            kit::run(&Story, &ord_sem, &env_sem).unwrap_err().code,
            Code::Unavailable
        );
        let key_sem = format!("{}.1", ord_sem.order);
        let bad_sem_bytes = serde_json::to_vec(&json!({
            "title": "The cracked hearth stone",
            "premise": "A baker hides a cracked stone.",
            "beats": [
                { "id": "crack", "title": "Crack", "turn": "inciting", "picture": "   ", "prose": "Mara scrapes loaves." },
                { "id": "end", "title": "End", "turn": "climax", "picture": "Shutters", "prose": "She opens the shutters." }
            ]
        }))
        .unwrap();
        write_cai_result(
            &ex_sem,
            &key_sem,
            &json!({
                "version": 1, "order_id": ord_sem.order.to_string(), "slice_id": ord_sem.order.to_string(),
                "request_id": key_sem, "job_id": "job-sem", "execution": "completed",
                "failure_class": "none", "maker": "house-ai", "model": "m1", "session_id": "s1",
                "usage": { "cost": { "amount": "0", "currency": "USD" } },
                "outputs": [{
                    "path": "story.json",
                    "sha256": Digest::of(&bad_sem_bytes).hex(),
                    "media_type": "application/json",
                    "size": bad_sem_bytes.len()
                }]
            }),
            Some(("story.json", &bad_sem_bytes)),
        );
        let out_sem = kit::run(&Story, &ord_sem, &env_sem).unwrap();
        assert_eq!(out_sem.state, OrderState::Abandoned);
        assert!(
            out_sem
                .reasons
                .iter()
                .any(|r| r.code == cgs::reason::ReasonCode::Defect),
            "{:?}",
            out_sem.reasons
        );
        assert!(
            world
                .dir
                .join("works/sem-bad-story/versions/1/story.json")
                .is_file()
        );
    }

    // Case 8: Paid order without approval is parked (NeedsApproval), nothing written to cai exchange.
    let ex_unapproved = world.dir.join("ex-unapproved");
    let cai_unapproved = FileCai::new(&ex_unapproved, Wait::NowAnyTier);
    let mut ord_paid = cai_order(Some("unapproved-paid"), None, None, None);
    ord_paid.limits.cost_limit = Some(cgs::noun::Money {
        amount: cgs::noun::Amount::parse("0.50").unwrap(),
        currency: "USD".to_owned(),
    });
    let mut env_paid = world.env(&ord_paid, &door);
    env_paid.models = Some(&cai_unapproved);
    let err_paid = kit::run(&Story, &ord_paid, &env_paid).unwrap_err();
    assert_eq!(err_paid.code, Code::NeedsApproval);
    assert!(!ex_unapproved.exists());
}

#[test]
fn written_by_caller_calls_no_model_and_records_caller_in_chain() {
    let world = World::new("written-by-caller");
    let bundle_path = world.dir.join("bundle.json");
    write_bundle_file(&bundle_path, Map::new());
    let door = FileDoor::new(&bundle_path);

    let ex_dir = world.dir.join("cai-must-stay-empty");
    let cai = FileCai::new(&ex_dir, Wait::NowAnyTier);

    let mut ord = make_order(
        KIND_STORY,
        json!({
            "title": "The cracked hearth stone",
            "premise": "A baker hides a cracked stone until market eve forces an open rebuild.",
            "written": {
                "title": "The cracked hearth stone",
                "premise": "A baker hides a cracked stone until market eve forces an open rebuild.",
                "beats": [
                    {
                        "id": "crack",
                        "title": "Scorched undersides",
                        "turn": "inciting",
                        "picture": "Charred loaf bottoms scraped onto a tray.",
                        "prose": "Mara scrapes six burnt crusts into a tin."
                    },
                    {
                        "id": "collapse",
                        "title": "Open shutters",
                        "turn": "climax",
                        "picture": "Stone splits; Mara unbolts the shutters.",
                        "prose": "Mara unbolts the shutters and calls Tomas inside."
                    }
                ]
            },
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }),
    );
    ord.work = Some("caller-written".to_owned());

    let mut env = world.env(&ord, &door);
    env.models = Some(&cai);
    let out = kit::run(&Story, &ord, &env).unwrap();
    assert_eq!(out.state, OrderState::Made);
    assert!(!ex_dir.exists(), "written order must never contact cai");

    let chain = world
        .store
        .chain_of(out.creations[0].creation, out.creations[0].version)
        .unwrap()
        .unwrap();
    let mark_ids: Vec<&str> = chain
        .marks
        .as_ref()
        .unwrap()
        .items
        .iter()
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(mark_ids, vec!["beat", "beat:crack", "beat:collapse"]);
    let make_step = chain
        .step
        .iter()
        .find_map(|s| match s {
            cgs::chain::Step::Make {
                by,
                prompt_text,
                settings,
                ..
            } => Some((by.as_ref(), prompt_text, settings)),
            _ => None,
        })
        .unwrap();
    assert_eq!(*make_step.0, By::CALLER);
    assert!(
        make_step.1.is_none(),
        "written order stores no model prompt"
    );
    assert_eq!(make_step.2["writtenBy"], "caller");
}

struct StaticProfiles(Vec<ModelProfile>);

impl Profiles for StaticProfiles {
    fn sheets(&self, kind: &str, model: Option<&str>) -> cgs::Result<Vec<ModelProfile>> {
        if kind != "text-generation" {
            return Ok(Vec::new());
        }
        Ok(match model {
            Some(m) => self.0.iter().filter(|s| s.model == m).cloned().collect(),
            None => self.0.clone(),
        })
    }
}

#[test]
fn root_profiles_select_common_rules_and_enforce_limits_and_cannot() {
    let sheet_alpha = ModelProfile {
        model: "alpha".to_owned(),
        reader: "md".to_owned(),
        kinds: vec!["text-generation".to_owned()],
        offered: true,
        revision: "rev-alpha-3".to_owned(),
        read: Some("2026-12-28".to_owned()),
        rules: vec![
            ProfileRule {
                id: "shared-json".to_owned(),
                text: "Emit strict JSON only.".to_owned(),
                source: "vendor".to_owned(),
            },
            ProfileRule {
                id: "xml-sections".to_owned(),
                text: "Prefer xml tags for context blocks.".to_owned(),
                source: "vendor".to_owned(),
            },
        ],
        limits: ProfileLimits {
            prompt_chars: Some(20000),
            inputs: Some(2),
            media_types: Some(vec!["application/json".to_owned(), "text/plain".to_owned()]),
            ..ProfileLimits::default()
        },
        cannot: vec!["seed".to_owned()],
    };
    let sheet_beta = ModelProfile {
        model: "beta".to_owned(),
        reader: "md".to_owned(),
        kinds: vec!["text-generation".to_owned()],
        offered: true,
        revision: "rev-beta-1".to_owned(),
        read: Some("2026-12-28".to_owned()),
        rules: vec![
            ProfileRule {
                id: "shared-json".to_owned(),
                text: "Emit strict JSON only.".to_owned(),
                source: "vendor".to_owned(),
            },
            ProfileRule {
                id: "beta-only".to_owned(),
                text: "Add no preambles.".to_owned(),
                source: "vendor".to_owned(),
            },
        ],
        limits: ProfileLimits {
            prompt_chars: Some(15000),
            inputs: Some(1),
            media_types: Some(vec!["application/json".to_owned()]),
            ..ProfileLimits::default()
        },
        cannot: Vec::new(),
    };

    let desc = ResolvedDescription::from_entries(&std::collections::BTreeMap::new(), None).unwrap();
    let brief = StoryBrief::from_map(
        json!({
            "title": "Test story",
            "premise": "A test premise.",
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        })
        .as_object()
        .unwrap(),
    )
    .unwrap();
    let p = plan::build_plan(&brief, &desc, &[], false, None);

    // 1. A named sheet with an XML rule frames the prompt in XML; the rules are not in it.
    let named = prompt::compile(
        &brief,
        &p,
        &desc,
        &[],
        None,
        &[],
        None,
        Some(PromptProfile::Sheet(&sheet_alpha)),
    );
    assert!(named.contains("<brief>"));
    for advice in [
        "shared-json",
        "xml-sections",
        "Emit strict JSON only.",
        "rev-alpha-3",
    ] {
        assert!(!named.contains(advice), "{advice}: {named}");
    }

    // 2. Without a named model the common rules count, which hold no XML rule here.
    let common = common_rules(&[sheet_alpha.clone(), sheet_beta.clone()]).unwrap();
    let intersected = prompt::compile(
        &brief,
        &p,
        &desc,
        &[],
        None,
        &[],
        None,
        Some(PromptProfile::Common(&common)),
    );
    assert!(!intersected.contains("<brief>"));
    assert!(!intersected.contains("shared-json"));

    // 3. Root ModelCall enforces `cannot: ["seed"]` and tight `prompt_chars` via kit::run.
    let world = World::new("root-profiles-run");
    let door = StaticDoor(bundle_from_entries(Map::new()));
    let profiles = StaticProfiles(vec![sheet_alpha.clone(), sheet_beta.clone()]);

    let ex_seed = world.dir.join("ex-seed-blocked");
    let cai_seed = FileCai::new(&ex_seed, Wait::NowAnyTier);
    let mut ord_seed = cai_order(Some("profile-seed"), Some(7), None, None);
    ord_seed.work = Some("profile-seed-blocked".to_owned());
    let mut env_seed = world.env(&ord_seed, &door);
    env_seed.models = Some(&cai_seed);
    env_seed.profiles = Some(&profiles);
    let err_seed = kit::run(&Story, &ord_seed, &env_seed).unwrap_err();
    assert_eq!(err_seed.code, Code::Invalid);

    // 4. Named model `beta` completes cleanly and records `model_profile` in `chain.toml`.
    let ex_beta = world.dir.join("ex-beta-ok");
    let cai_beta = FileCai::new(&ex_beta, Wait::NowAnyTier);
    let mut ord_beta = cai_order(Some("profile-beta-ok"), None, Some("beta"), None);
    let app_beta_id = ApprovalId::mint().unwrap();
    ord_beta.approval = Some(app_beta_id);
    let book_beta = Book::from_approvals(vec![yes_for_model(
        app_beta_id,
        ord_beta.order,
        "1.00",
        Some("beta"),
    )]);
    let mut env_beta = world.env(&ord_beta, &door);
    env_beta.models = Some(&cai_beta);
    env_beta.approvals = &book_beta;
    env_beta.profiles = Some(&profiles);
    assert_eq!(
        kit::run(&Story, &ord_beta, &env_beta).unwrap_err().code,
        Code::Unavailable
    );
    let key_beta = format!("{}.1", ord_beta.order);
    let beta_story = valid_story_bytes();
    write_cai_result(
        &ex_beta,
        &key_beta,
        &json!({
            "version": 1, "order_id": ord_beta.order.to_string(), "slice_id": ord_beta.order.to_string(),
            "request_id": key_beta, "job_id": "job-beta", "execution": "completed",
            "failure_class": "none", "maker": "house-ai", "model": "beta", "session_id": "s-beta",
            "usage": {},
            "outputs": [{
                "path": "story.json",
                "sha256": Digest::of(&beta_story).hex(),
                "media_type": "application/json",
                "size": beta_story.len()
            }]
        }),
        Some(("story.json", &beta_story)),
    );
    let out_beta = kit::run(&Story, &ord_beta, &env_beta).unwrap();
    assert_eq!(out_beta.state, OrderState::Made);
    let chain_beta = world
        .store
        .chain_of(
            out_beta.creations[0].creation,
            out_beta.creations[0].version,
        )
        .unwrap()
        .unwrap();
    let prof_ref = chain_beta
        .step
        .iter()
        .find_map(|s| match s {
            cgs::chain::Step::Make { model_profile, .. } => model_profile.as_ref(),
            _ => None,
        })
        .unwrap();
    assert_eq!(prof_ref.model.as_deref(), Some("beta"));
    assert_eq!(prof_ref.revision.as_deref(), Some("rev-beta-1"));

    // 4b. `cannot` on entry fields clears used_fields, plan/prompt/want, marks not_followed & unproven!
    let mut entries = Map::new();
    entries.insert(
        "story".to_owned(),
        crate::common::entry_json(
            "cdss",
            "cant-story",
            json!({ "grounding": "factual" }),
            json!([{
                "id": "crack",
                "about": "Opening",
                "level": "full",
                "fields": [
                    { "id": "turn", "value": "inciting", "level": "full", "about": "turn" },
                    { "id": "picture", "value": "SECRET PICTURE", "level": "full", "about": "picture" }
                ]
            }]),
            json!([]),
            json!([]),
        ),
    );
    entries.insert(
        "tone".to_owned(),
        crate::common::entry_json(
            "cdst",
            "cant-tone",
            json!({ "language-tag": "en-GB", "emoji": "never" }),
            json!([]),
            json!([]),
            json!([]),
        ),
    );
    let cant_door = StaticDoor(bundle_from_entries(entries));
    let mut sheet_cant = sheet_beta.clone();
    sheet_cant.model = "cant-model".to_owned();
    sheet_cant.cannot = vec![
        "tone.language-tag".to_owned(),
        "tone.emoji".to_owned(),
        "story.grounding".to_owned(),
        "story.picture".to_owned(),
    ];
    let cant_profiles = StaticProfiles(vec![sheet_cant]);
    let ex_cant = world.dir.join("ex-cant");
    let cai_cant = FileCai::new(&ex_cant, Wait::NowAnyTier);
    let mut ord_cant = cai_order(Some("cannot-entry-fields"), None, Some("cant-model"), None);
    ord_cant
        .entries
        .insert("story".to_owned(), "cant-story".to_owned());
    ord_cant
        .entries
        .insert("tone".to_owned(), "cant-tone".to_owned());
    let app_cant_id = ApprovalId::mint().unwrap();
    ord_cant.approval = Some(app_cant_id);
    let book_cant = Book::from_approvals(vec![yes_for_model(
        app_cant_id,
        ord_cant.order,
        "1.00",
        Some("cant-model"),
    )]);
    let mut env_cant = world.env(&ord_cant, &cant_door);
    env_cant.models = Some(&cai_cant);
    env_cant.approvals = &book_cant;
    env_cant.profiles = Some(&cant_profiles);
    assert_eq!(
        kit::run(&Story, &ord_cant, &env_cant).unwrap_err().code,
        Code::Unavailable
    );
    let key_cant = format!("{}.1", ord_cant.order);
    let req_path_cant = cai_cant.request_path(&key_cant);
    let req_cant: Value = serde_json::from_slice(&std::fs::read(&req_path_cant).unwrap()).unwrap();
    assert!(req_cant["want"]["language"].is_null(), "{req_cant}");
    let brief_txt =
        std::fs::read_to_string(req_path_cant.parent().unwrap().join("brief.txt")).unwrap();
    let design_txt = brief_txt.split("## Output format").next().unwrap();
    assert!(
        !brief_txt.contains("- Order language: en-GB"),
        "{brief_txt}"
    );
    assert!(!design_txt.contains("language-tag"), "{design_txt}");
    assert!(!design_txt.contains("emoji"), "{design_txt}");
    assert!(!design_txt.contains("Grounding: factual"), "{design_txt}");
    assert!(!design_txt.contains("SECRET PICTURE"), "{design_txt}");
    // What the model cannot do is cleared by code, not listed for it to read.
    assert!(!brief_txt.contains("Do not ask for"), "{brief_txt}");

    // Model returns "invented" grounding and an emoji; checks stay Unproven (not Failed!) because
    // story.grounding, tone.emoji, and tone.language-tag were cleared via `cannot`.
    let cant_reply = serde_json::to_vec(&json!({
        "title": "The cracked hearth stone",
        "premise": "A baker hides a cracked stone.",
        "grounding": "invented",
        "beats": [
            { "id": "crack", "title": "Crack", "turn": "inciting", "picture": "Tray", "prose": "Mara checks the color 🔥 here." },
            { "id": "end", "title": "End", "turn": "climax", "picture": "Shutters", "prose": "She opens the shutters." }
        ]
    }))
    .unwrap();
    write_cai_result(
        &ex_cant,
        &key_cant,
        &json!({
            "version": 1, "order_id": ord_cant.order.to_string(), "slice_id": ord_cant.order.to_string(),
            "request_id": key_cant, "job_id": "job-cant", "execution": "completed",
            "failure_class": "none", "maker": "house-ai", "model": "cant-model", "session_id": "s-cant",
            "usage": {},
            "outputs": [{
                "path": "story.json",
                "sha256": Digest::of(&cant_reply).hex(),
                "media_type": "application/json",
                "size": cant_reply.len()
            }]
        }),
        Some(("story.json", &cant_reply)),
    );
    let out_cant = kit::run(&Story, &ord_cant, &env_cant).unwrap();
    assert_eq!(out_cant.state, OrderState::Made, "{:?}", out_cant.reasons);
    assert_eq!(out_cant.creations.len(), 1);
    let nf_cant: Vec<(&str, &str)> = out_cant
        .not_followed
        .iter()
        .map(|n| (n.category.as_str(), n.field.as_str()))
        .collect();
    assert!(nf_cant.contains(&("tone", "language-tag")), "{nf_cant:?}");
    assert!(nf_cant.contains(&("tone", "emoji")), "{nf_cant:?}");
    assert!(nf_cant.contains(&("story", "grounding")), "{nf_cant:?}");
    assert!(nf_cant.contains(&("story", "picture")), "{nf_cant:?}");
    let info_cant = world
        .store
        .info(out_cant.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    assert!(info_cant.language.is_none(), "{:?}", info_cant.language);
    let chain_cant = world
        .store
        .chain_of(
            out_cant.creations[0].creation,
            out_cant.creations[0].version,
        )
        .unwrap()
        .unwrap();
    for de in &chain_cant.design_entries {
        if de.part == "tone" {
            assert!(!de.fields_used.contains(&"language-tag".to_owned()));
            assert!(!de.fields_used.contains(&"emoji".to_owned()));
        }
        if de.part == "story" {
            assert!(!de.fields_used.contains(&"grounding".to_owned()));
            assert!(!de.fields_used.contains(&"picture".to_owned()));
        }
    }

    // 4c. Tight `prompt_chars = 120` rejects overly long prompt cleanly.
    let mut tight = sheet_beta.clone();
    tight.limits.prompt_chars = Some(120);
    let tight_profiles = StaticProfiles(vec![tight]);
    let ex_len = world.dir.join("ex-len");
    let cai_len = FileCai::new(&ex_len, Wait::NowAnyTier);
    let mut ord_len = cai_order(Some("profile-len"), None, Some("beta"), None);
    let app_id = ApprovalId::mint().unwrap();
    ord_len.approval = Some(app_id);
    let book = Book::from_approvals(vec![yes_for_model(
        app_id,
        ord_len.order,
        "1.00",
        Some("beta"),
    )]);
    let mut env_len = world.env(&ord_len, &door);
    env_len.models = Some(&cai_len);
    env_len.approvals = &book;
    env_len.profiles = Some(&tight_profiles);
    let err_len = kit::run(&Story, &ord_len, &env_len).unwrap_err();
    assert_eq!(err_len.code, Code::Invalid);
}

#[test]
fn prompting_rules_are_followed_by_code_and_named_instead_of_printed() {
    use cgs::kit::Generator;

    assert_eq!(
        Story.prompting_rules(),
        [
            "skip-visible-cot",
            "no-raw-json-tool-calls",
            "separate-pre-tool-instructions",
            "no-fixed-length-targets",
            "supply-needed-context",
            "decompose-complex-tasks",
            "use-xml-tags",
        ]
    );

    let desc = ResolvedDescription::from_entries(&std::collections::BTreeMap::new(), None).unwrap();
    let brief = StoryBrief::from_map(
        json!({
            "title": "Test story",
            "premise": "A test premise.",
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        })
        .as_object()
        .unwrap(),
    )
    .unwrap();
    let sheet = ModelProfile {
        model: "sheet-model".to_owned(),
        reader: "sheet-reader".to_owned(),
        kinds: vec!["text-generation".to_owned()],
        offered: true,
        revision: "sheet-revision".to_owned(),
        read: None,
        rules: vec![ProfileRule {
            id: "few-shot-consistent-format".to_owned(),
            text: "Include a few varied examples.".to_owned(),
            source: "https://docs.example/rules".to_owned(),
        }],
        limits: ProfileLimits::default(),
        cannot: vec!["mask".to_owned()],
    };
    let compiled = prompt::compile(
        &brief,
        &plan::build_plan(&brief, &desc, &[], false, None),
        &desc,
        &[],
        None,
        &[],
        None,
        Some(PromptProfile::Sheet(&sheet)),
    );
    for advice in [
        "Include a few varied examples.",
        "few-shot-consistent-format",
        "http",
        "Do not ask for",
        "mask",
        "sheet-model",
        "sheet-revision",
    ] {
        assert!(!compiled.contains(advice), "{advice}: {compiled}");
    }
}

#[test]
fn model_story_rejects_blank_optional_fields() {
    let desc = ResolvedDescription::from_entries(&std::collections::BTreeMap::new(), None).unwrap();
    let brief = StoryBrief::from_map(
        json!({
            "title": "Test story",
            "premise": "A test premise.",
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        })
        .as_object()
        .unwrap(),
    )
    .unwrap();
    let p = plan::build_plan(&brief, &desc, &[], false, None);

    for bad_payload in [
        json!({
            "title": "T",
            "premise": "P",
            "grounding": "   ",
            "beats": [{ "id": "b1", "title": "A", "turn": "inciting", "picture": "Pic", "prose": "Body." }]
        }),
        json!({
            "title": "T",
            "premise": "P",
            "conflict": "  ",
            "beats": [{ "id": "b1", "title": "A", "turn": "inciting", "picture": "Pic", "prose": "Body." }]
        }),
        json!({
            "title": "T",
            "premise": "P",
            "beats": [{ "id": "b1", "title": "A", "turn": "inciting", "goal": " ", "picture": "Pic", "prose": "Body." }]
        }),
    ] {
        let bytes = serde_json::to_vec(&bad_payload).unwrap();
        let err = cgss::render::parse_model_story(&bytes, &p, &desc).unwrap_err();
        assert_eq!(err.code, Code::Unavailable, "payload={bad_payload}");
    }
}

#[test]
fn prompt_uses_shape_of_and_read_coerces_single_who_and_retries_format_fault() {
    let desc = ResolvedDescription::from_entries(&std::collections::BTreeMap::new(), None).unwrap();
    let brief = StoryBrief::from_map(
        json!({
            "title": "The cracked hearth stone",
            "premise": "A baker hides a cracked stone until market eve forces an open rebuild.",
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        })
        .as_object()
        .unwrap(),
    )
    .unwrap();
    let p = plan::build_plan(&brief, &desc, &[], false, None);
    let compiled = prompt::compile(&brief, &p, &desc, &[], None, &[], None, None);
    let expected_shape = cgs::answer::shape_of::<cgss::brief::WrittenStory>();
    assert!(compiled.contains(&expected_shape), "{compiled}");
    assert!(!compiled.contains("Return valid JSON matching StoryDocument:"));

    let world = World::new("format-retry-single-who");
    let door = StaticDoor(bundle_from_entries(Map::new()));
    let ex = world.dir.join("ex");
    let cai = FileCai::new(&ex, Wait::NowAnyTier);
    let mut ord = cai_order(Some("retry-who"), None, None, None);
    ord.limits.rounds = Some(2);
    let mut env = world.env(&ord, &door);
    env.models = Some(&cai);

    // Round 1 waits -> write truncated/bad JSON; s.format must fail with Cause::Model and retry.
    assert_eq!(
        kit::run(&Story, &ord, &env).unwrap_err().code,
        Code::Unavailable
    );
    let key1 = format!("{}.1", ord.order);
    let bad_bytes = b"{\"title\": \"Incomplete";
    write_cai_result(
        &ex,
        &key1,
        &json!({
            "version": 1, "order_id": ord.order.to_string(), "slice_id": ord.order.to_string(),
            "request_id": key1, "job_id": "job-r1", "execution": "completed",
            "failure_class": "none", "maker": "house-ai", "model": "m1", "session_id": "s1",
            "usage": {},
            "outputs": [{
                "path": "story.json",
                "sha256": Digest::of(bad_bytes).hex(),
                "media_type": "application/json",
                "size": bad_bytes.len()
            }]
        }),
        Some(("story.json", bad_bytes)),
    );

    // Second run sees round 1 fault, advances to round 2 instead of abandoning!
    assert_eq!(
        kit::run(&Story, &ord, &env).unwrap_err().code,
        Code::Unavailable
    );
    let key2 = format!("{}.2", ord.order);
    let req2_path = cai.request_path(&key2);
    assert!(
        req2_path.is_file(),
        "expected round 2 request after format fault"
    );
    let req2: Value = serde_json::from_slice(&std::fs::read(&req2_path).unwrap()).unwrap();
    assert_eq!(req2["after"], key1);
    let brief2 = std::fs::read_to_string(req2_path.parent().unwrap().join("brief.txt")).unwrap();
    assert!(brief2.contains("<your_last_answer>"), "{brief2}");
    assert!(brief2.contains("Your last answer was refused."), "{brief2}");

    // Round 2 returns fenced JSON where `who` is a single string ("Mara"), not a list.
    let fenced_single_who = br#"Here is the story:
```json
{
  "title": "The cracked hearth stone",
  "premise": "A baker hides a cracked stone until market eve forces an open rebuild.",
  "characters": ["Mara", "Tomas"],
  "beats": [
    {
      "id": "crack",
      "title": "Scorched undersides",
      "turn": "inciting",
      "who": "Mara",
      "picture": "Charred loaf bottoms scraped onto an iron tray.",
      "prose": "Mara scrapes six charred loaves behind half-shut shutters."
    },
    {
      "id": "collapse",
      "title": "Open shutters",
      "turn": "climax",
      "who": ["Mara", "Tomas"],
      "picture": "Hearth stone splits; Mara unbolts the shutters.",
      "prose": "Mara unbolts the shutters and calls Tomas in."
    }
  ]
}
```"#;
    write_cai_result(
        &ex,
        &key2,
        &json!({
            "version": 1, "order_id": ord.order.to_string(), "slice_id": ord.order.to_string(),
            "request_id": key2, "job_id": "job-r2", "execution": "completed",
            "failure_class": "none", "maker": "house-ai", "model": "m1", "session_id": "s1",
            "usage": {},
            "outputs": [{
                "path": "story.json",
                "sha256": Digest::of(fenced_single_who).hex(),
                "media_type": "text/plain",
                "size": fenced_single_who.len()
            }]
        }),
        Some(("story.json", fenced_single_who)),
    );

    let out = kit::run(&Story, &ord, &env).unwrap();
    assert_eq!(out.state, OrderState::Made, "{:?}", out.reasons);
    let outs = read_outputs(
        &world.store,
        out.creations[0].creation,
        out.creations[0].version,
    );
    let doc: Value = serde_json::from_slice(
        outs.get(&("story".to_owned(), "application/json".to_owned()))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(doc["beats"][0]["who"], json!(["Mara"]));
}

#[test]
fn a_sheet_with_xml_tags_gets_them_and_an_example_that_says_nothing_is_not_printed() {
    let example = |id: &str, note: &str| cgs::descriptions::EntryExample {
        level: "base".to_owned(),
        id: id.to_owned(),
        shows: vec!["signature".to_owned()],
        like: true,
        note: note.to_owned(),
        files: Vec::new(),
    };
    let entry = cgs::descriptions::EntryView {
        category: "brand".to_owned(),
        piece: "cdsb".to_owned(),
        commit: "1".repeat(40),
        digest: format!("sha256:{}", "1".repeat(64)),
        asked: "base".to_owned(),
        resolved: "base".to_owned(),
        about: "brand entry".to_owned(),
        state: cgs::door::EntryState::Agreed,
        fallbacks: Vec::new(),
        fields: Vec::new(),
        parts: Vec::new(),
        words: Vec::new(),
        examples: vec![
            example("silent-one", "  "),
            example("said-one", "Dry and short."),
        ],
        references: std::collections::BTreeMap::new(),
    };
    let entries = std::collections::BTreeMap::from([("brand".to_owned(), entry)]);
    let desc = ResolvedDescription::from_entries(&entries, None).unwrap();
    let brief = StoryBrief::from_map(
        json!({
            "title": "Test story",
            "premise": "A test premise.",
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        })
        .as_object()
        .unwrap(),
    )
    .unwrap();
    let sheet = ModelProfile {
        model: "sheet-model".to_owned(),
        reader: "sheet-reader".to_owned(),
        kinds: vec!["text-generation".to_owned()],
        offered: true,
        revision: "sheet-revision".to_owned(),
        read: None,
        rules: vec![ProfileRule {
            id: "use-xml-tags".to_owned(),
            text: "Wrap sections in tags.".to_owned(),
            source: "https://docs.example/rules".to_owned(),
        }],
        limits: ProfileLimits::default(),
        cannot: Vec::new(),
    };
    let compiled = prompt::compile(
        &brief,
        &plan::build_plan(&brief, &desc, &[], false, None),
        &desc,
        &[],
        None,
        &[],
        None,
        Some(PromptProfile::Sheet(&sheet)),
    );
    for section in [
        "brief",
        "brand",
        "story_design",
        "tone_design",
        "output_format",
    ] {
        assert!(compiled.contains(&format!("<{section}>\n")), "{compiled}");
        assert!(compiled.contains(&format!("\n</{section}>")), "{compiled}");
    }
    assert!(!compiled.contains("## "), "{compiled}");
    assert!(compiled.contains("said-one"), "{compiled}");
    assert!(!compiled.contains("silent-one"), "{compiled}");
}

#[test]
fn a_second_try_shows_the_last_answer_and_its_fault() {
    let world = World::new("again");
    let door = StaticDoor(bundle_from_entries(Map::new()));
    let exchange = world.dir.join("ex-again");
    let cai = FileCai::new(&exchange, Wait::NowAnyTier);
    let mut order = cai_order(Some("again-story"), None, None, None);
    order.limits.rounds = Some(2);
    let mut env = world.env(&order, &door);
    env.models = Some(&cai);
    assert_eq!(
        kit::run(&Story, &order, &env).unwrap_err().code,
        Code::Unavailable
    );
    // A beat without its picture fails `s.structure`.
    let payload = serde_json::to_vec(&json!({
        "title": "The cracked hearth stone",
        "premise": "A baker hides a cracked stone.",
        "beats": [
            { "id": "crack", "title": "Crack", "turn": "inciting", "picture": "   ", "prose": "Mara scrapes loaves." },
            { "id": "end", "title": "End", "turn": "climax", "picture": "Shutters", "prose": "She opens the shutters." }
        ]
    }))
    .unwrap();
    let key = format!("{}.1", order.order);
    write_cai_result(
        &exchange,
        &key,
        &json!({
            "version": 1, "order_id": order.order.to_string(), "slice_id": order.order.to_string(),
            "request_id": key, "job_id": "job-again", "execution": "completed",
            "failure_class": "none", "maker": "house-ai", "model": "m1", "session_id": "s1",
            "usage": {},
            "outputs": [{
                "path": "story.json",
                "sha256": Digest::of(&payload).hex(),
                "media_type": "application/json",
                "size": payload.len()
            }]
        }),
        Some(("story.json", &payload)),
    );
    assert_eq!(
        kit::run(&Story, &order, &env).unwrap_err().code,
        Code::Unavailable
    );

    let brief =
        std::fs::read_to_string(exchange.join(format!("{}.2/brief.txt", order.order))).unwrap();
    let shown = format!(
        "<your_last_answer>\n{}\n</your_last_answer>\nYour last answer was refused.",
        String::from_utf8(payload).unwrap()
    );
    assert!(brief.contains(&shown), "{brief}");
    assert!(
        brief.lines().last().is_some_and(|l| l.starts_with("- ")),
        "{brief}"
    );
}
