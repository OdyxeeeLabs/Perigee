import type {
  FeatureFlag,
  FeatureFlagDefinition,
  FeatureFlagEvaluation,
  FeatureFlagEvaluationContext,
  FeatureFlagTargetAttribute,
  FeatureFlagTargetingRule,
  FeatureFlagValue,
} from "./types";

function isSafeFlagKey(key: string): boolean {
  return /^[A-Za-z0-9._-]{1,128}$/.test(key) &&
    !["__proto__", "constructor", "prototype"].includes(key);
}

function isValue(value: unknown): value is FeatureFlagValue {
  if (
    value === null ||
    typeof value === "boolean" ||
    typeof value === "string"
  ) return true;
  if (typeof value === "number") return Number.isFinite(value);
  if (Array.isArray(value)) return value.every(isValue);
  return typeof value === "object" &&
    Object.values(value).every(isValue);
}

function attributeFor(attribute: FeatureFlagTargetAttribute, context: FeatureFlagEvaluationContext): FeatureFlagValue | undefined {
  switch (attribute) {
    case "segment":
      return context.segments;
    case "betaGroup":
      return context.betaGroups;
    case "userId":
      return context.userId;
    case "walletAddress":
      return context.walletAddress;
    case "country":
      return context.country;
    case "walletBalance":
      return context.walletBalance;
    case "vaultCount":
      return context.vaultCount;
    default:
      return context.attributes?.[attribute];
  }
}

function subjectFor(value: FeatureFlagValue | undefined): string | undefined {
  if (typeof value === "string" || typeof value === "number") return String(value);
  if (Array.isArray(value)) return value.map(String).sort().join(",");
  return undefined;
}

function stableBucket(flag: FeatureFlag, subject: string): number {
  let hash = 2166136261;
  for (const byte of new TextEncoder().encode(`${flag}:${subject}`)) {
    hash ^= byte;
    hash = Math.imul(hash, 16777619);
  }
  return (hash >>> 0) % 10000;
}

function valueMatches(
  attribute: FeatureFlagTargetAttribute,
  candidate: FeatureFlagValue,
  expected: FeatureFlagValue,
): boolean {
  if (
    attribute === "country" &&
    typeof candidate === "string" &&
    typeof expected === "string"
  ) return candidate.toLowerCase() === expected.toLowerCase();
  return JSON.stringify(candidate) === JSON.stringify(expected);
}

function ruleMatches(flag: FeatureFlag, rule: FeatureFlagTargetingRule, context: FeatureFlagEvaluationContext): boolean {
  const candidates = rule.segment
    ? [...(context.segments ?? []), ...(context.betaGroups ?? [])]
    : attributeFor(rule.attribute, context);
  if (candidates === undefined || candidates === null) return false;
  const candidateValues = Array.isArray(candidates) ? candidates : [candidates];
  if (rule.segment && !candidateValues.includes(rule.segment)) return false;
  if (rule.values?.length && !rule.values.some((value) => {
    return candidateValues.some((candidate) =>
      valueMatches(rule.attribute, candidate, value)
    );
  })) return false;
  if (rule.value !== undefined) {
    if (rule.operator === "gte" || rule.operator === "gt" ||
        rule.operator === "lte" || rule.operator === "lt") {
      const actual = typeof candidates === "number" ? candidates : Number.NaN;
      const expected = typeof rule.value === "number" ? rule.value : Number.NaN;
      if (!Number.isFinite(actual) || !Number.isFinite(expected)) return false;
      if (rule.operator === "gte" && actual < expected) return false;
      if (rule.operator === "gt" && actual <= expected) return false;
      if (rule.operator === "lte" && actual > expected) return false;
      if (rule.operator === "lt" && actual >= expected) return false;
    } else if (!candidateValues.some((candidate) =>
      valueMatches(rule.attribute, candidate, rule.value as FeatureFlagValue)
    )) {
      return false;
    }
  }
  if (rule.percentage !== undefined) {
    if (!Number.isFinite(rule.percentage) || rule.percentage < 0 || rule.percentage > 100) return false;
    const subject = subjectFor(attributeFor(rule.attribute, context));
    if (!subject) return false;
    if (stableBucket(flag, subject) >= rule.percentage * 100) return false;
  }
  return true;
}

function validVariant(definition: FeatureFlagDefinition, variant: string | undefined): variant is string {
  return variant !== undefined && definition.variants !== undefined &&
    Object.prototype.hasOwnProperty.call(definition.variants, variant) && isValue(definition.variants[variant]);
}

export function evaluateFeatureFlag(definition: FeatureFlagDefinition, context: FeatureFlagEvaluationContext = {}): FeatureFlagEvaluation {
  if (definition.killSwitch) return { key: definition.key, enabled: false, value: false, variant: null, reason: "kill-switch" };
  const matchedRule = (definition.targeting ?? []).find((rule) => ruleMatches(definition.key, rule, context));
  const selectedVariant = matchedRule?.variant ?? definition.defaultVariant;
  if (definition.variants && validVariant(definition, selectedVariant)) {
    return { key: definition.key, enabled: definition.enabled, value: definition.variants[selectedVariant], variant: selectedVariant, reason: matchedRule ? "targeting" : "default" };
  }
  if (definition.variants && selectedVariant !== undefined) return { key: definition.key, enabled: false, value: false, variant: null, reason: "fallback" };
  if (definition.targeting?.length && !matchedRule) return { key: definition.key, enabled: false, value: false, variant: null, reason: "targeting" };
  return {
    key: definition.key,
    enabled: definition.enabled,
    value: definition.defaultValue === undefined
      ? definition.enabled
      : definition.defaultValue,
    variant: null,
    reason: matchedRule ? "targeting" : "default",
  };
}

export function isValidFeatureFlagDefinition(definition: FeatureFlagDefinition): boolean {
  if (!isSafeFlagKey(definition.key) || typeof definition.enabled !== "boolean") return false;
  if (definition.defaultValue !== undefined && !isValue(definition.defaultValue)) return false;
  if (definition.variants) {
    if (!Object.keys(definition.variants).length || Object.values(definition.variants).some((value) => !isValue(value))) return false;
    if (definition.defaultVariant !== undefined && !validVariant(definition, definition.defaultVariant)) return false;
  }
  if (definition.killSwitch !== undefined && typeof definition.killSwitch !== "boolean") return false;
  return (definition.targeting ?? []).every((rule) => {
    if (!rule.attribute) return false;
    if (rule.values?.length === 0) return false;
    if (rule.values?.some((value) => !isValue(value))) return false;
    if (rule.value !== undefined && !isValue(rule.value)) return false;
    if (
      rule.operator !== undefined &&
      !["equals", "gte", "gt", "lte", "lt"].includes(rule.operator)
    ) return false;
    if (
      rule.operator !== undefined &&
      rule.operator !== "equals" &&
      typeof rule.value !== "number"
    ) return false;
    return rule.percentage === undefined ||
      (Number.isFinite(rule.percentage) && rule.percentage >= 0 && rule.percentage <= 100);
  });
}
