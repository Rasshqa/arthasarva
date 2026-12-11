import { useState } from 'react';

import type { AgentRunDetail } from '../types/arthasarva';
import { PixelAlertIcon, PixelCheckIcon } from './PixelIcons';

const PIPELINE_BLUEPRINT = [
    { index: 1, tool: 'extract_receipt_ocr', label: 'OCR Vision Nota (temperature=0, JSON)' },
    { index: 2, tool: 'normalize_bank_csv', label: 'Normalisasi CSV Bank ke Integer IDR' },
    { index: 3, tool: 'query_ledger_duplicates', label: 'Cek Duplikat SHA-256 & Buku Besar' },
    { index: 4, tool: 'reconcile_and_trace_imbalance', label: 'Pencocokan & Deteksi Tukar Digit' },
    { index: 5, tool: 'stage_proposed_actions', label: 'Staging Proposal & Ringkasan Audit' },
    { index: 6, tool: 'finalize_agent_run', label: 'Finalisasi Setelah Persetujuan HITL' },
];

interface AgentPipelineRailProps {
    runDetail: AgentRunDetail | null;
    pendingCount: number;
    onJumpToApprovals: () => void;
}

export function AgentPipelineRail({ runDetail, pendingCount, onJumpToApprovals }: AgentPipelineRailProps) {
    const [expandedStep, setExpandedStep] = useState<string | null>(null);

    const stepsByTool = new Map((runDetail?.steps ?? []).map((step) => [step.toolName, step]));
    const stageStep = stepsByTool.get('stage_proposed_actions');
    const aiSummary =
        stageStep && typeof stageStep.outputSummary?.aiSummary === 'string' ? stageStep.outputSummary.aiSummary : null;

    return (
        <aside
            aria-label="Jejak Eksekusi Agen ReconcilePeriodV1"
            className="pixel-panel-strong flex flex-col gap-3 p-4 sm:p-5"
        >
            <div className="flex flex-wrap items-center justify-between gap-2 border-b-2 border-(--border-subtle) pb-2.5">
                <div>
                    <div className="font-mono text-[11px] font-bold text-(--muted)">WORKFLOW OTONOM (POLLING 1.2S)</div>
                    <h2 className="font-display text-base font-bold text-(--ink)">ReconcilePeriodV1</h2>
                </div>

                <span
                    className={`border-2 px-2.5 py-0.5 font-mono text-xs font-bold ${
                        runDetail?.run.status === 'COMPLETED'
                            ? 'pixel-tile-income'
                            : runDetail?.run.status === 'FAILED'
                              ? 'pixel-tile-expenses'
                              : runDetail?.run.status === 'AWAITING_HUMAN'
                                ? 'pixel-tile-assets'
                                : 'pixel-tile-savings'
                    }`}
                >
                    {runDetail?.run.status ?? 'SIAP DIJALANKAN'}
                </span>
            </div>

            {runDetail && (
                <div className="border border-(--border-ui) bg-(--bg) px-3 py-2 text-xs text-(--ink)">
                    <span className="font-mono font-bold text-(--muted)">INSTRUKSI: </span>
                    {runDetail.run.goal}
                </div>
            )}

            <ol className="flex flex-col gap-2">
                {PIPELINE_BLUEPRINT.map((slot) => {
                    const recorded = stepsByTool.get(slot.tool);
                    const isExpanded = recorded ? expandedStep === recorded.id : false;

                    return (
                        <li
                            key={slot.tool}
                            className={`border px-3 py-2 ${
                                recorded
                                    ? 'border-(--border-strong) bg-(--bg)'
                                    : 'border-(--border-subtle) bg-(--surface)'
                            }`}
                        >
                            <div className="flex flex-wrap items-center justify-between gap-2">
                                <div className="flex items-center gap-2.5">
                                    <span
                                        className={`flex h-6 w-6 shrink-0 items-center justify-center border font-mono text-[11px] font-bold ${
                                            recorded
                                                ? recorded.status === 'ERROR'
                                                    ? 'pixel-tile-expenses'
                                                    : 'pixel-tile-income'
                                                : 'border-(--border-ui) bg-(--surface-alt) text-(--muted)'
                                        }`}
                                    >
                                        {String(slot.index).padStart(2, '0')}
                                    </span>
                                    <div className="min-w-0">
                                        <div className="font-mono text-xs font-bold text-(--ink)">{slot.tool}</div>
                                        <div className="text-[11px] text-(--muted)">{slot.label}</div>
                                    </div>
                                </div>

                                <div className="flex items-center gap-2 font-mono text-[11px]">
                                    {recorded ? (
                                        <>
                                            <span className="text-(--muted)">{recorded.latencyMs} ms</span>
                                            <span
                                                className={`inline-flex items-center gap-1 border px-1.5 py-0.5 font-bold ${
                                                    recorded.status === 'OK'
                                                        ? 'pixel-tile-income'
                                                        : 'pixel-tile-expenses'
                                                }`}
                                            >
                                                {recorded.status === 'OK' ? (
                                                    <PixelCheckIcon className="h-3 w-3" />
                                                ) : (
                                                    <PixelAlertIcon className="h-3 w-3" />
                                                )}
                                                {recorded.status}
                                            </span>
                                            <button
                                                type="button"
                                                onClick={() =>
                                                    setExpandedStep((prev) =>
                                                        prev === recorded.id ? null : recorded.id,
                                                    )
                                                }
                                                className="border border-(--border-ui) px-1.5 py-0.5 text-(--ink) hover:bg-(--surface-alt)"
                                            >
                                                {isExpanded ? 'Tutup' : 'JSON'}
                                            </button>
                                        </>
                                    ) : (
                                        <span className="text-(--muted)">MENUNGGU</span>
                                    )}
                                </div>
                            </div>

                            {recorded && isExpanded && (
                                <pre className="mt-2 overflow-x-auto border border-(--border-subtle) bg-(--surface) p-2 font-mono text-[11px] text-(--muted)">
                                    {JSON.stringify(recorded.outputSummary, null, 2)}
                                </pre>
                            )}
                        </li>
                    );
                })}
            </ol>

            {aiSummary && (
                <div className="border-2 border-(--border-strong) bg-(--bg) p-3">
                    <div className="mb-1 font-mono text-[11px] font-bold text-(--muted)">RINGKASAN ANALISIS AGEN</div>
                    <p className="text-xs leading-relaxed text-(--ink)">{aiSummary}</p>
                </div>
            )}

            {runDetail?.run.status === 'AWAITING_HUMAN' && (
                <button type="button" onClick={onJumpToApprovals} className="pixel-btn pixel-btn-assets w-full text-xs">
                    Tinjau {pendingCount} Proposal di Antrean HITL
                </button>
            )}
        </aside>
    );
}
