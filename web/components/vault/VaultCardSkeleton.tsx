import React from "react";

/**
 * Skeleton matching `VaultRow`'s dimensions and layout — issue #685.
 *
 * Mirrors `VaultRow` exactly: same outer padding/border, same two-column
 * (name/owner vs. balance/apy/status) layout, so a list of these placeholders
 * occupies the same height as the real rows once they arrive (no layout
 * shift).
 */
export interface VaultCardSkeletonProps {
  /** When true, renders purely as a decorative placeholder (e.g. inside `VaultListSkeleton`). */
  decorative?: boolean;
}

export const VaultCardSkeleton: React.FC<VaultCardSkeletonProps> = ({
  decorative = false,
}) => {
  return (
    <div
      className="flex flex-col items-stretch gap-3 rounded-lg border border-slate-800 bg-slate-900/60 px-4 py-3 animate-pulse sm:flex-row sm:items-center sm:justify-between"
      role={decorative ? undefined : "status"}
      aria-label={decorative ? undefined : "Loading vault"}
      aria-busy={decorative ? undefined : "true"}
      aria-hidden={decorative ? "true" : undefined}
    >
      {!decorative && <span className="sr-only">Loading vault…</span>}
      <div className="flex flex-col gap-1.5" aria-hidden="true">
        <div className="h-3.5 w-32 rounded bg-slate-700" />
        <div className="h-3 w-20 rounded bg-slate-800" />
      </div>
      <div
        className="grid grid-cols-3 gap-2 sm:flex sm:items-center sm:gap-4"
        aria-hidden="true"
      >
        <div className="h-3 w-16 rounded bg-slate-700" />
        <div className="h-3 w-10 rounded bg-slate-700" />
        <div className="h-4 w-14 rounded-full bg-slate-800" />
      </div>
    </div>
  );
};

/** Renders `count` stacked `VaultCardSkeleton` rows for an initial list load. */
export const VaultListSkeleton: React.FC<{ count?: number }> = ({ count = 5 }) => (
  <div
    className="overflow-hidden rounded-xl border border-slate-800"
    role="status"
    aria-label="Loading vaults"
    aria-busy="true"
  >
    <span className="sr-only">Loading vaults…</span>
    <div className="flex flex-col gap-2 p-2" aria-hidden="true">
      {Array.from({ length: count }).map((_, i) => (
        <VaultCardSkeleton key={i} decorative />
      ))}
    </div>
  </div>
);
