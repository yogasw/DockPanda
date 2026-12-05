//! App manifests over HTTP (`/v1/shortcuts/{id}/manifest`, `/v1/manifests/validate`,
//! `/v1/templates`, `/v1/shortcuts/from-template`). Parsing and rules live in
//! `dockpanda_core::manifest`; this module adapts them to requests, events and
//! the host. Write calls use the same bearer or grant token as every other
//! shortcut write.

use super::{authorized, error, lock_and_load, store_error, ApiServer, ApiState};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use dockpanda_core::{
    builtin_templates, manifest_from_template, merge_patch, Manifest, ManifestError,
    PersistedState, Problem, Store, StoreError, TemplateError,
};
use serde_json::{json, Value};
use std::sync::Mutex;
use uuid::Uuid;

fn unauthorized() -> Response {
    error(
        StatusCode::UNAUTHORIZED,
        "unauthorized",
        "A valid local bearer token is required",
    )
}

fn problems_response(problems: &[Problem]) -> Response {
    let first = problems.first().map_or(String::new(), |p| {
        if p.pointer.is_empty() {
            p.message.clone()
        } else {
            format!("{}: {}", p.pointer, p.message)
        }
    });
    let more = problems.len().saturating_sub(1);
    let message = if more == 0 {
        first
    } else {
        format!("{first} (and {more} more)")
    };
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": { "code": "invalid_manifest", "message": message, "details": problems } })),
    )
        .into_response()
}

fn manifest_error(e: ManifestError) -> Response {
    match e {
        ManifestError::Invalid(problems) => problems_response(&problems),
        ManifestError::ProfileNotFound => error(
            StatusCode::NOT_FOUND,
            "profile_not_found",
            "The requested profile does not exist",
        ),
        ManifestError::ShortcutNotFound => error(
            StatusCode::NOT_FOUND,
            "shortcut_not_found",
            "The shortcut does not exist",
        ),
        ManifestError::Domain(e) => {
            error(StatusCode::BAD_REQUEST, "invalid_shortcut", e.to_string())
        }
    }
}

fn parse_json(body: &[u8]) -> Result<Value, Response> {
    serde_json::from_slice(body).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "The request body must be a JSON manifest",
        )
    })
}

/// What `change` does to the state: create or replace a shortcut from a
/// manifest. Returns the id and the manifest as stored.
enum Change {
    Put(Uuid, Manifest),
    Patch(Uuid, Value),
    Create(Manifest),
}

fn apply(store: &Mutex<Store>, change: Change) -> Result<(Uuid, Manifest), ManifestError> {
    let store = store.lock().map_err(|_| {
        ManifestError::Invalid(vec![Problem {
            pointer: String::new(),
            message: "state lock poisoned".into(),
        }])
    })?;
    let io = |e: StoreError| {
        ManifestError::Invalid(vec![Problem {
            pointer: String::new(),
            message: e.to_string(),
        }])
    };
    let mut data: PersistedState = store.load().map_err(io)?;
    let (target, manifest) = match change {
        Change::Put(id, manifest) => (Some(id), manifest),
        Change::Create(manifest) => (None, manifest),
        Change::Patch(id, patch) => {
            let mut value = data.manifest_of(id)?.to_value();
            merge_patch(&mut value, &patch);
            (
                Some(id),
                Manifest::parse(&value).map_err(ManifestError::Invalid)?,
            )
        }
    };
    let id = data.apply_manifest(target, manifest)?;
    store.save(&data).map_err(io)?;
    Ok((id, data.manifest_of(id)?))
}

pub async fn get_manifest(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    if !authorized(&headers, &state) {
        return unauthorized();
    }
    match lock_and_load(&state.store) {
        Ok(data) => match data.manifest_of(id) {
            Ok(manifest) => Json(manifest.to_value()).into_response(),
            Err(e) => manifest_error(e),
        },
        Err(e) => store_error(e),
    }
}

pub async fn put_manifest(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Response {
    if !authorized(&headers, &state) {
        return unauthorized();
    }
    let value = match parse_json(&body) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let manifest = match Manifest::parse(&value) {
        Ok(manifest) => manifest,
        Err(problems) => return problems_response(&problems),
    };
    finish(
        &state,
        apply(&state.store, Change::Put(id, manifest)),
        StatusCode::OK,
    )
}

pub async fn patch_manifest(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Response {
    if !authorized(&headers, &state) {
        return unauthorized();
    }
    let patch = match parse_json(&body) {
        Ok(value) if value.is_object() => value,
        Ok(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "A manifest patch must be a JSON object (JSON merge patch)",
            )
        }
        Err(response) => return response,
    };
    finish(
        &state,
        apply(&state.store, Change::Patch(id, patch)),
        StatusCode::OK,
    )
}

fn finish(
    state: &ApiState,
    result: Result<(Uuid, Manifest), ManifestError>,
    ok: StatusCode,
) -> Response {
    match result {
        Ok((id, manifest)) => {
            state.events.manifest_changed(id, &manifest);
            (ok, Json(manifest.to_value())).into_response()
        }
        Err(e) => manifest_error(e),
    }
}

/// `POST /v1/shortcuts` with `{ "manifest": { ... } }`. The body carries
/// nothing else, so there is one source of truth per request.
pub fn create_from_body(state: &ApiState, value: &Value) -> Response {
    let Some(obj) = value.as_object().filter(|obj| obj.len() == 1) else {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Send either a manifest alone or the classic fields, not both",
        );
    };
    let manifest = match Manifest::parse(&obj["manifest"]) {
        Ok(manifest) => manifest,
        Err(problems) => return problems_response(&problems),
    };
    match apply(&state.store, Change::Create(manifest)) {
        Ok((id, manifest)) => {
            state.events.manifest_changed(id, &manifest);
            match lock_and_load(&state.store).map(|data| data.shortcuts.get(&id).cloned()) {
                Ok(Some(shortcut)) => (StatusCode::CREATED, Json(shortcut)).into_response(),
                Ok(None) => manifest_error(ManifestError::ShortcutNotFound),
                Err(e) => store_error(e),
            }
        }
        Err(e) => manifest_error(e),
    }
}

