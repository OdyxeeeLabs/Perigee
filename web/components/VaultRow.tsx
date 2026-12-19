import type { KeyboardEvent } from "react";
import type { Vault } from "@/types/vault";
import { shortenAddress } from "@/lib/utils";
import { useLocale } from "@/components/LocaleSync";
import { FormattedAmount, FormattedPercent } from "@/components/ui/FormattedAmount";
import { PrefetchLink } from "./PrefetchLink";
import { CopyButton } from "./ui/CopyButton";

export interface VaultRowProps {
  vault: Vault;
  style?: React.CSSProperties;
  /** When set, the vault name links to this page and prefetches it on hover (#691). */
  href?: string;
  /**
   * When set, the whole row becomes an interactive trigger (e.g. opening the
   * vault detail modal/drawer, #684). The row gets `role="button"` and
   * keyboard support; clicking the `href` link (if present) does not also
   * fire this, since the link's own click is stopped from bubbling.
   */
  onClick?: (vault: Vault) => void;
  rowRef?: (node: HTMLDivElement | null) => void;
  tabIndex?: number;
  onKeyDown?: (event: KeyboardEvent<HTMLDivElement>) => void;
  onFocus?: () => void;
}

export function VaultRow({
  vault,
  style,
  href,
  onClick,
  rowRef,
  tabIndex,
  onKeyDown,
  onFocus,
}: VaultRowProps) {
  const interactive = Boolean(onClick);
  const locale = useLocale();
  const displayName =
    vault.name?.trim() ||
    (vault.id ? `Vault ${vault.id}` : `Vault ${shortenAddress(vault.owner)}`);

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (
      onClick &&
      event.target === event.currentTarget &&
      (event.key === "Enter" || event.key === " ")
    ) {
      event.preventDefault();
      onClick(vault);
    }
    onKeyDown?.(event);
  };

  return (
    <div
      ref={rowRef}
      style={style}
      onClick={interactive ? () => onClick?.(vault) : undefined}
      onKeyDown={interactive || onKeyDown ? handleKeyDown : undefined}
      onFocus={onFocus}
      role={interactive ? "button" : undefined}
      tabIndex={interactive ? (tabIndex ?? 0) : tabIndex}
      aria-label={interactive ? `View details for ${displayName}` : undefined}
      className={`flex flex-col items-stretch gap-3 rounded-lg border border-slate-800 bg-slate-900/60 px-4 py-3 sm:flex-row sm:items-center sm:justify-between ${
        interactive
          ? "cursor-pointer transition-colors hover:border-slate-700 hover:bg-slate-900 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cyan-500"
          : ""
      }`}
    >
      <div className="flex min-w-0 flex-col">
        {href ? (
          <PrefetchLink
            href={href}
            onClick={(event) => event.stopPropagation()}
            className="text-sm font-medium text-white hover:text-cyan-300"
          >
            {displayName}
          </PrefetchLink>
        ) : (
          <span className="text-sm font-medium text-white">{displayName}</span>
        )}
        <span className="flex items-center gap-1 text-xs text-slate-400">
          <span title={vault.owner}>{shortenAddress(vault.owner)}</span>
          <CopyButton value={vault.owner} label="vault owner address" />
        </span>
      </div>
      <div className="grid grid-cols-3 gap-2 text-xs text-slate-400 sm:flex sm:items-center sm:gap-4">
        <span className="min-w-0">
          <span className="mr-1 text-[10px] text-slate-500 sm:hidden">Balance</span>
          <span className="font-mono text-cyan-400">
            <FormattedAmount value={vault.balance} locale={locale} asset={vault.asset} />
          </span>
        </span>
        <span>
          <span className="mr-1 text-[10px] text-slate-500 sm:hidden">APY</span>
          <span className="text-emerald-400">
            <FormattedPercent value={vault.apy ?? 0} locale={locale} digits={2} />
          </span>
        </span>
        <span>
          <span className="mr-1 text-[10px] text-slate-500 sm:hidden">Status</span>
          <span
            className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
              vault.status === "ACTIVE"
                ? "bg-emerald-950 text-emerald-400"
                : vault.status === "LOCKED"
                  ? "bg-red-950 text-red-400"
                  : vault.status === "PENDING"
                    ? "bg-amber-950 text-amber-400"
                    : "bg-slate-800 text-slate-400"
            }`}
          >
            {vault.status}
          </span>
        </span>
      </div>
    </div>
  );
}
