use crate::auth::AuthenticatedUser;
use crate::errors::AppError;
use axum::{
    extract::{Path, Query},
    Extension, Json,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Row, SqlitePool};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FeatureFlagDefinition {
    pub key: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variants: Option<BTreeMap<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_variant: Option<String>,
    #[serde(default)]
    pub targeting: Vec<TargetingRule>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub kill_switch: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TargetingRule {
    pub attribute: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percentage: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationContext {
    #[serde(default)]
    pub attributes: BTreeMap<String, Value>,
    #[serde(default)]
    pub segments: Vec<String>,
    #[serde(default)]
    pub beta_groups: Vec<String>,
    #[serde(default)]
    pub user_id: Option<Value>,
    #[serde(default)]
    pub wallet_address: Option<Value>,
    #[serde(default)]
    pub country: Option<Value>,
    #[serde(default)]
    pub wallet_balance: Option<Value>,
    #[serde(default)]
    pub vault_count: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FeatureFlagEvaluation {
    pub key: String,
    pub enabled: bool,
    pub value: Value,
    pub variant: Option<String>,
    pub reason: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureFlagAuditEntry {
    pub id: i64,
    pub key: String,
    pub actor: String,
    pub before: Option<Value>,
    pub after: Value,
    pub changed_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateRequest {
    pub key: String,
    #[serde(default)]
    pub context: EvaluationContext,
}

#[derive(Debug, Deserialize)]
pub struct AuditQuery {
    pub key: Option<String>,
}

#[derive(Clone)]
pub struct FeatureFlagRegistry {
    pool: SqlitePool,
}

impl FeatureFlagRegistry {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn initialize(&self) -> Result<(), sqlx::Error> {
        for definition in default_definitions() {
            let json = serde_json::to_string(&definition)
                .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
            sqlx::query(
                "INSERT OR IGNORE INTO feature_flag_definitions (flag_key, definition_json) VALUES (?1, ?2)",
            )
            .bind(&definition.key)
            .bind(json)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    pub async fn definitions(
        &self,
    ) -> Result<BTreeMap<String, FeatureFlagDefinition>, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT flag_key, definition_json FROM feature_flag_definitions ORDER BY flag_key",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|row| {
                let key: String = row.try_get("flag_key")?;
                let json: String = row.try_get("definition_json")?;
                let mut definition: FeatureFlagDefinition = serde_json::from_str(&json)
                    .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
                definition.key = key.clone();
                Ok((key, definition))
            })
            .collect()
    }

    pub async fn definition(
        &self,
        key: &str,
    ) -> Result<Option<FeatureFlagDefinition>, sqlx::Error> {
        let json = sqlx::query_scalar::<_, String>(
            "SELECT definition_json FROM feature_flag_definitions WHERE flag_key = ?1",
        )
        .bind(key)
        .fetch_optional(&self.pool)
        .await?;
        json.map(|json| {
            serde_json::from_str(&json).map_err(|error| sqlx::Error::Decode(Box::new(error)))
        })
        .transpose()
    }

    pub async fn update(
        &self,
        key: &str,
        mut definition: FeatureFlagDefinition,
        actor: &str,
    ) -> Result<FeatureFlagDefinition, sqlx::Error> {
        definition.key = key.to_string();
        let json = serde_json::to_string(&definition)
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        let mut transaction = self.pool.begin().await?;
        let before = sqlx::query_scalar::<_, String>(
            "SELECT definition_json FROM feature_flag_definitions WHERE flag_key = ?1",
        )
        .bind(key)
        .fetch_optional(&mut *transaction)
        .await?;

        sqlx::query(
            "INSERT INTO feature_flag_definitions (flag_key, definition_json, updated_at) VALUES (?1, ?2, CURRENT_TIMESTAMP) ON CONFLICT(flag_key) DO UPDATE SET definition_json = excluded.definition_json, updated_at = CURRENT_TIMESTAMP",
        )
        .bind(key)
        .bind(&json)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO feature_flag_audit (flag_key, actor, before_json, after_json) VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(key)
        .bind(actor)
        .bind(before)
        .bind(&json)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(definition)
    }

    pub async fn audit(
        &self,
        key: Option<&str>,
    ) -> Result<Vec<FeatureFlagAuditEntry>, sqlx::Error> {
        let rows = if let Some(key) = key {
            sqlx::query(
                "SELECT id, flag_key, actor, before_json, after_json, changed_at FROM feature_flag_audit WHERE flag_key = ?1 ORDER BY id DESC LIMIT 500",
            )
            .bind(key)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query(
                "SELECT id, flag_key, actor, before_json, after_json, changed_at FROM feature_flag_audit ORDER BY id DESC LIMIT 500",
            )
            .fetch_all(&self.pool)
            .await?
        };
        rows.into_iter()
            .map(|row| {
                let before_json: Option<String> = row.try_get("before_json")?;
                let after_json: String = row.try_get("after_json")?;
                Ok(FeatureFlagAuditEntry {
                    id: row.try_get("id")?,
                    key: row.try_get("flag_key")?,
                    actor: row.try_get("actor")?,
                    before: before_json
                        .map(|json| serde_json::from_str(&json))
                        .transpose()
                        .map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
                    after: serde_json::from_str(&after_json)
                        .map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
                    changed_at: row.try_get("changed_at")?,
                })
            })
            .collect()
    }
}

fn default_definitions() -> Vec<FeatureFlagDefinition> {
    [
        (
            "newVaultUI",
            false,
            "Enable the redesigned vault experience.",
        ),
        (
            "dashboardV2",
            false,
            "Enable the next-generation dashboard.",
        ),
        (
            "experimentalCharts",
            true,
            "Enable experimental analytics charts.",
        ),
        (
            "notificationsV2",
            false,
            "Enable the new notifications experience.",
        ),
    ]
    .into_iter()
    .map(|(key, enabled, description)| FeatureFlagDefinition {
        key: key.to_string(),
        enabled,
        default_value: None,
        description: Some(description.to_string()),
        variants: None,
        default_variant: None,
        targeting: Vec::new(),
        kill_switch: false,
    })
    .collect()
}

pub fn validate_definition(definition: &FeatureFlagDefinition) -> Result<(), &'static str> {
    if definition.key.is_empty()
        || definition.key.len() > 128
        || matches!(
            definition.key.as_str(),
            "__proto__" | "constructor" | "prototype"
        )
        || !definition
            .key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err("flag key must contain only letters, digits, '.', '_' or '-'");
    }
    if let Some(variants) = &definition.variants {
        if variants.is_empty()
            || definition
                .default_variant
                .as_ref()
                .is_some_and(|variant| !variants.contains_key(variant))
        {
            return Err("variants must be non-empty and contain the default variant");
        }
    } else if definition.default_variant.is_some() {
        return Err("defaultVariant requires variants");
    }
    for rule in &definition.targeting {
        if rule.attribute.is_empty() {
            return Err("targeting attribute must not be empty");
        }
        if rule.values.as_ref().is_some_and(Vec::is_empty) {
            return Err("targeting values must not be empty");
        }
        if rule.percentage.is_some_and(|percentage| {
            !percentage.is_finite() || !(0.0..=100.0).contains(&percentage)
        }) {
            return Err("targeting percentage must be between 0 and 100");
        }
        if rule.variant.as_ref().is_some_and(|variant| {
            !definition
                .variants
                .as_ref()
                .is_some_and(|variants| variants.contains_key(variant))
        }) {
            return Err("targeting variant must exist in variants");
        }
        if rule
            .operator
            .as_deref()
            .is_some_and(|operator| !matches!(operator, "equals" | "gte" | "gt" | "lte" | "lt"))
        {
            return Err("unsupported targeting operator");
        }
        if rule.operator.as_deref().is_some_and(|operator| {
            matches!(operator, "gte" | "gt" | "lte" | "lt")
                && !rule.value.as_ref().is_some_and(Value::is_number)
        }) {
            return Err("numeric targeting operators require a numeric value");
        }
    }
    Ok(())
}

fn context_attribute<'a>(context: &'a EvaluationContext, name: &str) -> Option<&'a Value> {
    let standard = match name {
        "userId" => context.user_id.as_ref(),
        "walletAddress" => context.wallet_address.as_ref(),
        "country" => context.country.as_ref(),
        "walletBalance" => context.wallet_balance.as_ref(),
        "vaultCount" => context.vault_count.as_ref(),
        _ => None,
    };
    if standard.is_some() {
        return standard;
    }
    context.attributes.get(name)
}

