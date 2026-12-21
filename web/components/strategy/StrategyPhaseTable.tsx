import { memo, useMemo } from 'react';
import { useLocale } from '@/components/LocaleSync';
import { DataTable, type ColumnDef } from '../ui/DataTable';
import { strategyPhases, type StrategyPhase } from './strategyPhases';

export interface StrategyPhaseTableProps {
  /** ID of the currently active strategy phase. Defaults to the first phase. */
  activePhaseId?: string;
}

function StrategyPhaseTableImpl({
  activePhaseId = strategyPhases[0]?.id,
}: StrategyPhaseTableProps = {}) {
  const locale = useLocale();

  const columns = useMemo<ColumnDef<StrategyPhase>[]>(
    () => [
      {
        key: 'phase',
        header: 'Phase',
        sortable: true,
        cell: (row) => {
          const isActive = row.id === activePhaseId;
          return (
            <span
              className="font-medium"
              aria-current={isActive ? 'step' : undefined}
            >
              {row.phase}
            </span>
          );
        },
      },
      {
        key: 'status',
        header: 'Status',
        cell: (row) => {
          const isActive = row.id === activePhaseId;
          return (
            <span
              className={
                isActive
                  ? 'inline-flex items-center gap-1.5 rounded-full border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-0.5 text-xs font-semibold text-emerald-300'
                  : 'inline-flex items-center gap-1.5 rounded-full border border-dashed border-slate-600 bg-slate-800/60 px-2.5 py-0.5 text-xs font-medium text-slate-300'
              }
              data-phase-status={isActive ? 'active' : 'upcoming'}
            >
              <span aria-hidden="true">{isActive ? '●' : '○'}</span>
              <span>{isActive ? 'Active' : 'Upcoming'}</span>
              <span className="sr-only">
                {isActive ? ' (current strategy phase)' : ' (upcoming strategy phase)'}
              </span>
            </span>
          );
        },
      },
      {
        key: 'marketCondition',
        header: 'Market',
        sortable: true,
      },
      {
        key: 'action',
        header: 'Recommended Action',
        sortable: true,
      },
      {
        key: 'description',
        header: 'Description',
      },
    ],
    [activePhaseId]
  );

  return (
    <DataTable<StrategyPhase>
      columns={columns}
      data={strategyPhases}
      rowKey={(row) => row.id}
      title="Strategy Phases"
      caption="Strategy phases: phase, status (active or upcoming), market condition, recommended action and description. Same information as the strategy diagram."
      subtitle="Cycle-phase rotation rules."
      filterPlaceholder="Filter phases…"
      emptyMessage="No matching phases."
      data-testid="strategy-phase-table"
      locale={locale}
    />
  );
}

/** Memoised (#692): only re-renders when `activePhaseId` changes. */
export const StrategyPhaseTable = memo(StrategyPhaseTableImpl);
