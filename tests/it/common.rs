#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use cgs::cal::convention::agent::{ApprovalId, Context, IdempotencyKey};
use cgs::cal::convention::envelope::{Actor, Cause};
use cgs::cal::convention::external::External;
use cgs::cal::convention::time::Instant;
use cgs::door::{Bundle, Door, Query};
use cgs::kit::Env;
use cgs::noun::{Amount, Digest, Money, Order, OrderId, Zone};
use cgs::sink::MemorySink;
use cgs::spend::{Approval, Approvals, SaidAs, Source};
use cgs::store::{FsStore, Store as _, VersionQuery};
use serde_json::{Map, Value, json};

pub fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn empty_bundle() -> Bundle {
    Bundle::from_value(json!({
        "contract": 1,
        "query": { "kind": "story.arc" },
        "loading": { "piece": "cdsa", "commit": "1111111111111111111111111111111111111111" },
        "layers": [{
            "kind": "own",
            "source": "cdsb",
            "commit": "2222222222222222222222222222222222222222"
        }],
        "pieces": [{
            "piece": "cdsb",
            "commit": "2222222222222222222222222222222222222222"
        }],
        "rules": {},
        "provenance": {},
        "entries": {}
    }))
    .unwrap()
}

pub struct StaticDoor(pub Value);

impl Door for StaticDoor {
    fn bundle(&self, _query: &Query) -> cgs::Result<Bundle> {
        Bundle::from_value(self.0.clone())
    }
}

pub struct Book {
    pub approvals: Vec<Approval>,
    pub words: BTreeMap<Digest, String>,
}

impl Book {
    pub fn from_approvals(approvals: Vec<Approval>) -> Self {
        let mut words = BTreeMap::new();
        for a in &approvals {
            let text = match &a.model {
                Some(m) => format!("spend at most ${} using {m}", a.ceiling.amount.as_str()),
                None => format!("spend at most ${}", a.ceiling.amount.as_str()),
            };
            words.insert(a.words_sha256.clone(), text);
        }
        Self { approvals, words }
    }
}

impl Approvals for Book {
    fn approval(&self, id: ApprovalId) -> cgs::Result<Option<Approval>> {
        Ok(self.approvals.iter().find(|a| a.id == id).cloned())
    }

    fn children(&self, id: ApprovalId) -> cgs::Result<Vec<Approval>> {
        Ok(self
            .approvals
            .iter()
            .filter(|a| a.parent == Some(id))
            .cloned()
            .collect())
    }

    fn words(&self, digest: &Digest) -> cgs::Result<Option<String>> {
        Ok(self.words.get(digest).cloned())
    }
}

pub fn yes(id: ApprovalId, order: OrderId, ceiling: &str) -> Approval {
    yes_for_model(id, order, ceiling, None)
}

pub fn yes_for_model(
    id: ApprovalId,
    order: OrderId,
    ceiling: &str,
    model: Option<&str>,
) -> Approval {
    let words = match model {
        Some(m) => format!("spend at most ${ceiling} using {m}"),
        None => format!("spend at most ${ceiling}"),
    };
    Approval {
        contract: 1,
        id,
        order: Some(order),
        parent: None,
        ceiling: Money {
            amount: Amount::parse(ceiling).unwrap(),
            currency: "USD".to_owned(),
        },
        model: model.map(str::to_owned),
        part_share: false,
        words_sha256: Digest::of(words.as_bytes()),
        source: Source {
            session: "session-1".to_owned(),
            message: "0b8f8a52-6a0e-4c4e-9d0a-1f2e3d4c5b6a".to_owned(),
            form: SaidAs::User,
            at: Instant::parse("2026-12-28T18:59:00Z").unwrap(),
        },
        recorded_at: Instant::parse("2026-12-28T19:00:00Z").unwrap(),
    }
}

pub struct World {
    pub dir: PathBuf,
    pub store: FsStore,
    pub sink: MemorySink,
}

impl World {
    pub fn new(label: &str) -> Self {
        let dir = temp_dir(label);
        let store = FsStore::new(dir.clone());
        let sink = MemorySink::default();
        Self { dir, store, sink }
    }

    pub fn env<'a>(&'a self, order: &Order, door: &'a dyn Door) -> Env<'a> {
        let context = Context {
            actor: Actor::rule("cgs.s.test"),
            cause: Cause::Outside(
                External::new("test", "order", &order.order.to_string()).unwrap(),
            ),
            run: None,
            key: IdempotencyKey::new(&format!("test/{}", order.order)).unwrap(),
        };
        Env::new(&self.store, &self.sink, door, context)
    }
}

pub fn make_order(kind: &str, brief: Value) -> Order {
    let id = OrderId::mint().unwrap();
    serde_json::from_value(json!({
        "contract": 1,
        "order": id,
        "kind": kind,
        "zone": Zone::Private,
        "brief": brief,
        "requestedAt": "2026-12-28T19:30:00.000Z[Europe/Zurich]"
    }))
    .unwrap()
}

pub fn bundle_from_entries(entries: Map<String, Value>) -> Value {
    json!({
        "contract": 1,
        "query": { "kind": "story.arc" },
        "loading": { "piece": "cdsa", "commit": "1111111111111111111111111111111111111111" },
        "layers": [{
            "kind": "own",
            "source": "cdsb",
            "commit": "2222222222222222222222222222222222222222"
        }],
        "pieces": [{
            "piece": "cdsb",
            "commit": "2222222222222222222222222222222222222222"
        }],
        "rules": {},
        "provenance": {},
        "entries": entries
    })
}

pub fn write_bundle_file(path: &Path, entries: Map<String, Value>) {
    std::fs::write(
        path,
        serde_json::to_string_pretty(&bundle_from_entries(entries)).unwrap(),
    )
    .unwrap();
}

pub fn read_outputs(
    store: &FsStore,
    creation: cgs::noun::CreationId,
    version: cgs::noun::VersionId,
) -> BTreeMap<(String, String), Vec<u8>> {
    let info = store
        .info(creation, VersionQuery::Version(version))
        .unwrap();
    let mut map = BTreeMap::new();
    for o in info.outputs {
        let bytes = store.read_blob(&o.descriptor.digest, 0, None).unwrap();
        map.insert((o.role, o.descriptor.media_type), bytes);
    }
    map
}

pub fn assert_caic_valid(schema_name: &str, value: &Value) {
    match schema_name {
        "job-request" => {
            assert_eq!(
                cgs::models::check_job_request_contract(value),
                Ok(()),
                "caic job-request failed: {value}"
            );
        }
        "result" => {
            assert_eq!(
                cgs::models::check_result_contract(value),
                Ok(()),
                "caic result failed: {value}"
            );
        }
        other => panic!("unknown caic schema {other:?}"),
    }
}

pub fn entry_json(
    piece: &str,
    name: &str,
    fields: Value,
    parts: Value,
    words: Value,
    examples: Value,
) -> Value {
    let mut field_arr = Vec::new();
    if let Some(obj) = fields.as_object() {
        for (fid, val) in obj {
            field_arr.push(json!({
                "id": fid,
                "value": val,
                "level": name,
                "about": format!("field {fid}")
            }));
        }
    }
    let digest = Digest::of(format!("{piece}:{name}:{fields}:{parts}").as_bytes());
    json!({
        "piece": piece,
        "commit": "4444444444444444444444444444444444444444",
        "digest": digest.as_str(),
        "asked": name,
        "resolved": name,
        "about": format!("Entry {name}"),
        "state": "agreed",
        "fields": field_arr,
        "parts": parts,
        "words": words,
        "examples": examples
    })
}