fn scalar_matches(candidate: &Value, expected: &Value, case_insensitive: bool) -> bool {
    if let Some(values) = candidate.as_array() {
        values
            .iter()
            .any(|value| scalar_matches(value, expected, case_insensitive))
    } else if case_insensitive {
        candidate
            .as_str()
            .zip(expected.as_str())
            .is_some_and(|(candidate, expected)| candidate.eq_ignore_ascii_case(expected))
    } else {
        candidate == expected
    }
}

fn numeric_compare(candidate: &Value, expected: &Value, operator: &str) -> bool {
    let (Some(candidate), Some(expected)) = (candidate.as_f64(), expected.as_f64()) else {
        return false;
    };
    match operator {
        "gte" => candidate >= expected,
        "gt" => candidate > expected,
        "lte" => candidate <= expected,
        "lt" => candidate < expected,
        _ => candidate == expected,
    }
}

fn stable_bucket(flag: &str, subject: &str) -> u32 {
    let mut hash = 2_166_136_261_u32;
    for byte in format!("{flag}:{subject}").bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash % 10_000
}

fn percentage_subject(context: &EvaluationContext, attribute: &str) -> Option<String> {
    if attribute == "betaGroup" || attribute == "segment" {
        let source = if attribute == "betaGroup" {
            &context.beta_groups
        } else {
            &context.segments
        };
        let mut values = source.clone();
        values.sort();
        return (!values.is_empty()).then(|| values.join(","));
    }
    let subject = context_attribute(context, attribute)?;
    subject
        .as_str()
        .map(str::to_string)
        .or_else(|| subject.as_number().map(ToString::to_string))
        .or_else(|| subject.as_bool().map(|value| value.to_string()))
}