/// Dry run: always 200 for a JSON body, with every problem and its pointer.
pub async fn validate(State(state): State<ApiState>, headers: HeaderMap, body: Bytes) -> Response {
    if !authorized(&headers, &state) {
        return unauthorized();
    }
    let value = match parse_json(&body) {
        Ok(value) => value,
        Err(response) => return response,
    };
    Json(validation_report(&value)).into_response()
}

pub fn validation_report(value: &Value) -> Value {
    match Manifest::parse(value) {
        Ok(manifest) => {
            let warnings: Vec<Problem> = manifest
                .unknown
                .keys()
                .map(|key| Problem {
                    pointer: format!("/{}", key.replace('~', "~0").replace('/', "~1")),
                    message: "unknown key, kept as it is".into(),
                })
                .collect();
            json!({ "valid": true, "errors": [], "warnings": warnings, "manifest": manifest.to_value() })
        }
        Err(problems) => json!({ "valid": false, "errors": problems, "warnings": [] }),
    }
}

/// The JSON Schema every other part reads: docs, the shell's forms and the editor's autocomplete.
pub const MANIFEST_SCHEMA_JSON: &str = include_str!("../../../contracts/manifest.schema.json");

fn schema_value() -> Value {
    serde_json::from_str(MANIFEST_SCHEMA_JSON).unwrap_or_default()
}

pub async fn get_schema(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if !authorized(&headers, &state) {
        return unauthorized();
    }
    Json(schema_value()).into_response()
}

pub async fn list_templates(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if !authorized(&headers, &state) {
        return unauthorized();
    }
    Json(json!({ "templates": builtin_templates() })).into_response()
}

pub async fn from_template(
    State(state): State<ApiState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !authorized(&headers, &state) {
        return unauthorized();
    }
    let value = match parse_json(&body) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let Some(template_id) = value.get("templateId").and_then(Value::as_str) else {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Send templateId and optional overrides",
        );
    };
    let overrides = value.get("overrides").cloned().unwrap_or(Value::Null);
    let manifest = match manifest_from_template(template_id, &overrides) {
        Ok(manifest) => manifest,
        Err(TemplateError::Unknown) => {
            return error(
                StatusCode::NOT_FOUND,
                "template_not_found",
                "There is no template with that id",
            )
        }
        Err(TemplateError::Invalid(problems)) => return problems_response(&problems),
    };
    create_from_body(&state, &json!({ "manifest": manifest.to_value() }))
}

impl ApiServer {
    fn manifest_store(&self) -> Result<&std::sync::Arc<Mutex<Store>>, String> {
        self.store
            .get()
            .ok_or("the local API is not running".into())
    }

    /// Called with the shortcut id after every manifest change, so the host
    /// can tell the shell to reload its list.
    pub fn set_manifest_notifier(&self, notifier: impl Fn(Uuid) + Send + Sync + 'static) {
        self.events.set_manifest_listener(Box::new(notifier));
    }

    /// The manifest of a shortcut, as JSON.
    pub fn manifest(&self, id: Uuid) -> Result<Value, String> {
        let data = lock_and_load(self.manifest_store()?).map_err(|e| e.to_string())?;
        data.manifest_of(id)
            .map(|manifest| manifest.to_value())
            .map_err(|e| describe(&e))
    }

    /// Replaces a shortcut's manifest (the shell's manifest editor).
    pub fn set_manifest(&self, id: Uuid, value: &Value) -> Result<Value, String> {
        let manifest = Manifest::parse(value).map_err(|p| describe(&ManifestError::Invalid(p)))?;
        let (id, stored) =
            apply(self.manifest_store()?, Change::Put(id, manifest)).map_err(|e| describe(&e))?;
        self.events.manifest_changed(id, &stored);
        Ok(stored.to_value())
    }

    /// Creates a shortcut from a manifest; returns the new shortcut's id.
    pub fn create_from_manifest(&self, value: &Value) -> Result<Uuid, String> {
        let manifest = Manifest::parse(value).map_err(|p| describe(&ManifestError::Invalid(p)))?;
        let (id, stored) =
            apply(self.manifest_store()?, Change::Create(manifest)).map_err(|e| describe(&e))?;
        self.events.manifest_changed(id, &stored);
        Ok(id)
    }

    /// The validation report for the shell's live editor.
    pub fn validate_manifest(&self, value: &Value) -> Value {
        validation_report(value)
    }

    /// The manifest JSON Schema, for the shell's generated form and editor.
    pub fn manifest_schema(&self) -> Value {
        schema_value()
    }

    pub fn manifest_templates(&self) -> Value {
        json!({ "templates": builtin_templates() })
    }
}

fn describe(e: &ManifestError) -> String {
    match e {
        ManifestError::Invalid(problems) => problems
            .iter()
            .map(|p| {
                if p.pointer.is_empty() {
                    p.message.clone()
                } else {
                    format!("{}: {}", p.pointer, p.message)
                }
            })
            .collect::<Vec<_>>()
            .join("; "),
        other => other.to_string(),
    }
}
