import { FEATURE_FLAGS } from "./constants";

export type FeatureFlag =
  | (typeof FEATURE_FLAGS)[keyof typeof FEATURE_FLAGS]
  | (string & {});

export type FeatureFlagValue =
  | boolean
  | number
  | string
  | null
  | FeatureFlagValue[]
  | { [key: string]: FeatureFlagValue };

export type FeatureFlagTargetAttribute =
  | "userId"
  | "walletAddress"
  | "country"
  | "betaGroup"
  | "walletBalance"
  | "vaultCount"
  | "segment"
  | (string & {});

export interface FeatureFlagEvaluationContext {
  userId?: string;
  walletAddress?: string;
  country?: string;
  betaGroups?: string[];
  segments?: string[];
  walletBalance?: number;
  vaultCount?: number;
  attributes?: Record<string, FeatureFlagValue>;
}

export interface FeatureFlagTargetingRule {
  attribute: FeatureFlagTargetAttribute;
  values?: FeatureFlagValue[];
  percentage?: number;
  variant?: string;
  segment?: string;
  operator?: "equals" | "gte" | "gt" | "lte" | "lt";
  value?: FeatureFlagValue;
}

export interface FeatureFlagEvaluation {
  key: FeatureFlag;
  enabled: boolean;
  value: FeatureFlagValue;
  variant: string | null;
  reason: "default" | "targeting" | "kill-switch" | "fallback";
}

export interface FeatureFlagDefinition {
  key: FeatureFlag;

  enabled: boolean;

  defaultValue?: FeatureFlagValue;

  description?: string;

  variants?: Record<string, FeatureFlagValue>;
  defaultVariant?: string;
  targeting?: FeatureFlagTargetingRule[];
  killSwitch?: boolean;
}

export type FeatureFlagMap = Record<
  FeatureFlag,
  boolean
>;

export interface FeatureFlagApiSource {
  url: string;
  headers?: Record<string, string>;
  /** Interval in ms to re-fetch flags. Defaults to 60 000. */
  pollingInterval?: number;
}

export interface FeatureFlagProviderConfig {
  /** API endpoint to fetch remote flags from. */
  apiSource?: FeatureFlagApiSource;
  /** Additional env-var prefix to look for (default: "NEXT_PUBLIC_FEATURE_FLAG_"). */
  envPrefix?: string;
  /** Development-only local overrides. These never affect backend evaluations. */
  localOverrides?: Record<string, boolean>;
}