fn matches_rule(flag: &str, rule: &TargetingRule, context: &EvaluationContext) -> bool {
    let candidate = if let Some(segment) = &rule.segment {
        if !context.segments.iter().any(|value| value == segment)
            && !context.beta_groups.iter().any(|value| value == segment)
        {
            return false;
        }
        Some(Value::String(segment.clone()))
    } else if rule.attribute == "betaGroup" || rule.attribute == "segment" {
        let groups = if rule.attribute == "betaGroup" {
            &context.beta_groups
        } else {
            &context.segments
        };
        if groups.is_empty() {
            return false;
        }
        let matches_values = rule.values.as_ref().map_or(true, |values| {
            groups.iter().any(|group| {
                values
                    .iter()
                    .any(|value| value.as_str() == Some(group.as_str()))
            })
        });
        if !matches_values {
            return false;
        }
        Some(Value::Array(
            groups.iter().cloned().map(Value::String).collect(),
        ))
    } else {
        context_attribute(context, &rule.attribute).cloned()
    };
    let Some(candidate) = candidate else {
        return false;
    };
    if rule.attribute != "betaGroup" && rule.attribute != "segment" {
        if let Some(values) = &rule.values {
            if !values
                .iter()
                .any(|value| scalar_matches(&candidate, value, rule.attribute == "country"))
            {
                return false;
            }
        }
    }
    if let Some(expected) = &rule.value {
        let operator = rule.operator.as_deref().unwrap_or("equals");
        let matches = if operator == "equals" {
            scalar_matches(&candidate, expected, rule.attribute == "country")
        } else {
            numeric_compare(&candidate, expected, operator)
        };
        if !matches {
            return false;
        }
    }
    if let Some(percentage) = rule.percentage {
        let Some(subject) = percentage_subject(context, &rule.attribute) else {
            return false;
        };
        if f64::from(stable_bucket(flag, &subject)) >= percentage * 100.0 {
            return false;
        }
    }
    true
}

pub fn evaluate(
    definition: &FeatureFlagDefinition,
    context: &EvaluationContext,
) -> FeatureFlagEvaluation {
    if definition.kill_switch {
        return FeatureFlagEvaluation {
            key: definition.key.clone(),
            enabled: false,
            value: Value::Bool(false),
            variant: None,
            reason: "kill-switch",
        };
    }
    let matched = definition
        .targeting
        .iter()
        .find(|rule| matches_rule(&definition.key, rule, context));
    if !definition.targeting.is_empty() && matched.is_none() {
        return FeatureFlagEvaluation {
            key: definition.key.clone(),
            enabled: false,
            value: Value::Bool(false),
            variant: None,
            reason: "targeting",
        };
    }
    let variant = matched
        .and_then(|rule| rule.variant.as_ref())
        .or(definition.default_variant.as_ref());
    if let Some(variants) = &definition.variants {
        if let Some(value) = variant.and_then(|variant| variants.get(variant)) {
            return FeatureFlagEvaluation {
                key: definition.key.clone(),
                enabled: definition.enabled,
                value: value.clone(),
                variant: variant.cloned(),
                reason: if matched.is_some() {
                    "targeting"
                } else {
                    "default"
                },
            };
        }
        return FeatureFlagEvaluation {
            key: definition.key.clone(),
            enabled: false,
            value: Value::Bool(false),
            variant: None,
            reason: "fallback",
        };
    }
    FeatureFlagEvaluation {
        key: definition.key.clone(),
        enabled: definition.enabled,
        value: definition
            .default_value
            .clone()
            .unwrap_or(Value::Bool(definition.enabled)),
        variant: None,
        reason: if matched.is_some() {
            "targeting"
        } else {
            "default"
        },
    }
}

fn internal(error: sqlx::Error) -> AppError {
    tracing::error!(error = %error, "Feature flag registry database error");
    AppError::Internal("Feature flag registry is unavailable".to_string())
}

pub async fn definitions_handler(
    Extension(registry): Extension<Arc<FeatureFlagRegistry>>,
) -> Result<Json<BTreeMap<String, FeatureFlagDefinition>>, AppError> {
    registry.definitions().await.map(Json).map_err(internal)
}

pub async fn evaluate_handler(
    Extension(registry): Extension<Arc<FeatureFlagRegistry>>,
    Json(request): Json<EvaluateRequest>,
) -> Result<Json<FeatureFlagEvaluation>, AppError> {
    let definition = registry
        .definition(&request.key)
        .await
        .map_err(internal)?
        .ok_or_else(|| AppError::NotFound("Feature flag not found".to_string()))?;
    Ok(Json(evaluate(&definition, &request.context)))
}

pub async fn update_handler(
    Extension(registry): Extension<Arc<FeatureFlagRegistry>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(key): Path<String>,
    Json(mut definition): Json<FeatureFlagDefinition>,
) -> Result<Json<FeatureFlagDefinition>, AppError> {
    if !user.is_admin() {
        return Err(AppError::Forbidden(
            "Administrator access is required".to_string(),
        ));
    }
    definition.key = key.clone();
    validate_definition(&definition).map_err(|error| AppError::BadRequest(error.to_string()))?;
    registry
        .update(&key, definition, &user.stellar_address)
        .await
        .map(Json)
        .map_err(internal)
}

pub async fn audit_handler(
    Extension(registry): Extension<Arc<FeatureFlagRegistry>>,
    Extension(user): Extension<AuthenticatedUser>,
    Query(query): Query<AuditQuery>,
) -> Result<Json<Vec<FeatureFlagAuditEntry>>, AppError> {
    if !user.is_admin() {
        return Err(AppError::Forbidden(
            "Administrator access is required".to_string(),
        ));
    }
    registry
        .audit(query.key.as_deref())
        .await
        .map(Json)
        .map_err(internal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn definition() -> FeatureFlagDefinition {
        FeatureFlagDefinition {
            key: "dashboardV2".to_string(),
            enabled: true,
            default_value: None,
            description: None,
            variants: None,
            default_variant: None,
            targeting: Vec::new(),
            kill_switch: false,
        }
    }

    #[test]
    fn evaluates_kill_switch_and_segments() {
        let mut flag = definition();
        flag.targeting.push(TargetingRule {
            attribute: "segment".to_string(),
            values: None,
            percentage: None,
            variant: None,
            segment: Some("enterprise".to_string()),
            operator: None,
            value: None,
        });
        let context = EvaluationContext {
            segments: vec!["enterprise".to_string()],
            ..EvaluationContext::default()
        };
        assert!(evaluate(&flag, &context).enabled);
        flag.kill_switch = true;
        assert_eq!(evaluate(&flag, &context).reason, "kill-switch");
    }

    #[test]
    fn targets_numeric_attributes_and_stable_percentage_buckets() {
        let mut flag = definition();
        flag.targeting.push(TargetingRule {
            attribute: "walletBalance".to_string(),
            values: None,
            percentage: None,
            variant: None,
            segment: None,
            operator: Some("gte".to_string()),
            value: Some(Value::from(100)),
        });
        let context = EvaluationContext {
            wallet_balance: Some(Value::from(125)),
            ..EvaluationContext::default()
        };
        assert!(evaluate(&flag, &context).enabled);
        assert!(
            !evaluate(
                &flag,
                &EvaluationContext {
                    wallet_balance: Some(Value::from(99)),
                    ..EvaluationContext::default()
                }
            )
            .enabled
        );

        let mut rollout = definition();
        rollout.targeting.push(TargetingRule {
            attribute: "userId".to_string(),
            values: None,
            percentage: Some(50.0),
            variant: None,
            segment: None,
            operator: None,
            value: None,
        });
        let rollout_context = EvaluationContext {
            user_id: Some(Value::String("user-42".to_string())),
            ..EvaluationContext::default()
        };
        assert_eq!(
            evaluate(&rollout, &rollout_context),
            evaluate(&rollout, &rollout_context)
        );
    }

    #[test]
    fn validates_variants_and_percentage_bounds() {
        let mut flag = definition();
        flag.variants = Some(BTreeMap::from([(
            "json".to_string(),
            serde_json::json!({"layout": "compact"}),
        )]));
        flag.default_variant = Some("missing".to_string());
        assert!(validate_definition(&flag).is_err());
        flag.default_variant = Some("json".to_string());
        assert!(validate_definition(&flag).is_ok());
        flag.targeting.push(TargetingRule {
            attribute: "userId".to_string(),
            values: None,
            percentage: Some(101.0),
            variant: None,
            segment: None,
            operator: None,
            value: None,
        });
        assert!(validate_definition(&flag).is_err());
    }
}
